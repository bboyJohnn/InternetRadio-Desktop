use crate::i18n::tr;
use crate::{
    audio::{Audio, Event},
    model::{Entry, Library, Station},
};
use rand::Rng;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Idle,
    Connecting,
    Live,
    Paused,
    Retry,
    Failed,
}

pub struct Player {
    pub audio: Audio,
    pub current: Station,
    pub queue: Vec<Station>,
    position: usize,
    pub phase: Phase,
    pub title: String,
    pub shuffle: bool,
    pub wave: bool,
    pub muted: bool,
    pub deadline: Option<Instant>,
    pub error: String,
    since: Instant,
    attempts: usize,
    skips: usize,
    advance: bool,
    retry_at: Option<Instant>,
    // UI tests exercise the same state transitions without opening audio devices.
    enabled: bool,
}
impl Player {
    pub fn new(lib: &Library, stations: &[Station], enabled: bool) -> Self {
        let current = lib.last.clone().unwrap_or_else(|| stations[0].clone());
        let mut queue = stations.to_vec();
        if !queue.iter().any(|s| s.id == current.id) {
            queue.insert(0, current.clone())
        }
        let mut p = Self {
            audio: Audio::new(),
            current,
            queue,
            position: 0,
            phase: Phase::Idle,
            title: String::new(),
            shuffle: false,
            wave: false,
            muted: false,
            deadline: None,
            error: String::new(),
            since: Instant::now(),
            attempts: 0,
            skips: 0,
            advance: false,
            retry_at: None,
            enabled,
        };
        p.audio.volume(lib.settings.volume as f32 / 100.);
        p.audio.equalizer(lib.settings.eq);
        if lib.settings.autoplay && lib.last.is_some() {
            p.connect();
        }
        p
    }
    pub fn active(&self) -> bool {
        matches!(self.phase, Phase::Live | Phase::Retry | Phase::Connecting)
    }
    pub fn status(&self) -> &str {
        match self.phase {
            Phase::Idle => tr("Готово к эфиру"),
            Phase::Connecting => tr("Подключение…"),
            Phase::Paused => tr("Пауза"),
            Phase::Retry => {
                if self.advance {
                    tr("Ищем другую станцию…")
                } else {
                    tr("Восстанавливаем соединение…")
                }
            }
            Phase::Failed => tr("Нет сигнала · Нажмите для повтора"),
            Phase::Live => {
                if self.title.is_empty() {
                    tr("В прямом эфире")
                } else {
                    &self.title
                }
            }
        }
    }
    pub fn stop(&mut self) {
        self.audio.stop();
        self.phase = Phase::Paused;
        self.retry_at = None;
    }
    pub fn toggle(&mut self) {
        if self.active() {
            self.stop()
        } else {
            self.attempts = 0;
            self.skips = 0;
            self.connect()
        }
    }
    fn connect(&mut self) {
        self.retry_at = None;
        self.title.clear();
        self.error.clear();
        self.since = Instant::now();
        self.phase = Phase::Connecting;
        if self.enabled {
            self.audio.play(&self.current.url)
        }
    }
    pub fn start(&mut self, items: &[Station], index: usize, wave: bool) {
        if let Some(s) = items.get(index) {
            self.current = s.clone();
            self.queue = items.to_vec();
            self.position = index;
            self.wave = wave;
            if wave {
                self.shuffle = false
            }
            self.skips = 0;
            self.attempts = 0;
            self.connect();
        }
    }
    pub fn index(&self) -> usize {
        // History can contain the same station more than once. Keep the exact
        // occurrence unless the queue has since been reordered or edited.
        if self
            .queue
            .get(self.position)
            .is_some_and(|s| s.id == self.current.id)
        {
            return self.position;
        }
        self.queue
            .iter()
            .position(|s| s.id == self.current.id)
            .unwrap_or(0)
    }
    pub fn step(&mut self, forward: bool) {
        let n = self.queue.len();
        if n == 0 {
            return;
        }
        let delta = if self.shuffle && n > 1 {
            rand::thread_rng().gen_range(1..n)
        } else if forward {
            1
        } else {
            n - 1
        };
        self.position = (self.index() + delta) % n;
        self.current = self.queue[self.position].clone();
        self.attempts = 0;
        self.connect()
    }
    fn event(&mut self, event: Event, lib: &mut Library, now: Instant) -> bool {
        match event {
            Event::Title(s) => self.title = s,
            Event::Playing => {
                self.phase = Phase::Live;
                self.since = now;
                lib.last = Some(self.current.clone());
                if lib
                    .history
                    .first()
                    .is_some_and(|e| e.station.id == self.current.id)
                {
                    lib.history.remove(0);
                }
                lib.history.insert(
                    0,
                    Entry {
                        station: self.current.clone(),
                        at: chrono::Utc::now().timestamp_millis(),
                    },
                );
                lib.history.truncate(300);
                return true;
            }
            Event::Error(e) => {
                self.audio.stop();
                self.error = e;
                self.advance = self.wave && self.skips < self.queue.len().saturating_sub(1).min(3);
                let wait = if self.advance {
                    self.skips += 1;
                    1000
                } else if lib.settings.reconnect && self.attempts < 3 {
                    self.attempts += 1;
                    [1500, 4400, 10000][self.attempts - 1]
                } else {
                    self.phase = Phase::Failed;
                    return false;
                };
                self.phase = Phase::Retry;
                self.retry_at = Some(now + Duration::from_millis(wait));
            }
        }
        false
    }
    pub fn tick(&mut self, lib: &mut Library, now: Instant) -> bool {
        // The fade is relative to the user's volume, never stored in their profile.
        let fade = self.deadline.map_or(1., |t| {
            (t.saturating_duration_since(now).as_secs_f32() / 20.).min(1.)
        });
        self.audio.volume(if self.muted {
            0.
        } else {
            lib.settings.volume as f32 / 100. * fade
        });
        if self.deadline.is_some_and(|t| t <= now) {
            self.deadline = None;
            self.stop();
            return false;
        }
        let mut updated = false;
        while let Some(event) = self.audio.poll() {
            updated |= self.event(event, lib, now);
        }
        if self.retry_at.is_some_and(|t| t <= now) {
            if self.advance {
                self.step(true)
            } else {
                self.connect()
            }
        }
        let elapsed = now.saturating_duration_since(self.since).as_secs();
        if self.phase == Phase::Connecting && elapsed > 24 {
            self.event(Event::Error(tr("Станция не отвечает").into()), lib, now);
        } else if self.phase == Phase::Live {
            if elapsed > 15 {
                self.skips = 0;
                self.attempts = 0;
            }
            let minutes = lib.settings.wave_interval as u64;
            if self.wave && self.queue.len() > 1 && minutes > 0 && elapsed >= minutes * 60 {
                self.step(true)
            }
        }
        updated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_history_entries_do_not_trap_the_queue() {
        let queue: Vec<_> = ["A", "B", "A", "C"]
            .into_iter()
            .map(|id| Station {
                id: id.into(),
                ..Default::default()
            })
            .collect();
        let mut player = Player::new(&Library::default(), &queue, false);
        player.start(&queue, 0, false);
        for expected in [1, 2, 3, 0] {
            player.step(true);
            assert_eq!(player.index(), expected);
        }
        player.start(&queue, 2, false);
        assert_eq!(player.index(), 2);
        player.step(false);
        assert_eq!(player.current.id, "B");
        player.queue.swap(1, 3);
        assert_eq!(player.index(), 3);
        player.queue.remove(0);
        assert_eq!(player.index(), 2);
        player.queue.insert(0, queue[0].clone());
        assert_eq!(player.index(), 3);
        player.step(true);
        assert_eq!(player.index(), 0);
    }

    #[test]
    fn wave_fails_over_and_records_actual_playback() {
        let mut l = Library::default();
        let q: Vec<_> = (0..4)
            .map(|i| Station {
                id: i.to_string(),
                ..Default::default()
            })
            .collect();
        let mut p = Player::new(&l, &q, false);
        p.start(&q, 1, true);
        let t = Instant::now();
        p.event(Event::Error("timeout".into()), &mut l, t);
        assert!(l.history.is_empty());
        p.tick(&mut l, t + Duration::from_secs(2));
        assert_eq!(p.index(), 2);
        p.event(Event::Playing, &mut l, t);
        assert_eq!(l.last.as_ref().unwrap().id, "2");
        assert_eq!(l.history.len(), 1);
        l.settings.wave_interval = 5;
        p.tick(&mut l, t + Duration::from_secs(300));
        assert_eq!(p.index(), 3);
        p.deadline = Some(t);
        p.tick(&mut l, t);
        assert_eq!(p.phase, Phase::Paused);
    }
    #[test]
    fn stop_cancels_pending_retry() {
        let mut l = Library::default();
        let mut p = Player::new(&l, &[Station::default()], false);
        let t = Instant::now();
        p.event(Event::Error("offline".into()), &mut l, t);
        p.stop();
        p.tick(&mut l, t + Duration::from_secs(100));
        assert_eq!(p.phase, Phase::Paused)
    }
}
