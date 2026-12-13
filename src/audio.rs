//! Live audio. Each station has its own decoder thread, cancellation flag,
//! event receiver and meter. Replacing a station never blocks the GUI on I/O.
mod dsp;
mod network;

use crate::i18n::{msg, tr};
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rodio::{OutputStream, OutputStreamBuilder, Sink};
use symphonia::core::{
    audio::SampleBuffer,
    errors::Error as DecodeError,
    io::{MediaSource, MediaSourceStream},
    probe::Hint,
};

#[derive(Debug, PartialEq)]
pub enum Event {
    Playing,
    Title(String),
    Error(String),
}

struct Controls {
    volume: AtomicU32,
    eq: [AtomicU32; 6],
}

struct Session {
    cancelled: AtomicBool,
    levels: [AtomicU32; 64],
}

impl Default for Session {
    fn default() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            levels: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }
}

impl Session {
    fn check(&self) -> io::Result<()> {
        if self.cancelled.load(Relaxed) {
            Err(io::Error::from(io::ErrorKind::ConnectionAborted))
        } else {
            Ok(())
        }
    }
}

pub struct Audio {
    controls: Arc<Controls>,
    running: Option<(Arc<Session>, mpsc::Receiver<Event>)>,
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

impl Audio {
    pub fn new() -> Self {
        Self {
            controls: Arc::new(Controls {
                volume: AtomicU32::new(1.0_f32.to_bits()),
                eq: Default::default(),
            }),
            running: None,
        }
    }

    pub fn play(&mut self, url: &str) {
        self.stop();
        let session = Arc::new(Session::default());
        let (sender, events) = mpsc::channel();
        self.running = Some((session.clone(), events));
        let controls = self.controls.clone();
        let url = url.to_owned();
        let failed = sender.clone();
        let language = crate::i18n::current().code;
        let started = thread::Builder::new()
            .name("radio-decoder".into())
            .spawn(move || {
                crate::i18n::select(language);
                let result = run(&url, controls, &session, &sender);
                if !session.cancelled.load(Relaxed) {
                    let reason = result
                        .err()
                        .unwrap_or_else(|| tr("Эфир завершён").to_owned());
                    let _ = sender.send(Event::Error(reason));
                }
            });
        if let Err(e) = started {
            let _ = failed.send(Event::Error(msg("Не удалось запустить плеер: {}", &[&e])));
        }
    }

    pub fn stop(&mut self) {
        if let Some((session, _)) = self.running.take() {
            session.cancelled.store(true, Relaxed);
        }
    }

    pub fn poll(&mut self) -> Option<Event> {
        let (_, events) = self.running.as_ref()?;
        let event = match events.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Event::Error(tr("Декодер остановился").to_owned())
            }
        };
        if matches!(event, Event::Error(_)) {
            self.stop();
        }
        Some(event)
    }

    pub fn volume(&self, value: f32) {
        if value.is_finite() {
            self.controls
                .volume
                .store(value.clamp(0.0, 1.0).to_bits(), Relaxed);
        }
    }

    pub fn equalizer(&self, db: [f32; 6]) {
        for (target, gain) in self.controls.eq.iter().zip(db) {
            if gain.is_finite() {
                target.store(gain.clamp(-12.0, 12.0).to_bits(), Relaxed);
            }
        }
    }

    pub fn spectrum(&self) -> [f32; 64] {
        let Some((session, _)) = &self.running else {
            return [0.0; 64];
        };
        std::array::from_fn(|i| f32::from_bits(session.levels[i].load(Relaxed)))
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop();
    }
}

// MediaSource is Sync even though the decoder reads exclusively via &mut self.
// get_mut avoids taking a lock on the decoding path.
struct Live(Mutex<Box<dyn Read + Send>>);

impl Read for Live {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        self.0
            .get_mut()
            .map_err(|_| io::Error::other(tr("Поток остановлен")))?
            .read(dst)
    }
}

impl Seek for Live {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

impl MediaSource for Live {
    fn is_seekable(&self) -> bool {
        false
    }
    fn byte_len(&self) -> Option<u64> {
        None
    }
}

fn decode(
    source: Box<dyn Read + Send>,
    session: &Session,
    mut output: impl FnMut(u32, u16, &[f32]) -> Result<(), String>,
) -> Result<(), String> {
    let source = MediaSourceStream::new(Box::new(Live(Mutex::new(source))), Default::default());
    let mut format = symphonia::default::get_probe()
        .format(
            &Hint::new(),
            source,
            &Default::default(),
            &Default::default(),
        )
        .map_err(|e| msg("Не удалось распознать аудиопоток: {}", &[&e]))?
        .format;
    let track = format
        .default_track()
        .ok_or(tr("В потоке нет аудиодорожки"))?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &Default::default())
        .map_err(|e| msg("Неподдерживаемый аудиокодек: {}", &[&e]))?;
    let mut damaged = 0;
    let mut pcm: Option<SampleBuffer<f32>> = None;
    while !session.cancelled.load(Relaxed) {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(DecodeError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(msg("Поток прерван: {}", &[&e])),
        };
        if packet.track_id() != id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(audio) => audio,
            Err(DecodeError::DecodeError(_)) if damaged < 24 => {
                damaged += 1;
                continue;
            }
            Err(e) => return Err(msg("Ошибка декодирования: {}", &[&e])),
        };
        if decoded.frames() == 0 {
            continue;
        }
        damaged = 0;
        let spec = *decoded.spec();
        let channels = spec.channels.count();
        if !(1..=8).contains(&channels) || !(4000..=384000).contains(&spec.rate) {
            return Err(tr("Неизвестный формат звука").into());
        }
        if pcm
            .as_ref()
            .is_none_or(|buf| buf.capacity() < decoded.frames() * channels)
        {
            pcm = Some(SampleBuffer::new(decoded.capacity() as u64, spec));
        }
        let samples = pcm.as_mut().expect("PCM storage allocated");
        samples.copy_interleaved_ref(decoded);
        output(spec.rate, channels as u16, samples.samples())?;
    }
    Ok(())
}

struct Output {
    rate: u32,
    channels: u16,
    blocks: mpsc::SyncSender<Box<[f32]>>,
    sink: Sink,
    _device: OutputStream,
}

impl Output {
    fn open(
        rate: u32,
        channels: u16,
        controls: &Arc<Controls>,
        session: &Arc<Session>,
    ) -> Result<Self, String> {
        let mut device = OutputStreamBuilder::open_default_stream()
            .map_err(|e| msg("Нет устройства воспроизведения: {}", &[&e]))?;
        device.log_on_drop(false);
        let sink = Sink::connect_new(device.mixer());
        // Bounded PCM buffer. The sound device never waits on the radio server.
        // About one second at 44.1/48 kHz with common AAC or MP3 packet sizes.
        let (blocks, input) = mpsc::sync_channel(48);
        sink.append(dsp::RadioSource::new(
            rate,
            channels,
            input,
            controls.clone(),
            session.clone(),
        ));
        Ok(Self {
            rate,
            channels,
            blocks,
            sink,
            _device: device,
        })
    }

    fn send(&self, session: &Session, samples: &[f32]) -> Result<(), String> {
        for part in samples.chunks(2048 * self.channels as usize) {
            let mut block: Box<[f32]> = part.into();
            let start = Instant::now();
            loop {
                if session.cancelled.load(Relaxed) {
                    return Ok(());
                }
                match self.blocks.try_send(block) {
                    Ok(()) => break,
                    Err(mpsc::TrySendError::Full(data))
                        if start.elapsed() < Duration::from_secs(5) =>
                    {
                        block = data;
                        thread::sleep(Duration::from_millis(4));
                    }
                    _ => return Err(tr("Устройство воспроизведения не отвечает").into()),
                }
            }
        }
        Ok(())
    }

    fn finish(self, session: &Session) {
        drop(self.blocks);
        let start = Instant::now();
        while !session.cancelled.load(Relaxed)
            && !self.sink.empty()
            && start.elapsed() < Duration::from_secs(4)
        {
            thread::sleep(Duration::from_millis(12));
        }
    }
}

fn run(
    url: &str,
    controls: Arc<Controls>,
    session: &Arc<Session>,
    events: &mpsc::Sender<Event>,
) -> Result<(), String> {
    let source = network::open(url, session.clone(), events.clone()).map_err(|e| e.to_string())?;
    let mut output: Option<Output> = None;
    let result = decode(source, session, |rate, channels, samples| {
        if let Some(device) = &output {
            if (rate, channels) != (device.rate, device.channels) {
                return Err(tr("Станция изменила формат эфира").into());
            }
            device.send(session, samples)
        } else {
            let device = Output::open(rate, channels, &controls, session)?;
            device.send(session, samples)?;
            output = Some(device);
            let _ = events.send(Event::Playing);
            Ok(())
        }
    });
    if let Some(device) = output {
        device.finish(session);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    // Explicit online verification. No audio device is opened or files written.
    fn check_live(url: &str) {
        let session = Arc::new(Session::default());
        let (tx, rx) = mpsc::channel();
        let source = network::open(url, session.clone(), tx).expect("station connection");
        let mut frames = 0;
        let mut peak = 0.0_f32;
        let mut rate = 0;
        decode(source, &session, |hz, channels, block| {
            rate = hz;
            frames += block.len() / usize::from(channels);
            assert!(block.iter().all(|sample| sample.is_finite()));
            peak = block.iter().map(|sample| sample.abs()).fold(peak, f32::max);
            if frames >= hz as usize * 2 {
                session.cancelled.store(true, Relaxed);
            }
            Ok(())
        })
        .expect("live decode");
        eprintln!(
            "{url} {frames} frames, {rate} Hz, peak {peak:.4}, {:?}",
            rx.try_iter().collect::<Vec<_>>()
        );
        assert!(rate > 0 && frames >= rate as usize * 2 && peak > 0.00001);
    }

    #[test]
    #[ignore = "requests a public MP3 radio stream"]
    fn live_mp3() {
        check_live("https://stream.radioparadise.com/mp3-320");
    }

    #[test]
    #[ignore = "requests a public AAC radio stream"]
    fn live_aac() {
        check_live("https://radiorecord.hostingradio.ru/rr_main96.aacp");
    }

    #[test]
    fn decode_pcm_through_non_seekable_media_source() {
        let mut wav = b"RIFF".to_vec();
        wav.extend(16036_u32.to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(8000_u32.to_le_bytes());
        wav.extend(16000_u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend(16000_u32.to_le_bytes());
        for _ in 0..8000 {
            wav.extend(16384_i16.to_le_bytes());
        }
        let mut total = 0;
        decode(
            Box::new(Cursor::new(wav)),
            &Session::default(),
            |rate, ch, frames| {
                assert_eq!((rate, ch), (8000, 1));
                assert!(frames.iter().all(|v| (*v - 0.5).abs() < 0.001));
                total += frames.len();
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(total, 8000);
    }

    #[test]
    fn stop_discards_pending_events_and_levels() {
        let mut audio = Audio::new();
        let (send, receive) = mpsc::channel();
        let session = Arc::new(Session::default());
        audio.running = Some((session.clone(), receive));
        send.send(Event::Playing).unwrap();
        session.levels[3].store(1.0f32.to_bits(), Relaxed);
        assert_eq!(audio.spectrum()[3], 1.0);
        audio.stop();
        assert!(audio.poll().is_none());
        assert_eq!(audio.spectrum(), [0.0; 64]);
        assert!(session.cancelled.load(Relaxed));
        assert!(send.send(Event::Title("late".into())).is_err());
    }
}
