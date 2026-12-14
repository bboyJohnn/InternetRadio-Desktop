//! Local recommendations. For a fixed seed the station order is reproducible.
use crate::model::{Entry, Station};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const CALM: &[&str] = &[
    "chillout",
    "ambient",
    "lounge",
    "lofi",
    "relax",
    "mellow",
    "smooth jazz",
    "easy listening",
    "downtempo",
    "sleep",
];
const ENERGY: &[&str] = &[
    "dance",
    "electronic",
    "house",
    "edm",
    "techno",
    "hardstyle",
    "trance",
    "hip hop",
    "metal",
    "hard rock",
    "disco",
    "dnb",
];
const FOCUS: &[&str] = &[
    "instrumental",
    "classical",
    "ambient",
    "lofi",
    "soundtrack",
    "jazz",
    "lounge",
    "downtempo",
];
const HITS: &[&str] = &[
    "hits",
    "pop",
    "top 40",
    "dance",
    "k pop",
    "eurodance",
    "chr",
];
const SPOKEN: &[&str] = &[
    "news",
    "talk",
    "audiobooks",
    "comedy",
    "новости",
    "разговорное",
];
const DECADES: &[&str] = &["60s", "70s", "80s", "90s", "2000s", "2010s"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picks {
    pub personal: Vec<Station>,
    pub moment: Vec<Station>,
    pub vintage: Vec<Station>,
    pub world: Vec<Station>,
    pub discoveries: Vec<Station>,
    pub popular: Vec<Station>,
    pub spotlight: Vec<Station>,
    pub collections: Vec<Collection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collection {
    pub tag: &'static str,
    pub stations: Arc<[Station]>,
}

fn normalized_tag(text: &str) -> String {
    let tag = text
        .to_lowercase()
        .replace(['-', '_'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    match tag.as_str() {
        "lo fi" => "lofi".to_owned(),
        "hiphop" => "hip hop".to_owned(),
        "1960s" | "1960's" | "60's" => "60s".to_owned(),
        "1970s" | "1970's" | "70's" => "70s".to_owned(),
        "1980s" | "1980's" | "80's" => "80s".to_owned(),
        "1990s" | "1990's" | "90's" => "90s".to_owned(),
        _ => tag,
    }
}

fn tags_of(s: &Station) -> Vec<String> {
    let mut tags = Vec::new();
    for tag in &s.tags {
        let value = normalized_tag(tag);
        if !value.is_empty() && !tags.contains(&value) {
            tags.push(value);
        }
    }
    tags
}

fn matches(tags: &[String], genre: &str) -> bool {
    tags.iter().any(|tag| {
        tag == genre
            || tag.strip_prefix(genre).is_some_and(|s| s.starts_with(' '))
            || tag.strip_suffix(genre).is_some_and(|s| s.ends_with(' '))
    })
}

fn mood_tags(mood: &str) -> &'static [&'static str] {
    match mood {
        "calm" => CALM,
        "energy" => ENERGY,
        "focus" => FOCUS,
        "hits" => HITS,
        _ => &[],
    }
}

struct Candidate<'a> {
    station: &'a Station,
    tags: Vec<String>,
    spoken: bool,
    familiar: bool,
    taste: f64,
}

impl Candidate<'_> {
    fn style(&self) -> &str {
        self.tags.first().map(String::as_str).unwrap_or_default()
    }

    fn fits(&self, mood: &str) -> bool {
        if mood == "energy" && CALM.contains(&self.style()) {
            return false;
        }
        mood_tags(mood).iter().any(|tag| matches(&self.tags, tag))
    }
}

// Use UTF-16 code units and wrapping arithmetic for stable scores across platforms.
fn random_score(key: &str) -> f64 {
    let mut n = 2166136261_u32;
    for unit in key.encode_utf16() {
        n = (n ^ u32::from(unit)).wrapping_mul(16777619);
    }
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    f64::from(n ^ (n >> 16)) / 4294967296.0
}

fn candidates<'a>(
    stations: &'a [Station],
    favorites: &[Station],
    history: &[Entry],
) -> (Vec<Candidate<'a>>, HashMap<String, f64>) {
    let mut interest = HashMap::<String, f64>::new();
    let mut recent = HashMap::new();
    let liked: HashSet<_> = favorites.iter().map(|s| s.id.as_str()).collect();
    let mut remember = |s: &Station, weight: f64| {
        for tag in tags_of(s).into_iter().take(5) {
            *interest.entry(tag).or_default() += weight;
        }
    };
    for s in favorites {
        remember(s, 2.0);
    }
    let mut ordered: Vec<_> = history.iter().collect();
    ordered.sort_by_key(|e| Reverse(e.at));
    for entry in ordered {
        let id = entry.station.id.as_str();
        if recent.contains_key(id) {
            continue;
        }
        let rank = recent.len();
        recent.insert(id, rank);
        if rank < 40 {
            remember(&entry.station, 1.0 / (1.0 + rank as f64 / 8.0));
        }
    }
    let peak = interest.values().copied().fold(1.0, f64::max);
    let mut ids = HashSet::new();
    let mut urls = HashSet::new();
    let mut result = Vec::new();
    for station in stations {
        if station.id.is_empty()
            || ids.contains(&station.id)
            || (!station.url.is_empty() && urls.contains(&station.url))
        {
            continue;
        }
        ids.insert(&station.id);
        urls.insert(&station.url);
        let tags = tags_of(station);
        let affinity = tags
            .iter()
            .filter_map(|t| interest.get(t))
            .copied()
            .fold(0.0, f64::max)
            / peak;
        let rank = recent.get(station.id.as_str()).copied();
        let penalty = match rank {
            Some(0..=5) => 4.0,
            Some(6..=17) => 0.6,
            _ => 0.0,
        };
        let favorite = liked.contains(station.id.as_str());
        result.push(Candidate {
            station,
            spoken: SPOKEN.iter().any(|tag| matches(&tags, tag)),
            familiar: favorite || rank.is_some(),
            taste: affinity * 0.9 + if favorite { 0.15 } else { 0.0 } - penalty,
            tags,
        });
    }
    (result, interest)
}

// Re-score after each pick so a prolific country or style does not take every slot.
fn take(
    pool: &[&Candidate<'_>],
    n: usize,
    seed: &str,
    distinct_countries: bool,
    score: impl Fn(&Candidate<'_>) -> f64,
) -> Vec<Station> {
    let mut choices: Vec<_> = pool
        .iter()
        .copied()
        .map(|item| {
            let value = score(item) + random_score(&format!("{seed}/{}", item.station.id));
            (item, value)
        })
        .collect();
    let mut picks = Vec::new();
    let mut countries = HashMap::<&str, u32>::new();
    let mut styles = HashMap::<&str, u32>::new();
    while picks.len() < n {
        let mut best = None;
        let mut high = f64::NEG_INFINITY;
        for (i, &(item, score)) in choices.iter().enumerate() {
            let code = item.station.code.as_str();
            let country = countries.get(code).copied().unwrap_or_default();
            if distinct_countries && (code.is_empty() || country > 0) {
                continue;
            }
            let style = styles.get(item.style()).copied().unwrap_or_default();
            let value = score - f64::from(country) * 0.07 - f64::from(style) * 0.24;
            if value > high {
                high = value;
                best = Some(i);
            }
        }
        let Some(index) = best else { break };
        let (item, _) = choices.remove(index);
        picks.push(item.station.clone());
        *countries.entry(&item.station.code).or_default() += 1;
        *styles.entry(item.style()).or_default() += 1;
    }
    picks
}

pub fn make_wave(
    stations: &[Station],
    favorites: &[Station],
    history: &[Entry],
    mood: &str,
    genre: &str,
    seed: u64,
    exclude_id: &str,
) -> Vec<Station> {
    let genre = normalized_tag(genre);
    let (items, _) = candidates(stations, favorites, history);
    let pool: Vec<_> = items
        .iter()
        .filter(|item| {
            if item.station.id == exclude_id {
                return false;
            }
            // An explicit genre is mandatory. Mood then determines priority within that genre.
            if !genre.is_empty() {
                matches(&item.tags, &genre) && (!item.spoken || SPOKEN.contains(&genre.as_str()))
            } else {
                !item.spoken && (mood_tags(mood).is_empty() || item.fits(mood))
            }
        })
        .collect();
    take(&pool, 28, &seed.to_string(), false, |item| {
        item.taste
            + if !genre.is_empty() && item.fits(mood) {
                2.0
            } else {
                0.0
            }
    })
}

fn discard(pool: &mut Vec<&Candidate<'_>>, picks: &[Station]) {
    pool.retain(|item| !picks.iter().any(|s| s.id == item.station.id));
}

// Build once per recommendation refresh. Reserve scarce styles first, then
// rank the covers by the same listening history and favorites as My Wave.
fn collections(
    items: &[Candidate<'_>],
    interest: &HashMap<String, f64>,
    seed: u64,
) -> Vec<Collection> {
    let mut pool: Vec<_> = items.iter().filter(|item| !item.spoken).collect();
    let mut mixes = Vec::new();
    for tag in [
        "soundtrack",
        "game",
        "hip hop",
        "lofi",
        "reggae",
        "classical",
        "ambient",
        "jazz",
        "electronic",
        "rock",
        "dance",
        "pop",
    ] {
        let matches: Vec<_> = pool
            .iter()
            .copied()
            .filter(|item| item.tags.iter().any(|t| t == tag))
            .collect();
        if matches.is_empty() {
            continue;
        }
        let key = format!("{seed}/mix/{tag}");
        let stations = take(&matches, 8, &key, false, |item| item.taste);
        discard(&mut pool, &stations);
        let score = interest.get(tag).copied().unwrap_or_default() + random_score(&key);
        mixes.push((
            score,
            Collection {
                tag,
                stations: stations.into(),
            },
        ));
    }
    mixes.sort_by(|a, b| b.0.total_cmp(&a.0));
    mixes.into_iter().map(|(_, mix)| mix).collect()
}

pub fn daily_picks(
    stations: &[Station],
    favorites: &[Station],
    history: &[Entry],
    seed: u64,
    hour: u32,
) -> Picks {
    let mood = match hour {
        5..=10 => "hits",
        11..=16 => "focus",
        17..=21 => "energy",
        _ => "calm",
    };
    let (items, interest) = candidates(stations, favorites, history);
    let mut pool: Vec<_> = items.iter().filter(|item| !item.spoken).collect();
    let personal = take(&pool, 8, &format!("{seed}/personal"), false, |item| {
        let art = if item.station.local_logo.is_empty() {
            0.0
        } else {
            0.28
        };
        let home = if item.station.code == "RU" { 0.14 } else { 0.0 };
        item.taste + art + home
    });
    discard(&mut pool, &personal);
    let moment = take(&pool, 6, &format!("{seed}/{mood}"), false, |item| {
        item.taste * 0.35 + if item.fits(mood) { 5.0 } else { 0.0 }
    });
    discard(&mut pool, &moment);
    let retro: Vec<_> = pool
        .iter()
        .copied()
        .filter(|item| item.tags.iter().any(|tag| DECADES.contains(&tag.as_str())))
        .collect();
    let vintage = take(&retro, 6, &format!("{seed}/vintage"), false, |item| {
        item.taste * 0.25
    });
    discard(&mut pool, &vintage);
    let world = take(&pool, 8, &format!("{seed}/world"), true, |item| {
        item.taste * 0.25
    });
    discard(&mut pool, &world);
    // Keep the remaining shelves distinct and rank popularity by catalog clicks,
    // independently of the optional live listener counter.
    pool.sort_by_key(|item| std::cmp::Reverse(item.station.clicks));
    let popular: Vec<_> = pool
        .iter()
        .take(10)
        .map(|item| item.station.clone())
        .collect();
    discard(&mut pool, &popular);
    let spotlight = take(&pool, 4, &format!("{seed}/spotlight"), true, |item| {
        item.taste * 0.4
            + if item.station.local_logo.is_empty() {
                0.
            } else {
                0.4
            }
    });
    discard(&mut pool, &spotlight);
    if pool.iter().filter(|item| !item.familiar).count() >= 8 {
        pool.retain(|item| !item.familiar);
    }
    // Draw discoveries from the less popular half, keeping enough for a full row.
    pool.sort_by_key(|item| item.station.clicks);
    pool.truncate(pool.len().div_ceil(2).max(8));
    let discoveries = take(&pool, 8, &format!("{seed}/discoveries"), false, |item| {
        item.taste * 0.3
    });
    Picks {
        personal,
        moment,
        vintage,
        world,
        discoveries,
        popular,
        spotlight,
        collections: collections(&items, &interest, seed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundled() -> Vec<Station> {
        serde_json::from_str(include_str!("../assets/stations.json")).unwrap()
    }

    fn sample(id: &str, tags: &[&str]) -> Station {
        Station {
            id: id.into(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn seeded_wave_matches_the_bundled_reference_and_avoids_repeats() {
        let mut stations = bundled();
        stations.push(stations[0].clone());
        stations.push(Station {
            id: "alias".into(),
            ..stations[1].clone()
        });
        let wave = |seed, exclude: &str| make_wave(&stations, &[], &[], "any", "", seed, exclude);
        let queue = wave(42, "");
        assert_eq!(queue.len(), 28);
        assert_eq!(wave(42, ""), queue);
        assert_ne!(wave(43, ""), queue);
        let names: Vec<_> = queue.iter().take(5).map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Record Ambient",
                "1LIVE",
                "Relax FM Smooth Jazz",
                "WDR4",
                "Skyrock"
            ]
        );
        assert_eq!(
            queue.iter().map(|s| &s.id).collect::<HashSet<_>>().len(),
            28
        );
        assert_eq!(
            queue.iter().map(|s| &s.url).collect::<HashSet<_>>().len(),
            28
        );
        assert!(wave(42, &queue[0].id).iter().all(|s| s.id != queue[0].id));
        assert!(queue
            .iter()
            .all(|s| !matches(&s.tags, "talk") && !matches(&s.tags, "news")));
    }

    #[test]
    fn genre_limits_and_mood_prioritizes_while_talk_is_opt_in() {
        let stations = [
            sample("calm", &["ambient", "electronic"]),
            sample("club", &["dance", "electronic"]),
            sample("soft", &["chillout"]),
            sample("rap", &["hip-hop"]),
            sample("talk", &["news", "talk"]),
        ];
        let wave = |genre: &str, mood: &str| {
            make_wave(&stations, &[], &[], mood, genre, 11, "")
                .into_iter()
                .map(|s| s.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(wave("electronic", "calm"), ["calm", "club"]);
        assert_eq!(wave("electronic", "energy"), ["club", "calm"]);
        assert_eq!(wave("hip hop", "any"), ["rap"]);
        assert_eq!(wave("news", "any"), ["talk"]);
        assert!(wave("jazz", "any").is_empty());
        assert_eq!(wave("", "focus"), ["calm"]);
        assert_eq!(wave("", "hits"), ["club"]);
    }

    #[test]
    fn favorites_and_history_boost_related_music_but_defer_recent_plays() {
        let stations = bundled();
        let jazz = stations.iter().find(|s| s.name == "Радио Джаз").unwrap();
        let favorites = std::slice::from_ref(jazz);
        let history = [
            Entry {
                station: jazz.clone(),
                at: 101,
            },
            Entry {
                station: jazz.clone(),
                at: 100,
            },
        ];
        let wave = |f: &[Station], h: &[Entry]| make_wave(&stations, f, h, "any", "", 42, "");
        let count = |queue: &[Station]| {
            queue
                .iter()
                .take(8)
                .filter(|s| matches(&s.tags, "jazz"))
                .count()
        };
        let baseline = count(&wave(&[], &[]));
        assert!(count(&wave(favorites, &[])) > baseline);
        assert!(count(&wave(&[], &history)) > baseline);
        assert!(wave(favorites, &history)
            .iter()
            .take(8)
            .all(|s| s.id != jazz.id));
    }

    #[test]
    fn daily_shelves_are_distinct_and_vary_by_day() {
        let stations = bundled();
        let favorites = &stations[..8];
        let day = |seed| daily_picks(&stations, favorites, &[], seed, 12);
        let picks = day(20261213);
        assert_eq!(picks, day(20261213));
        assert_ne!(picks.personal, day(20261214).personal);
        assert_ne!(picks.spotlight, day(20261214).spotlight);
        assert!(picks
            .popular
            .windows(2)
            .all(|pair| pair[0].clicks >= pair[1].clicks));
        let shelves = [
            &picks.personal,
            &picks.moment,
            &picks.world,
            &picks.vintage,
            &picks.discoveries,
            &picks.popular,
            &picks.spotlight,
        ];
        assert_eq!(shelves.map(Vec::len), [8, 6, 8, 6, 8, 10, 4]);
        let ids: HashSet<_> = shelves.into_iter().flatten().map(|s| &s.id).collect();
        assert_eq!(ids.len(), 50);
        let countries: HashSet<_> = picks.world.iter().map(|s| s.code.as_str()).collect();
        assert_eq!(countries.len(), 8);
        assert!(!countries.contains(""));
        assert!(picks
            .vintage
            .iter()
            .all(|s| s.tags.iter().any(|t| DECADES.contains(&t.as_str()))));
        assert!(picks.discoveries.iter().all(|s| !favorites.contains(s)));
        let average = |list: &[Station]| {
            list.iter().map(|s| f64::from(s.clicks)).sum::<f64>() / list.len() as f64
        };
        assert!(average(&picks.discoveries) < average(&stations));
        assert_eq!(
            daily_picks(&stations, &stations, &[], 12, 12)
                .discoveries
                .len(),
            8
        );
    }

    #[test]
    fn collections_use_real_distinct_stations_and_prioritize_listener_interests() {
        let mut stations = bundled();
        stations.push(stations[0].clone());
        stations.push(Station {
            id: "another-id".into(),
            ..stations[1].clone()
        });
        let liked = sample("liked", &["hip-hop"]);
        let picks = daily_picks(&stations, &[liked], &[], 12, 12);
        assert_eq!(picks.collections.len(), 12);
        assert_eq!(picks.collections[0].tag, "hip hop");
        let mut ids = HashSet::new();
        let mut urls = HashSet::new();
        for mix in &picks.collections {
            assert!((1..=8).contains(&mix.stations.len()));
            for s in mix.stations.iter() {
                assert!(s.tags.iter().any(|t| t == mix.tag));
                assert!(ids.insert(&s.id));
                assert!(urls.insert(&s.url));
            }
        }
        let history = [Entry {
            at: 100,
            station: sample("played", &["soundtrack"]),
        }];
        let updated = daily_picks(&stations, &[], &history, 12, 12);
        assert_eq!(updated.collections[0].tag, "soundtrack");
    }

    #[test]
    fn moment_changes_only_on_local_daypart_boundaries() {
        let stations = bundled();
        let moment = |hour| daily_picks(&stations, &[], &[], 10, hour).moment;
        for (start, end) in [(5, 10), (11, 16), (17, 21), (22, 4)] {
            assert_eq!(moment(start), moment(end));
            assert_ne!(moment(start - 1), moment(start));
        }
    }

    #[test]
    fn no_padding_when_catalog_is_empty_or_short() {
        assert!(make_wave(&[], &[], &[], "any", "", 0, "").is_empty());
        let pool = [sample("only", &[]), sample("only", &[])];
        assert_eq!(make_wave(&pool, &[], &[], "any", "", 0, "").len(), 1);
        let picks = daily_picks(&pool, &[], &[], 0, 0);
        assert_eq!(picks.personal.len(), 1);
        assert_eq!(
            Picks {
                personal: vec![],
                ..picks
            },
            Picks::default()
        );
    }
}
