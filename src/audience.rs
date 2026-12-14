//! Public, point-in-time listener statistics. Never use directory clicks,
//! peak counts or totals for other mounts. Nothing is written to the profile.
mod providers;

use crate::{catalog::Filters, i18n::tr, model::Station};
use eframe::egui::Context;
use reqwest::{
    blocking::Client,
    dns::{Addrs, Name, Resolve, Resolving},
};
use serde_json::Value;
use std::{
    collections::HashMap,
    io::Read,
    net::IpAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc, LazyLock,
    },
    time::{Duration, Instant},
};
use url::{Host, Url};

const PARALLEL: usize = 5;
const REFRESH: Duration = Duration::from_secs(45);
const RETRY: Duration = Duration::from_secs(240);
const BODY_LIMIT: u64 = 512 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reading {
    Pending,
    Unavailable,
    Known { count: u32, channel: bool },
}

impl Reading {
    pub fn count(self) -> Option<u32> {
        match self {
            Self::Known { count, .. } => Some(count),
            _ => None,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Pending => "…".into(),
            Self::Unavailable => "—".into(),
            Self::Known { count, .. } => count.to_string(),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Pending => tr("Обновляем данные о слушателях…"),
            Self::Unavailable => tr("Данные о слушателях недоступны"),
            Self::Known { channel: true, .. } => {
                tr("Число подключений к этому каналу по данным станции")
            }
            Self::Known { .. } => tr("Число подключений к этому потоку по данным станции"),
        }
    }
}

#[derive(Hash, Clone, PartialEq, Eq, Debug)]
enum Service {
    Server(String),
    Soma,
}

#[derive(Debug)]
struct Target {
    service: Service,
    mount: String,
}

fn public_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => {
            let [a, b, ..] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 198 && matches!(b, 18 | 19)))
        }
        IpAddr::V6(v) => {
            (v.segments()[0] & 0xe000) == 0x2000 && v.segments()[..2] != [0x2001, 0x0db8]
        }
    }
}

// Catalog metadata can describe arbitrary streams. Only contact public servers,
// even after DNS resolution. Do not follow redirects or forward stream secrets.
struct PublicDns;
impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses = tokio::net::lookup_host((name.as_str().to_owned(), 0)).await?;
            Ok(Box::new(addresses.filter(|a| public_ip(a.ip()))) as Addrs)
        })
    }
}

impl Target {
    fn parse(raw: &str) -> Option<Self> {
        let url = Url::parse(raw).ok()?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return None;
        }
        match url.host()? {
            Host::Ipv4(ip) if !public_ip(ip.into()) => return None,
            Host::Ipv6(ip) if !public_ip(ip.into()) => return None,
            Host::Domain(name) => {
                let name = name.trim_end_matches('.');
                if !name.contains('.')
                    || [".local", ".localhost", ".lan", ".internal", ".home.arpa"]
                        .iter()
                        .any(|suffix| name.ends_with(suffix))
                {
                    return None;
                }
                if name == "somafm.com" || name.ends_with(".somafm.com") {
                    if let Some(mount) = providers::soma_channel(url.path()) {
                        return Some(Self {
                            service: Service::Soma,
                            mount,
                        });
                    }
                }
            }
            _ => {}
        }
        // A path alone cannot identify a query-selected channel or an HLS playlist.
        if url.path().to_ascii_lowercase().ends_with(".m3u8")
            || url.query_pairs().any(|(k, _)| {
                matches!(
                    k.to_ascii_lowercase().as_str(),
                    "sid" | "streamid" | "channel" | "mount" | "station"
                )
            })
        {
            return None;
        }
        Some(Self {
            service: Service::Server(url.origin().ascii_serialization()),
            mount: url.path().to_owned(),
        })
    }
}

type Counts = HashMap<String, u32>;
static CLIENT: LazyLock<Option<Client>> = LazyLock::new(|| {
    Client::builder()
        .user_agent(concat!("InternetRadioDesktop/", env!("CARGO_PKG_VERSION")))
        .dns_resolver(Arc::new(PublicDns))
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(4))
        .build()
        .ok()
});

fn read_public(url: &str) -> Option<Value> {
    let resp = CLIENT
        .as_ref()?
        .get(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .ok()?;
    if !resp.status().is_success()
        || resp.content_length().is_some_and(|n| n > BODY_LIMIT)
        || resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .is_some_and(|mime| mime.starts_with("audio/") || mime.starts_with("text/html"))
    {
        return None;
    }
    let mut bytes = Vec::new();
    resp.take(BODY_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > BODY_LIMIT {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

fn fetch(service: &Service, mut read: impl FnMut(&str) -> Option<Value>) -> Counts {
    match service {
        Service::Soma => read("https://somafm.com/channels.json")
            .as_ref()
            .map(providers::soma)
            .unwrap_or_default(),
        Service::Server(origin) => {
            if let Some(json) = read(&format!("{origin}/status-json.xsl")) {
                let counts = providers::icecast(&json);
                if !counts.is_empty() {
                    return counts;
                }
            }
            read(&format!("{origin}/statistics?json=1"))
                .as_ref()
                .map(providers::shoutcast)
                .unwrap_or_default()
        }
    }
}

struct Sample {
    time: Instant,
    counts: Counts,
}
struct Reply {
    service: Service,
    generation: u64,
    sample: Sample,
}

pub struct Audience {
    ctx: Context,
    online: bool,
    enabled: bool,
    generation: Arc<AtomicU64>,
    now: Instant,
    next_check: usize,
    busy: std::collections::HashSet<Service>,
    samples: HashMap<Service, Sample>,
    targets: HashMap<String, Option<Target>>,
    tx: mpsc::Sender<Reply>,
    rx: mpsc::Receiver<Reply>,
}

impl Audience {
    pub fn new(ctx: &Context, online: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            ctx: ctx.clone(),
            online,
            enabled: true,
            generation: Arc::new(AtomicU64::new(0)),
            now: Instant::now(),
            next_check: 0,
            busy: Default::default(),
            samples: Default::default(),
            targets: Default::default(),
            tx,
            rx,
        }
    }

    pub fn enable(&mut self, enabled: bool) {
        if enabled != self.enabled {
            self.enabled = enabled;
            self.generation.fetch_add(1, Ordering::Relaxed);
            self.samples.clear();
            self.targets.clear();
        }
    }

    pub fn advance(&mut self, now: Instant) {
        self.now = now;
        for reply in self.rx.try_iter() {
            self.busy.remove(&reply.service);
            if self.enabled && reply.generation == self.generation.load(Ordering::Relaxed) {
                self.samples.insert(reply.service, reply.sample);
            }
        }
    }

    pub fn page_changed(&mut self) {
        self.next_check = 0;
        self.targets.clear();
        self.samples
            .retain(|_, s| self.now.saturating_duration_since(s.time) < RETRY);
        if self.samples.len() > 512 {
            self.samples.clear();
        }
    }

    // Only the visible list is sampled during normal browsing. A listener
    // filter needs the unfiltered page too. Reserve one slot for the player.
    pub fn reading(&mut self, station: &Station, priority: bool) -> Reading {
        if !self.enabled || station.hls {
            return Reading::Unavailable;
        }
        if !self.targets.contains_key(&station.url) {
            self.targets
                .insert(station.url.clone(), Target::parse(&station.url));
        }
        let Some(target) = self.targets[&station.url].as_ref() else {
            return Reading::Unavailable;
        };
        let service = &target.service;
        let sample = self.samples.get(service);
        let count = sample.and_then(|s| s.counts.get(&target.mount)).copied();
        let age = sample.map(|s| self.now.saturating_duration_since(s.time));
        let refresh = if sample.is_some_and(|s| !s.counts.is_empty()) {
            if priority {
                REFRESH
            } else {
                REFRESH * 2
            }
        } else {
            RETRY
        };
        if age.is_none_or(|a| a >= refresh)
            && self.online
            && self.busy.len() < PARALLEL - usize::from(!priority)
            && !self.busy.contains(service)
        {
            let origin = service.clone();
            let tx = self.tx.clone();
            let ctx = self.ctx.clone();
            let gate = self.generation.clone();
            let generation = gate.load(Ordering::Relaxed);
            if std::thread::Builder::new()
                .name("radio-listeners".into())
                .spawn(move || {
                    // Do not start a fallback request after the user switches the feature off.
                    let counts = fetch(&origin, |url| {
                        if gate.load(Ordering::Relaxed) == generation {
                            read_public(url)
                        } else {
                            None
                        }
                    });
                    let sample = Sample {
                        time: Instant::now(),
                        counts,
                    };
                    if tx
                        .send(Reply {
                            service: origin,
                            generation,
                            sample,
                        })
                        .is_ok()
                    {
                        ctx.request_repaint();
                    }
                })
                .is_ok()
            {
                self.busy.insert(service.clone());
            } else {
                return Reading::Unavailable;
            }
        }
        // The player asks more often, but every view must show the same reading.
        let lifetime = if count.is_some() { REFRESH * 2 } else { RETRY };
        if age.is_some_and(|a| a < lifetime + Duration::from_secs(10)) {
            return count.map_or(Reading::Unavailable, |count| Reading::Known {
                count,
                channel: service == &Service::Soma,
            });
        }
        if self.online {
            Reading::Pending
        } else {
            Reading::Unavailable
        }
    }

    #[cfg(test)]
    pub(crate) fn seed(&mut self, station: &Station, count: u32) {
        let key = Target::parse(&station.url).unwrap();
        self.samples
            .entry(key.service)
            .or_insert_with(|| Sample {
                time: self.now,
                counts: Counts::new(),
            })
            .counts
            .insert(key.mount, count);
    }
}

/// Listener ranges apply to the currently loaded results only. The directory
/// provides a different metric (clicks over 24 hours) and cannot filter them.
impl Filters {
    pub fn needs_listeners(&self) -> bool {
        self.known_listeners
            || self.listeners_min > 0
            || self.listeners_max > 0
            || self.order == "listeners"
    }

    pub fn clear_listeners(&mut self) {
        self.known_listeners = false;
        self.listeners_min = 0;
        self.listeners_max = 0;
        if self.order == "listeners" {
            self.order.clear()
        }
    }

    fn accepts_listeners(&self, n: Option<u32>) -> bool {
        match n {
            None => !self.known_listeners && self.listeners_min == 0 && self.listeners_max == 0,
            Some(n) => {
                n >= self.listeners_min && (self.listeners_max == 0 || n <= self.listeners_max)
            }
        }
    }
}

pub struct Results {
    pub stations: Vec<Station>,
    pub checked: usize,
}

impl Audience {
    pub fn filter(&mut self, filters: &Filters, raw: &[Station]) -> Results {
        let mut checked = 0;
        let mut ranked = Vec::with_capacity(raw.len());
        // Start after the last scheduled request. Otherwise a slow refresh
        // of earlier pages could permanently starve later results.
        let start = self.next_check.min(raw.len());
        for i in (start..raw.len()).chain(0..start) {
            let before = self.busy.len();
            let station = &raw[i];
            let reading = self.reading(station, false);
            if self.busy.len() > before {
                self.next_check = i + 1;
            }
            if reading != Reading::Pending {
                checked += 1
            }
            ranked.push((reading.count(), station));
        }
        // Preserve the directory order, including ties and missing readings.
        ranked.rotate_right(start);
        ranked.retain(|(count, _)| filters.accepts_listeners(*count));
        if filters.order == "listeners" {
            ranked.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
        }
        Results {
            stations: ranked
                .into_iter()
                .map(|(_, station)| station.clone())
                .collect(),
            checked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn station(mount: &str) -> Station {
        Station {
            url: format!("https://radio.example/{mount}"),
            name: mount.into(),
            clicks: 777,
            votes: 50,
            ..Station::default()
        }
    }

    #[test]
    fn only_public_streams_and_no_query_forwarding() {
        for url in [
            "file:///songs/radio.mp3",
            "http://localhost:8000/radio",
            "http://192.168.0.2:8000/",
            "http://127.0.0.1/live",
            "http://[::ffff:127.0.0.1]/live",
            "http://[fd00::1]/live",
            "http://169.254.169.254/",
            "https://radio.local./",
            "https://user:pass@radio.example/live",
            "https://radio.example/?sid=2",
            "https://radio.example/show.m3u8?x=3",
        ] {
            assert!(Target::parse(url).is_none(), "{url}");
        }
        let target = Target::parse("https://radio.example:8443/Live?access=private#abc").unwrap();
        assert_eq!(target.mount, "/Live");
        let mut requests = vec![];
        let found = fetch(&target.service, |url| {
            requests.push(url.to_owned());
            url.contains("statistics")
                .then(|| json!({"streams":[{"streampath":"/Live","currentlisteners":"19"}]}))
        });
        assert_eq!(
            requests,
            [
                "https://radio.example:8443/status-json.xsl",
                "https://radio.example:8443/statistics?json=1"
            ]
        );
        assert_eq!(found["/Live"], 19);
    }

    #[test]
    fn empty_icecast_metadata_does_not_hide_shoutcast_counts() {
        let target = Target::parse("https://radio.example/live").unwrap();
        let data = fetch(&target.service, |url| {
            if url.ends_with(".xsl") {
                Some(json!({"icestats":{}}))
            } else {
                Some(json!({"streams":[{"streampath":"/live","currentlisteners":9}]}))
            }
        });
        assert_eq!(data["/live"], 9);
    }

    #[test]
    fn zero_is_known_missing_is_not_and_sort_is_stable() {
        let mut a = Audience::new(&Context::default(), false);
        let raw = ["unknown", "zero", "first", "last", "second"].map(station);
        for (i, n) in [(1, 0), (2, 30), (3, 70), (4, 30)] {
            a.seed(&raw[i], n);
        }
        assert_eq!(a.samples.len(), 1);
        assert_eq!(a.reading(&raw[0], true), Reading::Unavailable);
        assert_eq!(a.reading(&raw[1], true).label(), "0");
        let mut filters = Filters {
            order: "listeners".into(),
            ..Default::default()
        };
        a.next_check = 3;
        let result = a.filter(&filters, &raw);
        assert_eq!(result.checked, 5);
        assert_eq!(
            result
                .stations
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>(),
            ["last", "first", "second", "zero", "unknown"]
        );
        filters.known_listeners = true;
        assert_eq!(a.filter(&filters, &raw).stations.len(), 4);
        filters.known_listeners = false;
        filters.listeners_max = 30;
        assert_eq!(a.filter(&filters, &raw).stations.len(), 3);
        filters.listeners_min = 30;
        assert_eq!(a.filter(&filters, &raw).stations.len(), 2);
        filters.listeners_max = 0;
        assert_eq!(a.filter(&filters, &raw).stations.len(), 3);
        filters.clear_listeners();
        assert_eq!(a.filter(&filters, &raw).stations, raw);
    }

    #[test]
    fn disable_ignores_late_results_and_clears_the_cache() {
        let mut a = Audience::new(&Context::default(), false);
        let s = station("radio");
        let target = Target::parse(&s.url).unwrap();
        a.seed(&s, 24);
        let sample = a.samples.remove(&target.service).unwrap();
        a.busy.insert(target.service.clone());
        a.tx.send(Reply {
            service: target.service,
            generation: 0,
            sample,
        })
        .unwrap();
        a.enable(false);
        a.online = true;
        assert_eq!(a.reading(&s, true), Reading::Unavailable);
        assert!(a.targets.is_empty());
        a.enable(true);
        a.advance(Instant::now());
        assert!(a.busy.is_empty() && a.samples.is_empty());
    }

    #[test]
    fn station_data_expires_and_channel_stats_are_distinct() {
        let mut a = Audience::new(&Context::default(), false);
        let s = Station {
            url: "https://ice4.somafm.com/groovesalad-128-mp3".into(),
            ..Default::default()
        };
        a.seed(&s, 41);
        assert_eq!(
            a.reading(&s, true),
            Reading::Known {
                count: 41,
                channel: true
            }
        );
        a.advance(a.now + REFRESH + Duration::from_secs(11));
        assert_eq!(a.reading(&s, true).count(), Some(41));
        assert_eq!(a.reading(&s, true), a.reading(&s, false));
        a.advance(a.now + REFRESH);
        assert_eq!(a.reading(&s, true), Reading::Unavailable);
        assert_eq!(a.reading(&s, false), Reading::Unavailable);
        let other = Station {
            url: "https://not-somafm.com/groovesalad-128-mp3".into(),
            ..Default::default()
        };
        assert_ne!(Target::parse(&other.url).unwrap().service, Service::Soma);
    }

    #[test]
    #[ignore = "Reads public station statistics over the network"]
    fn live_public_listeners() {
        let mut matches = 0;
        for stream in [
            "https://ice4.somafm.com/groovesalad-128-mp3",
            "https://icecast.walmradio.com:8443/classic",
        ] {
            let target = Target::parse(stream).unwrap();
            let counts = fetch(&target.service, read_public);
            let current = counts.get(&target.mount);
            println!("{stream} {current:?}");
            matches += usize::from(current.is_some());
        }
        assert!(matches > 0, "No live listener data available");
    }
}
