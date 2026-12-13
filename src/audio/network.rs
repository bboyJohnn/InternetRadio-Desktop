//! Cancellable HTTP streams, ICY metadata, radio playlists and unencrypted HLS.
use super::{Event, Session};
use crate::i18n::{msg, tr};
use encoding_rs::{Encoding, WINDOWS_1251, WINDOWS_1252};
use reqwest::{Client, Response};
use std::collections::VecDeque;
use std::future::Future;
use std::io::{self, Cursor, Read};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tokio::runtime::{Builder, Runtime};
use url::Url;

const PLAYLIST_LIMIT: usize = 512 * 1024;
const SEGMENT_LIMIT: usize = 12 * 1024 * 1024;

fn valid(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= 8192
}

fn link(base: &Url, value: &str) -> io::Result<Url> {
    base.join(value)
        .ok()
        .filter(valid)
        .ok_or_else(|| io::Error::other(tr("Неверная ссылка в плейлисте")))
}

struct Http {
    client: Client,
    runtime: Runtime,
    session: Arc<Session>,
}

impl Http {
    fn new(session: Arc<Session>) -> io::Result<Self> {
        let runtime = Builder::new_current_thread().enable_all().build()?;
        let client = Client::builder()
            .user_agent("InternetRadioDesktop/1.1 (Windows)")
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if valid(attempt.url()) && attempt.previous().len() < 8 {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .http09_responses() // SHOUTcast uses "ICY 200 OK".
            .connect_timeout(Duration::from_secs(8))
            .read_timeout(Duration::from_secs(15))
            .build()
            .map_err(io::Error::other)?;
        Ok(Self {
            client,
            runtime,
            session,
        })
    }

    // One runtime belongs to the decoder thread. Keep polling the same future
    // while checking for station changes, even when the server sends nothing.
    fn wait<T>(&self, future: impl Future<Output = reqwest::Result<T>>) -> io::Result<T> {
        self.runtime.block_on(async {
            let mut future = std::pin::pin!(future);
            loop {
                self.session.check()?;
                if let Ok(result) =
                    tokio::time::timeout(Duration::from_millis(80), future.as_mut()).await
                {
                    return result.map_err(|e| io::Error::other(e.without_url()));
                }
            }
        })
    }

    fn get(&self, url: &Url, metadata: bool) -> io::Result<Response> {
        let mut request = self
            .client
            .get(url.clone())
            .header("Accept-Encoding", "identity");
        if metadata {
            request = request.header("Icy-MetaData", "1");
        }
        // reqwest creates timeout timers inside send(), so invoke it only
        // after entering the decoder's runtime.
        let response = self.wait(async move { request.send().await })?;
        if !response.status().is_success() {
            return Err(io::Error::other(msg(
                "Станция вернула HTTP {}",
                &[&response.status()],
            )));
        }
        Ok(response)
    }

    fn chunk(&self, response: &mut Response) -> io::Result<Option<Vec<u8>>> {
        while let Some(bytes) = self.wait(response.chunk())? {
            if !bytes.is_empty() {
                return Ok(Some(bytes.to_vec()));
            }
        }
        Ok(None)
    }

    fn collect(
        &self,
        mut response: Response,
        mut bytes: Vec<u8>,
        limit: usize,
    ) -> io::Result<Vec<u8>> {
        while bytes.len() <= limit {
            let Some(chunk) = self.chunk(&mut response)? else {
                return Ok(bytes);
            };
            bytes.extend_from_slice(&chunk);
        }
        Err(io::Error::other(tr(
            "Превышен размер плейлиста или сегмента",
        )))
    }
}

struct Body {
    http: Http,
    response: Response,
    chunk: Cursor<Vec<u8>>,
}

impl Read for Body {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        if dst.is_empty() {
            return Ok(0);
        }
        let n = self.chunk.read(dst)?;
        if n > 0 {
            return Ok(n);
        }
        let Some(chunk) = self.http.chunk(&mut self.response)? else {
            return Ok(0);
        };
        self.chunk = Cursor::new(chunk);
        self.chunk.read(dst)
    }
}

fn title(bytes: &[u8], charset: Option<&'static Encoding>) -> Option<String> {
    let text = if let Ok(text) = std::str::from_utf8(bytes) {
        std::borrow::Cow::Borrowed(text)
    } else {
        // Without a declared charset, Cyrillic words usually contain consecutive
        // high bytes. A lone accent in a Latin title is more likely CP1252.
        let encoding = charset.unwrap_or_else(|| {
            if bytes.windows(2).any(|p| p[0] >= 0xc0 && p[1] >= 0xc0) {
                WINDOWS_1251
            } else {
                WINDOWS_1252
            }
        });
        encoding.decode(bytes).0
    };
    let text = text.trim_end_matches('\0');
    let marker = text.to_ascii_lowercase().find("streamtitle")?;
    let value = text[marker + "streamtitle".len()..]
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    let value = match value.chars().next()? {
        quote @ ('\'' | '"') => {
            let rest = &value[1..];
            let ending = format!("{quote};");
            let end = rest.find(ending.as_str()).or_else(|| rest.rfind(quote))?;
            &rest[..end]
        }
        _ => value.split(';').next()?,
    };
    Some(value.split_whitespace().collect::<Vec<_>>().join(" "))
}

struct Icy<R> {
    body: R,
    interval: usize,
    left: usize,
    events: mpsc::Sender<Event>,
    previous: Option<String>,
    charset: Option<&'static Encoding>,
}

impl<R: Read> Read for Icy<R> {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        if dst.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut count = [0u8];
            if self.body.read(&mut count)? == 0 {
                return Ok(0);
            }
            if count[0] != 0 {
                let mut bytes = vec![0; usize::from(count[0]) * 16];
                self.body.read_exact(&mut bytes)?;
                if let Some(value) = title(&bytes, self.charset) {
                    if self.previous.as_ref() != Some(&value) {
                        let _ = self.events.send(Event::Title(value.clone()));
                        self.previous = Some(value);
                    }
                }
            }
            self.left = self.interval;
        }
        let limit = dst.len().min(self.left);
        let n = self.body.read(&mut dst[..limit])?;
        self.left -= n;
        Ok(n)
    }
}

fn header<'a>(response: &'a Response, name: &str) -> &'a str {
    response
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}

pub(super) fn open(
    value: &str,
    session: Arc<Session>,
    events: mpsc::Sender<Event>,
) -> io::Result<Box<dyn Read + Send>> {
    let mut url = Url::parse(value.trim())
        .ok()
        .filter(valid)
        .ok_or_else(|| io::Error::other(tr("Укажите ссылку HTTP или HTTPS без логина и пароля")))?;
    let http = Http::new(session)?;
    for _ in 0..8 {
        let mut response = http.get(&url, true)?;
        url = response.url().clone();
        let kind = header(&response, "content-type").to_ascii_lowercase();
        let mut interval = header(&response, "icy-metaint")
            .trim()
            .parse::<usize>()
            .unwrap_or(0);
        let mut charset =
            Encoding::for_label(header(&response, "icy-charset").as_bytes()).or_else(|| {
                Encoding::for_label(
                    kind.split_once("charset=")?
                        .1
                        .split(';')
                        .next()?
                        .trim_matches('"')
                        .as_bytes(),
                )
            });
        let mut prefix = Vec::new();
        while prefix.len() < 16 {
            let Some(chunk) = http.chunk(&mut response)? else {
                break;
            };
            prefix.extend_from_slice(&chunk);
        }
        if prefix.starts_with(b"ICY ") {
            let end = loop {
                if let Some(i) = prefix.windows(4).position(|w| w == b"\r\n\r\n") {
                    break i;
                }
                if prefix.len() >= 16384 {
                    return Err(io::Error::other(tr("Неизвестный ответ SHOUTcast")));
                }
                prefix.extend_from_slice(
                    &http
                        .chunk(&mut response)?
                        .ok_or_else(|| io::Error::other(tr("Нет заголовка ICY")))?,
                );
            };
            let lines = String::from_utf8_lossy(&prefix[..end]);
            if !lines.starts_with("ICY 200") {
                return Err(io::Error::other(tr("Станция SHOUTcast недоступна")));
            }
            for line in lines.lines() {
                if let Some((key, value)) = line.split_once(':') {
                    if key.eq_ignore_ascii_case("icy-metaint") {
                        interval = value.trim().parse().unwrap_or(0);
                    }
                    if key.eq_ignore_ascii_case("icy-charset") {
                        charset = Encoding::for_label(value.trim().as_bytes());
                    }
                }
            }
            prefix.drain(..end + 4);
        }
        let start = String::from_utf8_lossy(&prefix[..prefix.len().min(128)]);
        let start = start
            .trim_start_matches('\u{feff}')
            .trim_start()
            .to_ascii_lowercase();
        if start.starts_with("<html")
            || start.starts_with("<!doctype")
            || kind.contains("text/html")
        {
            return Err(io::Error::other(tr(
                "Нужна прямая ссылка на аудиопоток, а не адрес сайта",
            )));
        }
        if start.starts_with("#extm3u")
            || start.starts_with("[playlist]")
            || start.starts_with("http://")
            || start.starts_with("https://")
            || ((kind.contains("mpegurl")
                || kind.contains("scpls")
                || [".m3u", ".m3u8", ".pls"]
                    .iter()
                    .any(|ext| url.path().to_ascii_lowercase().ends_with(*ext)))
                && !start.contains(['\0', '\u{fffd}']))
        {
            let bytes = http.collect(response, prefix, PLAYLIST_LIMIT)?;
            let playlist = String::from_utf8_lossy(&bytes);
            let playlist = playlist.trim_start_matches('\u{feff}').trim();
            if playlist.lines().any(|line| {
                line.starts_with("#EXT-X-TARGETDURATION")
                    || line.starts_with("#EXT-X-MEDIA-SEQUENCE")
            }) {
                return Ok(Box::new(Hls::new(http, url, playlist)?));
            }
            url = playlist_url(&url, playlist)?;
            continue;
        }
        let body = Body {
            http,
            response,
            chunk: Cursor::new(prefix),
        };
        if interval == 0 {
            return Ok(Box::new(body));
        }
        return Ok(Box::new(Icy {
            body,
            interval,
            left: interval,
            events,
            previous: None,
            charset,
        }));
    }
    Err(io::Error::other(tr("Слишком много вложенных плейлистов")))
}

fn playlist_url(url: &Url, text: &str) -> io::Result<Url> {
    let pls = text.to_ascii_lowercase().starts_with("[playlist]");
    for line in text.lines().map(str::trim) {
        if line.starts_with("#EXT-X-MEDIA:") && line.contains("TYPE=AUDIO") {
            if let Some((_, tail)) = line.split_once("URI=\"") {
                if let Some((uri, _)) = tail.split_once('"') {
                    return link(url, uri);
                }
            }
        }
    }
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        let value = if pls {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if !key.to_ascii_lowercase().starts_with("file") {
                continue;
            }
            value.trim()
        } else {
            line
        };
        // An empty PLS entry resolves to the current playlist, causing a loop.
        if value.is_empty() {
            continue;
        }
        if let Ok(next) = link(url, value) {
            return Ok(next);
        }
    }
    Err(io::Error::other(tr("В плейлисте нет радиостанций")))
}

struct Hls {
    http: Http,
    url: Url,
    queue: VecDeque<(Url, bool)>,
    next: Option<u64>,
    buffer: Cursor<Vec<u8>>,
    ended: bool,
    delay: Duration,
    audio_pid: Option<u16>,
}

impl Hls {
    fn new(http: Http, url: Url, playlist: &str) -> io::Result<Self> {
        let mut hls = Self {
            http,
            url,
            queue: VecDeque::new(),
            next: None,
            buffer: Cursor::new(Vec::new()),
            ended: false,
            delay: Duration::from_secs(1),
            audio_pid: None,
        };
        hls.update(playlist)?;
        Ok(hls)
    }

    fn update(&mut self, playlist: &str) -> io::Result<()> {
        let mut seq = 0u64;
        let mut gap = false;
        let mut discontinuity = false;
        for line in playlist.lines().map(str::trim) {
            if let Some(number) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
                seq = number.trim().parse().map_err(io::Error::other)?;
            } else if let Some(seconds) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
                self.delay = Duration::from_millis(
                    seconds.trim().parse::<u64>().unwrap_or(2).clamp(1, 8) * 500,
                );
            } else if line.starts_with("#EXT-X-KEY:") && !line.contains("METHOD=NONE") {
                return Err(io::Error::other(tr("Зашифрованный HLS не поддерживается")));
            } else if line.starts_with("#EXT-X-MAP:") || line.starts_with("#EXT-X-BYTERANGE:") {
                return Err(io::Error::other(tr(
                    "Нужен HLS с аудио AAC, MP3 или MPEG-TS",
                )));
            } else if line == "#EXT-X-ENDLIST" {
                self.ended = true;
            } else if line == "#EXT-X-GAP" {
                gap = true;
            } else if line == "#EXT-X-DISCONTINUITY" {
                discontinuity = true;
            } else if !line.is_empty() && !line.starts_with('#') {
                // A missing segment still consumes a sequence number.
                if !gap {
                    if seq >= self.next.unwrap_or(0) {
                        self.queue
                            .push_back((link(&self.url, line)?, discontinuity));
                    }
                    discontinuity = false;
                }
                gap = false;
                seq = seq.saturating_add(1);
            }
        }
        // Start near the live edge instead of downloading hours of old segments.
        if !self.ended && self.next.is_none() {
            while self.queue.len() > 2 {
                self.queue.pop_front();
            }
        }
        self.next = Some(seq.max(self.next.unwrap_or(0)));
        Ok(())
    }

    fn pop_segment(&mut self) -> Option<Url> {
        let (url, discontinuity) = self.queue.pop_front()?;
        // Track IDs may change at a discontinuity. Reset only when we reach
        // that boundary, since earlier segments can still be queued.
        if discontinuity {
            self.audio_pid = None;
        }
        Some(url)
    }

    fn next_segment(&mut self) -> io::Result<bool> {
        let start = Instant::now();
        while self.queue.is_empty() {
            if self.ended {
                return Ok(false);
            }
            if start.elapsed() > Duration::from_secs(24) {
                return Err(io::Error::other(tr("Станция перестала обновлять HLS")));
            }
            let response = self.http.get(&self.url, false)?;
            self.url = response.url().clone();
            let bytes = self.http.collect(response, Vec::new(), PLAYLIST_LIMIT)?;
            self.update(&String::from_utf8_lossy(&bytes))?;
            if self.queue.is_empty() && !self.ended {
                let until = Instant::now() + self.delay;
                while Instant::now() < until {
                    self.http.session.check()?;
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
        let url = self.pop_segment().expect("non-empty segment list");
        let response = self.http.get(&url, false)?;
        let bytes = self.http.collect(response, Vec::new(), SEGMENT_LIMIT)?;
        self.buffer = Cursor::new(segment(bytes, &mut self.audio_pid)?);
        Ok(true)
    }
}

impl Read for Hls {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        if dst.is_empty() {
            return Ok(0);
        }
        let n = self.buffer.read(dst)?;
        if n != 0 || !self.next_segment()? {
            return Ok(n);
        }
        self.buffer.read(dst)
    }
}

// HLS packed audio uses an optional timestamp ID3 tag. MPEG-TS uses a PES
// stream id in 0xc0..=0xdf for the audio elementary stream.
fn segment(mut bytes: Vec<u8>, pid: &mut Option<u16>) -> io::Result<Vec<u8>> {
    if bytes.starts_with(b"ID3") && bytes.len() >= 10 {
        let size = bytes[6..10]
            .iter()
            .fold(0usize, |n, b| n * 128 + (b & 127) as usize);
        bytes.drain(..(10 + size).min(bytes.len()));
    }
    if bytes.is_empty() {
        return Err(io::Error::other(tr("Пустой фрагмент HLS")));
    }
    if bytes.first() != Some(&0x47) || bytes.get(188) != Some(&0x47) {
        return Ok(bytes);
    }
    let mut audio = Vec::new();
    for packet in bytes.as_chunks::<188>().0 {
        if packet[0] != 0x47 || packet[1] & 0x80 != 0 || packet[3] & 0x10 == 0 {
            continue;
        }
        let id = u16::from_be_bytes([packet[1] & 31, packet[2]]);
        let mut offset = 4;
        if packet[3] & 0x20 != 0 {
            offset += 1 + packet[4] as usize;
        }
        if packet[1] & 0x40 != 0 {
            let Some(header) = packet.get(offset..offset + 9) else {
                continue;
            };
            if !header.starts_with(&[0, 0, 1]) || !(0xc0..=0xdf).contains(&header[3]) {
                continue;
            }
            if pid.is_none() {
                *pid = Some(id);
            }
            offset += 9 + header[8] as usize;
        }
        if *pid == Some(id) && offset < 188 {
            audio.extend_from_slice(&packet[offset..]);
        }
    }
    if audio.is_empty() {
        return Err(io::Error::other(tr("В HLS не найдена аудиодорожка")));
    }
    Ok(audio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_request_never_connects() {
        let session = Arc::new(Session::default());
        let http = Http::new(session.clone()).unwrap();
        session
            .cancelled
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let url = Url::parse("https://radio.example.org/live.mp3").unwrap();
        assert_eq!(
            http.get(&url, true).unwrap_err().kind(),
            io::ErrorKind::ConnectionAborted
        );
    }

    #[test]
    fn icy_metadata_does_not_leak_into_audio_or_repeat() {
        let mut bytes = Vec::new();
        for value in [
            "Кино — Группа крови",
            "Кино — Группа крови",
            "It's a song",
            "",
        ] {
            let metadata = format!("StreamTitle='{value}';StreamUrl='';");
            let count = metadata.len().div_ceil(16);
            bytes.extend(b"abcd");
            bytes.push(count as u8);
            bytes.extend(metadata.as_bytes());
            bytes.resize(bytes.len() + count * 16 - metadata.len(), 0);
        }
        bytes.extend(b"efgh\0ij");
        let (events, rx) = mpsc::channel();
        let mut stream = Icy {
            body: std::io::BufReader::with_capacity(2, Cursor::new(bytes)),
            interval: 4,
            left: 4,
            events,
            previous: None,
            charset: None,
        };
        let mut pcm = Vec::new();
        stream.read_to_end(&mut pcm).unwrap();
        assert_eq!(pcm, b"abcdabcdabcdabcdefghij");
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            [
                Event::Title("Кино — Группа крови".into()),
                Event::Title("It's a song".into()),
                Event::Title(String::new()),
            ]
        );
        assert_eq!(
            title(b"StreamTitle='\xec\xe8\xf0';", None).as_deref(),
            Some("мир")
        );
        assert_eq!(
            title(b"StreamTitle='Caf\xe9';", None).as_deref(),
            Some("Café")
        );
    }

    #[test]
    fn radio_playlists_resolve_urls_and_prefer_audio_variants() {
        let base = Url::parse("https://radio.example.org/live/index.m3u").unwrap();
        let pls = "[playlist]\nFile1=\nTitle2=Foo\nFile2=../stream";
        assert_eq!(
            playlist_url(&base, pls).unwrap().as_str(),
            "https://radio.example.org/stream"
        );
        let master = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,URI=\"music.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=8192\nvideo.m3u8";
        assert_eq!(
            playlist_url(&base, master).unwrap().as_str(),
            "https://radio.example.org/live/music.m3u8"
        );
        assert!(playlist_url(&base, "#EXTM3U\nfile:///C:/test.mp3").is_err());
        assert!(playlist_url(&base, "https://user:test@radio.example.org/stream").is_err());
    }

    #[test]
    fn hls_live_edge_and_segment_deduplication() {
        let base = Url::parse("https://radio.example.org/live.m3u8").unwrap();
        let http = Http::new(Arc::new(Session::default())).unwrap();
        let mut hls = Hls::new(
            http,
            base,
            "#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:53\nold.ts\na.ts\nb.ts",
        )
        .unwrap();
        assert_eq!(hls.queue.len(), 2);
        assert_eq!(hls.pop_segment().unwrap().path(), "/a.ts");
        hls.queue.clear();
        hls.update("#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:54\na.ts\nb.ts\nc.ts")
            .unwrap();
        assert_eq!(hls.queue.len(), 1);
        assert_eq!(hls.pop_segment().unwrap().path(), "/c.ts");
        assert!(hls.update("#EXT-X-KEY:METHOD=AES-128\nsecret.ts").is_err());
    }

    #[test]
    fn hls_skips_missing_segments_and_resets_audio_pid_at_boundary() {
        let base = Url::parse("https://radio.example.org/live.m3u8").unwrap();
        let http = Http::new(Arc::new(Session::default())).unwrap();
        let mut hls = Hls::new(
            http,
            base,
            "#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:53\na.ts\n#EXT-X-DISCONTINUITY\n#EXT-X-GAP\nmissing.ts\nb.ts",
        )
        .unwrap();
        hls.audio_pid = Some(42);
        assert_eq!(hls.pop_segment().unwrap().path(), "/a.ts");
        assert_eq!(hls.audio_pid, Some(42));
        assert_eq!(hls.pop_segment().unwrap().path(), "/b.ts");
        assert_eq!(hls.audio_pid, None);
        assert!(hls.queue.is_empty());
        hls.update("#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:55\nb.ts\nc.ts")
            .unwrap();
        assert_eq!(hls.pop_segment().unwrap().path(), "/c.ts");
        assert!(hls.queue.is_empty());
    }

    #[test]
    fn hls_ts_only_yields_audio_and_packed_aac_skips_timestamps() {
        let mut ts = vec![0; 188 * 3];
        ts[0..4].copy_from_slice(&[0x47, 0x40, 0x01, 0x10]);
        ts[188..192].copy_from_slice(&[0x47, 0x40, 0x42, 0x10]);
        ts[192..201].copy_from_slice(&[0, 0, 1, 0xc0, 0, 0, 0x80, 0, 0]);
        ts[201..376].fill(42);
        ts[376..380].copy_from_slice(&[0x47, 0x00, 0x42, 0x10]);
        ts[380..].fill(42);
        let mut pid = None;
        assert_eq!(segment(ts, &mut pid).unwrap(), vec![42; 175 + 184]);
        assert_eq!(pid, Some(0x42));
        let tagged = b"ID3\x04\0\0\0\0\0\x02xx\xff\xf1".to_vec();
        assert_eq!(segment(tagged, &mut pid).unwrap(), b"\xff\xf1");
    }
}
