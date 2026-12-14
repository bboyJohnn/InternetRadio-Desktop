use crate::i18n::{msg, tr};
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use url::Url;
use uuid::Uuid;

const PROFILE_LIMIT: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Station {
    pub id: String,
    pub name: String,
    pub url: String,
    pub logo: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub local_logo: String,
    pub country: String,
    pub code: String,
    pub tags: Vec<String>,
    pub bitrate: u32,
    pub codec: String,
    pub homepage: String,
    pub votes: u32,
    pub clicks: u32,
    pub hls: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub station: Station,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub ids: Vec<String>,
    #[serde(skip_serializing_if = "crate::covers::Cover::is_plain")]
    pub cover: crate::covers::Cover,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ListenerPosition {
    BelowName,
    AfterHeart,
    #[default]
    #[serde(other)]
    BesideName,
}

pub const LISTENER_SIZE: std::ops::RangeInclusive<u8> = 10..=18;
pub const PLAYER_TEXT_SIZE: std::ops::RangeInclusive<u8> = 12..=20;
pub const DEFAULT_LISTENER_SIZE: u8 = 13;
pub const DEFAULT_PLAYER_TEXT_SIZE: u8 = 15;

/// The master switch preserves individual choices. Older profiles show all counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MenuCounts {
    pub enabled: bool,
    pub genres: bool,
    pub countries: bool,
    pub mixes: bool,
    pub favorites: bool,
    pub history: bool,
    pub custom: bool,
    pub folders: bool,
}

impl Default for MenuCounts {
    fn default() -> Self {
        Self {
            enabled: true,
            genres: true,
            countries: true,
            mixes: true,
            favorites: true,
            history: true,
            custom: true,
            folders: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub ui_scale: u16,
    pub android_logo: bool,
    pub menu_counts: MenuCounts,
    pub show_sidebar_queue: bool,
    pub station_grid: bool,
    /// Zero selects an adaptive number of cards per row.
    pub grid_columns: u8,
    pub volume: u8,
    pub theme: String,
    pub accent: String,
    pub close_to_tray: bool,
    pub reconnect: bool,
    pub autoplay: bool,
    pub animate: bool,
    pub show_listeners: bool,
    pub listener_position: ListenerPosition,
    pub listener_size: u8,
    pub player_text_size: u8,
    pub eq: [f32; 6],
    pub scene: String,
    pub wave_mood: String,
    pub wave_genre: String,
    pub wave_hue: u16,
    pub wave_saturation: u16,
    pub wave_motion: bool,
    pub wave_interval: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "ru".into(),
            ui_scale: 100,
            android_logo: true,
            menu_counts: MenuCounts::default(),
            show_sidebar_queue: true,
            station_grid: false,
            grid_columns: 0,
            volume: 65,
            theme: "dark".into(),
            accent: "#b29aff".into(),
            close_to_tray: false,
            reconnect: true,
            autoplay: false,
            animate: true,
            show_listeners: true,
            listener_position: ListenerPosition::default(),
            listener_size: DEFAULT_LISTENER_SIZE,
            player_text_size: DEFAULT_PLAYER_TEXT_SIZE,
            eq: [0.; 6],
            scene: "wave".into(),
            wave_mood: "any".into(),
            wave_genre: String::new(),
            wave_hue: 258,
            wave_saturation: 100,
            wave_motion: true,
            wave_interval: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Library {
    pub settings: Settings,
    pub favorites: Vec<Station>,
    pub history: Vec<Entry>,
    pub custom: Vec<Station>,
    pub folders: Vec<Folder>,
    pub last: Option<Station>,
}

pub fn web_url(s: &str) -> Option<String> {
    let s = s.trim();
    let (scheme, rest) = s.split_once("://")?;
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
        || rest.starts_with('/')
        || s.len() > 4096
        || s.chars().any(|c| c == '\\' || c.is_control())
    {
        return None;
    }
    let url = Url::parse(s).ok()?;
    if !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.as_str().len() > 4096
    {
        return None;
    }
    Some(url.to_string())
}

pub(crate) fn clean(s: &str, max: usize) -> String {
    s.trim()
        .chars()
        .take(max)
        .map(|c| {
            if c.is_control() || matches!(c, '\u{200b}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}') {
                ' '
            } else {
                c
            }
        })
        .collect::<String>().trim().to_owned()
}

impl Station {
    pub(crate) fn sanitize(&mut self) -> bool {
        let Some(url) = web_url(&self.url) else {
            return false;
        };
        self.url = url;
        self.name = clean(&self.name, 200);
        if self.name.is_empty() {
            self.name = Url::parse(&self.url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_default();
        }
        self.logo = web_url(&self.logo).unwrap_or_default();
        self.homepage = web_url(&self.homepage).unwrap_or_default();
        if !self
            .local_logo
            .strip_prefix("assets/logos/")
            .is_some_and(|name| {
                !name.starts_with('.')
                    && name.len() <= 150
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
        {
            self.local_logo.clear();
        }
        self.code.make_ascii_uppercase();
        if self.code.len() != 2 || !self.code.bytes().all(|b| b.is_ascii_uppercase()) {
            self.code.clear();
        }
        self.country = clean(&self.country, 100);
        self.codec = clean(&self.codec, 32);
        self.tags.truncate(40);
        self.tags.retain_mut(|s| {
            *s = clean(s, 80);
            !s.is_empty()
        });
        self.hls |= self
            .url
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .ends_with(".m3u8");
        true
    }
}

impl Settings {
    /// Used only when portable mode creates a profile. Never seed the library
    /// itself or replace an existing user's preferences on an upgrade.
    pub(crate) fn portable_defaults() -> Self {
        Self {
            volume: 8,
            scene: "city".into(),
            accent: String::new(),
            wave_hue: 310,
            wave_saturation: 99,
            grid_columns: 5,
            menu_counts: MenuCounts {
                enabled: false,
                ..MenuCounts::default()
            },
            show_sidebar_queue: false,
            ..Self::default()
        }
    }

    fn normalize(&mut self) {
        self.language = crate::i18n::language(&self.language).code.to_owned();
        self.ui_scale = crate::zoom::normalize(self.ui_scale);
        if !(2..=8).contains(&self.grid_columns) {
            self.grid_columns = 0;
        }
        self.volume = self.volume.min(100);
        self.listener_size = self
            .listener_size
            .clamp(*LISTENER_SIZE.start(), *LISTENER_SIZE.end());
        self.player_text_size = self
            .player_text_size
            .clamp(*PLAYER_TEXT_SIZE.start(), *PLAYER_TEXT_SIZE.end());
        self.wave_hue = self.wave_hue.min(360);
        self.wave_saturation = self.wave_saturation.clamp(50, 160);
        if !matches!(self.wave_interval, 0 | 5 | 15 | 30 | 60) {
            self.wave_interval = 0;
        }
        self.eq.iter_mut().for_each(|v| *v = v.clamp(-9., 9.));
        if !matches!(self.scene.as_str(), "wave" | "north" | "city" | "ether") {
            self.scene = "wave".into();
        }
        if !matches!(self.theme.as_str(), "light" | "dark" | "system") {
            self.theme = "dark".into();
        }
        if !self.accent.is_empty()
            && !(self.accent.len() == 7
                && self.accent.starts_with('#')
                && self.accent.bytes().skip(1).all(|b| b.is_ascii_hexdigit()))
        {
            self.accent = Self::default().accent;
        }
        if !matches!(
            self.wave_mood.as_str(),
            "any" | "calm" | "energy" | "focus" | "hits"
        ) {
            self.wave_mood = "any".into();
        }
        self.wave_genre = clean(&self.wave_genre, 80);
    }
}

pub(crate) fn read_limited(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| msg("Не удалось прочитать {}. {}", &[&path.display(), &e]))?;
    if bytes.len() > max {
        return Err(msg(
            "Размер файла превышает {} МБ.",
            &[&(max / 1024 / 1024)],
        ));
    }
    Ok(bytes)
}

// The temporary file is on the same volume. A failed write never truncates the previous library.
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_file_name(format!(".internet-radio-{}.tmp", Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| msg("Не удалось создать временный файл. {}", &[&e]))?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = result.and_then(|()| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(msg("Не удалось сохранить {}. {}", &[&path.display(), &e]));
    }
    Ok(())
}

fn app_data() -> Result<PathBuf, String> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| BaseDirs::new().map(|dirs| dirs.config_dir().to_path_buf()))
        .ok_or_else(|| tr("Не удалось определить папку профиля.").to_owned())
}

enum Profile {
    Standard(PathBuf),
    Portable(PathBuf),
}

impl Profile {
    fn detect(
        exe: &Path,
        standard: impl FnOnce() -> Result<PathBuf, String>,
    ) -> Result<Self, String> {
        let dir = exe
            .parent()
            .ok_or(tr("Не удалось определить папку программы."))?;
        let marker = dir.join("portable.flag");
        match fs::symlink_metadata(&marker) {
            Ok(info) if info.is_file() => Ok(Self::Portable(dir.join("Data"))),
            Ok(_) => Err(msg("Ожидался файл {}.", &[&marker.display()])),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => standard().map(Self::Standard),
            Err(e) => Err(msg("Не удалось проверить {}. {}", &[&marker.display(), &e])),
        }
    }

    fn directory(&self) -> PathBuf {
        match self {
            Self::Standard(app_data) => app_data.join("Internet Radio Rust"),
            Self::Portable(dir) => dir.clone(),
        }
    }
}

// Pin the choice for this process. Moving or removing the marker during playback
// must never redirect a pending save into a different profile.
fn profile() -> Result<&'static Profile, String> {
    static PROFILE: OnceLock<Result<Profile, String>> = OnceLock::new();
    PROFILE
        .get_or_init(|| {
            let exe = std::env::current_exe()
                .map_err(|e| msg("Не удалось определить путь программы. {}", &[&e]))?;
            Profile::detect(&exe, app_data)
        })
        .as_ref()
        .map_err(Clone::clone)
}

pub(crate) fn is_portable() -> bool {
    matches!(profile(), Ok(Profile::Portable(_)))
}

impl Library {
    pub fn load() -> Result<Self, String> {
        Self::load_from(profile()?)
    }

    fn load_from(profile: &Profile) -> Result<Self, String> {
        let native = profile.directory().join("library.json");
        let exists = |path: &Path| {
            path.try_exists()
                .map_err(|e| msg("Ошибка доступа к профилю {}. {}", &[&path.display(), &e]))
        };
        let old;
        let path = if exists(&native)? {
            &native
        } else if let Profile::Standard(dir) = profile {
            old = dir.join("Internet Radio").join("library.json");
            if !exists(&old)? {
                return Ok(Self::default());
            }
            &old
        } else {
            // Report read-only locations immediately on the first portable launch.
            let lib = Self {
                settings: Settings::portable_defaults(),
                ..Self::default()
            };
            lib.save_to(profile)?;
            return Ok(lib);
        };
        let bytes = read_limited(path, PROFILE_LIMIT)?;
        let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let mut lib: Self = serde_json::from_slice(json).map_err(|e| {
            // The caller can continue in a fresh profile without destroying corrupt user data.
            if path == &native {
                let backup = path.with_file_name(format!("library-{}.broken.json", Uuid::new_v4()));
                if atomic_write(&backup, &bytes).is_ok() {
                    return msg(
                        "Не удалось прочитать медиатеку. Сохранена копия {}. {}",
                        &[&backup.display(), &e],
                    );
                }
            }
            msg(
                "Не удалось прочитать медиатеку {}. {}",
                &[&path.display(), &e],
            )
        })?;
        lib.settings.normalize();
        let valid = |s: &mut Station| !s.id.is_empty() && s.sanitize();
        lib.favorites.retain_mut(valid);
        lib.custom.retain_mut(valid);
        lib.history.retain_mut(|item| valid(&mut item.station));
        lib.history.truncate(300);
        if lib.last.as_mut().is_some_and(|s| !valid(s)) {
            lib.last = None;
        }
        let ids: HashSet<_> = lib.favorites.iter().map(|s| &s.id).collect();
        for folder in &mut lib.folders {
            let mut seen = HashSet::new();
            folder
                .ids
                .retain(|id| ids.contains(id) && seen.insert(id.clone()));
        }
        if path != &native {
            lib.save_to(profile)?;
        }
        Ok(lib)
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(profile()?)
    }

    fn save_to(&self, profile: &Profile) -> Result<(), String> {
        let dir = profile.directory();
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        if bytes.len() > PROFILE_LIMIT {
            return Err(tr("Медиатека превышает 32 МБ.").into());
        }
        fs::create_dir_all(&dir)
            .map_err(|e| msg("Не удалось создать папку {}. {}", &[&dir.display(), &e]))
            .and_then(|()| atomic_write(&dir.join("library.json"), &bytes))
            .map_err(|e| match profile {
                Profile::Standard(_) => e,
                Profile::Portable(_) => msg("Не удалось записать переносимый профиль. Распакуйте приложение в папку с правом записи и проверьте свободное место. {}", &[&e]),
            })
    }

    // Only stations and folder memberships travel through playlists, never user preferences.
    pub fn merge(&mut self, imported: Library) -> usize {
        let before = self.favorites.len();
        let mut known = HashMap::new();
        let mut used = HashSet::new();
        for s in self
            .favorites
            .iter()
            .chain(&self.custom)
            .chain(&self.last)
            .chain(self.history.iter().map(|h| &h.station))
        {
            // Catalog stream addresses can change over time. An older history entry
            // must not redirect an imported URL to a favorite with a different URL.
            if used.insert(s.id.clone()) {
                known.entry(s.url.clone()).or_insert_with(|| s.clone());
            }
        }
        let mut favorite_ids: HashSet<_> = self.favorites.iter().map(|s| s.id.clone()).collect();
        let mut aliases = HashMap::new();
        for mut s in imported.favorites {
            let original = s.id.clone();
            if let Some(item) = known.get(&s.url) {
                s = item.clone();
            } else {
                if s.id.is_empty() || used.contains(&s.id) {
                    s.id = format!("custom-{}", Uuid::new_v4());
                }
                used.insert(s.id.clone());
                known.insert(s.url.clone(), s.clone());
            }
            aliases.insert(original, s.id.clone());
            if favorite_ids.insert(s.id.clone()) {
                self.favorites.push(s);
            }
        }
        // Match the case-insensitive name check in the create/rename dialog.
        let mut folder_indices: HashMap<_, _> = self
            .folders
            .iter()
            .enumerate()
            .map(|(i, f)| (f.name.to_lowercase(), i))
            .collect();
        for f in imported.folders {
            let index = *folder_indices
                .entry(f.name.to_lowercase())
                .or_insert_with(|| {
                    self.folders.push(Folder {
                        id: Uuid::new_v4().to_string(),
                        name: f.name,
                        ids: vec![],
                        cover: Default::default(),
                    });
                    self.folders.len() - 1
                });
            let target = &mut self.folders[index];
            let mut seen: HashSet<_> = target.ids.iter().cloned().collect();
            for id in f.ids.iter().filter_map(|id| aliases.get(id)) {
                if seen.insert(id.clone()) {
                    target.ids.push(id.clone());
                }
            }
        }
        self.favorites.len() - before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_settings_and_unsupported_languages_fall_back_to_russian() {
        let mut settings: Settings = serde_json::from_str(r#"{"volume":33}"#).unwrap();
        assert_eq!(settings.language, "ru");
        settings.language = "invalid".into();
        settings.normalize();
        assert_eq!(settings.language, "ru");
        assert_eq!(settings.volume, 33);
    }
    #[test]
    fn player_settings_keep_their_values_and_load_old_profiles() {
        let old: Settings = serde_json::from_str(r#"{"volume":51}"#).unwrap();
        assert_eq!(old.listener_position, ListenerPosition::BesideName);
        assert_eq!((old.listener_size, old.player_text_size), (13, 15));
        for position in [
            ListenerPosition::BesideName,
            ListenerPosition::BelowName,
            ListenerPosition::AfterHeart,
        ] {
            let custom = Settings {
                listener_position: position,
                listener_size: 11,
                player_text_size: 19,
                show_listeners: false,
                ..Settings::default()
            };
            let json = serde_json::to_string(&custom).unwrap();
            let restored: Settings = serde_json::from_str(&json).unwrap();
            assert_eq!(custom, restored);
        }
        let mut bad: Settings = serde_json::from_str(
            r#"{"listenerPosition":"custom","listenerSize":255,"playerTextSize":0}"#,
        )
        .unwrap();
        bad.normalize();
        assert_eq!(bad.listener_position, ListenerPosition::BesideName);
        assert_eq!((bad.listener_size, bad.player_text_size), (18, 12));
    }
    #[test]
    fn addresses_allow_web_streams_only() {
        assert_eq!(
            web_url(" HTTPS://FM.Example/a b "),
            Some("https://fm.example/a%20b".into())
        );
        for invalid in [
            "file:///tmp/song",
            "ftp://example.com",
            "http://",
            "https://x:y@radio.test/a",
            "http://example.test/a\nb",
        ] {
            assert!(web_url(invalid).is_none());
        }
    }

    #[test]
    fn importing_a_historical_stream_preserves_both_urls_across_restarts() {
        let current = Station {
            id: "station".into(),
            name: "Radio".into(),
            url: "https://radio.example/current".into(),
            ..Default::default()
        };
        let historical = Station {
            url: "https://radio.example/older".into(),
            ..current.clone()
        };
        let mut lib = Library {
            favorites: vec![current.clone()],
            last: Some(current.clone()),
            history: vec![Entry {
                station: historical.clone(),
                at: 123,
            }],
            ..Default::default()
        };
        let imported = Library {
            favorites: vec![historical.clone()],
            folders: vec![Folder {
                id: "f".into(),
                name: "Архив".into(),
                ids: vec![historical.id.clone()],
                cover: Default::default(),
            }],
            ..Default::default()
        };
        assert_eq!(lib.merge(imported.clone()), 1);
        assert_eq!(lib.merge(imported), 0);
        assert_eq!(lib.favorites[0], current);
        assert_eq!(lib.favorites[1].url, historical.url);
        assert_ne!(lib.favorites[1].id, current.id);
        assert_eq!(
            lib.folders[0].ids,
            std::slice::from_ref(&lib.favorites[1].id)
        );
        assert_eq!(lib.history[0].station, historical);
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let profile = Profile::Standard(dir.clone());
        lib.save_to(&profile).unwrap();
        let saved = Library::load_from(&profile).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(saved, lib);
    }

    #[test]
    fn electron_profile_migrates_once_and_preserves_old_file() {
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let profile = Profile::detect(&dir.join("radio.exe"), || Ok(dir.clone())).unwrap();
        assert_eq!(Library::load_from(&profile).unwrap(), Library::default());
        let old_dir = dir.join("Internet Radio");
        let old = old_dir.join("library.json");
        fs::create_dir_all(&old_dir).unwrap();
        let data = r##"{
            "settings":{"theme":"light","closeToTray":true,"volume":150,"accent":"","waveMood":"calm","waveHue":110,"waveSaturation":145,"waveInterval":30,"eq":[20,0,-12,1,1,2]},
            "favorites":[{"id":"a","url":"https://radio.example/live","localLogo":"assets/logos/a.png"}],
            "folders":[{"id":"b","name":"Любимое","ids":["a","a","other"]}],
            "last":{"id":"a","url":"https://radio.example/live"},
            "history":[{"station":{"id":"a","url":"https://radio.example/live"},"at":1797180000000}]
        }"##;
        fs::write(&old, data).unwrap();
        let mut library = Library::load_from(&profile).unwrap();
        assert_eq!(library.settings.volume, 100);
        assert!(library.settings.close_to_tray && library.settings.reconnect);
        assert_eq!(library.settings.eq, [9., 0., -9., 1., 1., 2.]);
        assert_eq!(library.settings.wave_hue, 110);
        assert_eq!(library.settings.wave_saturation, 145);
        assert_eq!(library.settings.accent, "");
        assert_eq!(library.history[0].at, 1797180000000);
        assert_eq!(library.folders[0].ids, ["a"]);
        assert_eq!(library.favorites[0].local_logo, "assets/logos/a.png");
        let path = dir.join("Internet Radio Rust").join("library.json");
        assert!(path.exists());
        library.settings.volume = 17;
        library.settings.language = "en".into();
        library.save_to(&profile).unwrap();
        assert_eq!(Library::load_from(&profile).unwrap(), library);
        assert_eq!(fs::read_to_string(&old).unwrap(), data);
        fs::write(&path, "broken").unwrap();
        assert!(Library::load_from(&profile).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "broken");
        assert_eq!(fs::read_to_string(&old).unwrap(), data);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn portable_profile_is_isolated_and_follows_the_executable() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let folder = root.join("Радио USB");
        fs::create_dir_all(&folder).unwrap();
        let exe = folder.join("radio.exe");
        let regular = Profile::detect(&exe, || Ok(root.join("AppData"))).unwrap();
        let mut installed = Library::default();
        installed.settings.volume = 21;
        installed.save_to(&regular).unwrap();
        let original = fs::read(regular.directory().join("library.json")).unwrap();

        let marker = folder.join("portable.flag");
        fs::write(&marker, "").unwrap();
        let portable = Profile::detect(&exe, || panic!("portable must not query APPDATA")).unwrap();
        let mut library = Library::load_from(&portable).unwrap();
        assert_eq!(library.settings.volume, 8);
        assert_eq!(library.settings.scene, "city");
        assert!(library.settings.accent.is_empty());
        assert_eq!(
            (library.settings.wave_hue, library.settings.wave_saturation),
            (310, 99)
        );
        assert_eq!(library.settings.grid_columns, 5);
        assert!(!library.settings.station_grid);
        assert!(!library.settings.menu_counts.enabled);
        assert!(!library.settings.show_sidebar_queue);
        assert!(library.settings.show_listeners && library.settings.android_logo);
        assert!(!library.settings.autoplay);
        assert_eq!(
            library,
            Library {
                settings: Settings::portable_defaults(),
                ..Library::default()
            }
        );
        assert_eq!(Library::load_from(&portable).unwrap(), library);
        assert!(folder.join("Data/library.json").is_file());
        library.settings.menu_counts.enabled = true;
        library.settings.show_sidebar_queue = true;
        library.settings.volume = 87;
        library.settings.language = "de".into();
        library.favorites.push(Station {
            id: "portable".into(),
            name: "Джаз".into(),
            url: "https://radio.example/live".into(),
            ..Default::default()
        });
        fs::remove_file(&marker).unwrap();
        library.save_to(&portable).unwrap();
        assert_eq!(Library::load_from(&regular).unwrap(), installed);
        assert_eq!(
            fs::read(regular.directory().join("library.json")).unwrap(),
            original
        );

        fs::write(&marker, "").unwrap();
        let moved = root.join("Радио после переноса");
        fs::rename(&folder, &moved).unwrap();
        let reopened =
            Profile::detect(&moved.join("radio.exe"), || panic!("unexpected APPDATA")).unwrap();
        assert_eq!(Library::load_from(&reopened).unwrap(), library);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn portable_errors_never_fall_back_to_the_installed_profile() {
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let exe = dir.join("radio.exe");
        let flag = dir.join("portable.flag");
        fs::create_dir_all(&flag).unwrap();
        let detect = || Profile::detect(&exe, || panic!("unexpected APPDATA"));
        assert!(detect().is_err());
        fs::remove_dir(&flag).unwrap();
        fs::write(&flag, "").unwrap();
        let portable = detect().unwrap();
        let data = dir.join("Data");
        fs::write(&data, "occupied").unwrap();
        assert!(Library::load_from(&portable).is_err());
        let message = Library::default().save_to(&portable).unwrap_err();
        assert!(message.contains("правом записи"));
        assert_eq!(fs::read_to_string(&data).unwrap(), "occupied");
        fs::remove_file(&data).unwrap();
        fs::create_dir(&data).unwrap();
        let path = data.join("library.json");
        fs::write(&path, "broken").unwrap();
        assert!(Library::load_from(&portable).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "broken");
        fs::remove_dir_all(dir).unwrap();
    }
}
