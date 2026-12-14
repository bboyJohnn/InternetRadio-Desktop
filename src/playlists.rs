use crate::i18n::{msg, tr};
use crate::model::{atomic_write, clean, read_limited, web_url, Folder, Library, Station};
use encoding_rs::WINDOWS_1251;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

const MAX_BYTES: usize = 5 * 1024 * 1024;
const MAX_STATIONS: usize = 5000;
const MAX_FOLDERS: usize = 500;
const MAX_LINKS: usize = 20000;
const MAX_LINES: usize = MAX_LINKS * 4;

// A playlist never carries playback history, settings or local artwork paths.
#[derive(Serialize, Default)]
struct Playlist {
    favorites: Vec<Station>,
    folders: Vec<Folder>,
}

pub fn import(path: &Path) -> Result<Library, String> {
    let bytes = read_limited(path, MAX_BYTES)?;
    let legacy;
    let text = match std::str::from_utf8(&bytes) {
        Ok(s) => s,
        Err(_) => {
            legacy = WINDOWS_1251.decode(&bytes).0;
            &legacy
        }
    };
    let list = parse(text)?;
    Ok(Library {
        favorites: list.favorites,
        folders: list.folders,
        ..Library::default()
    })
}

pub fn export(path: &Path, lib: &Library, json: bool) -> Result<(), String> {
    let list = normalize(Playlist {
        favorites: lib.favorites.clone(),
        folders: lib.folders.clone(),
    })?;
    let text = if json {
        serde_json::to_string_pretty(&list).map_err(|e| e.to_string())? + "\n"
    } else {
        to_m3u(&list)?
    };
    if text.len() > MAX_BYTES {
        return Err(tr("Размер плейлиста превышает 5 МБ.").into());
    }
    atomic_write(path, text.as_bytes())
}

// Keep the original desktop app's stable custom IDs for plain stream links.
fn unique_id(raw: &str, fallback: &str, used: &mut HashSet<String>) -> String {
    if raw.len() <= 100
        && raw
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && raw
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        && used.insert(raw.to_owned())
    {
        return raw.to_owned();
    }
    let digest = format!("{:x}", Sha256::digest(fallback.as_bytes()));
    let base = format!("custom-{}", &digest[..24]);
    let mut id = base.clone();
    let mut index = 0;
    while !used.insert(id.clone()) {
        index += 1;
        id = format!("{base}-{index}");
    }
    id
}

fn normalize(raw: Playlist) -> Result<Playlist, String> {
    let mut list = Playlist::default();
    let mut by_url = HashMap::<String, String>::new();
    let mut aliases = HashMap::new();
    let mut used = HashSet::new();
    let empty = raw.favorites.is_empty();
    for mut item in raw.favorites {
        if !item.sanitize() {
            continue;
        }
        let original = std::mem::take(&mut item.id);
        let id = if let Some(id) = by_url.get(&item.url) {
            id.clone()
        } else {
            if list.favorites.len() >= MAX_STATIONS {
                return Err(tr("В списке больше 5000 станций.").into());
            }
            let id = unique_id(&original, &item.url, &mut used);
            item.id = id.clone();
            item.local_logo.clear();
            by_url.insert(item.url.clone(), id.clone());
            list.favorites.push(item);
            id
        };
        if !original.is_empty() {
            aliases.entry(original).or_insert(id);
        }
    }
    if !empty && list.favorites.is_empty() {
        return Err(tr("Не найдены ссылки на потоки HTTP или HTTPS.").into());
    }
    used.clear();
    let mut links = 0;
    for folder in raw.folders {
        let name = clean(&folder.name, 200);
        if name.is_empty() {
            continue;
        }
        if list.folders.len() >= MAX_FOLDERS {
            return Err(tr("В списке больше 500 папок.").into());
        }
        links += folder.ids.len();
        if links > MAX_LINKS {
            return Err(tr("В папках больше 20 000 записей.").into());
        }
        let mut seen = HashSet::new();
        let ids = folder
            .ids
            .iter()
            .filter_map(|raw| aliases.get(raw))
            .filter(|id| seen.insert(*id))
            .cloned()
            .collect();
        let id = unique_id(&folder.id, &format!("folder:{name}"), &mut used);
        // Covers belong to the local profile, including when a playlist is shared.
        list.folders.push(Folder {
            id,
            name,
            ids,
            cover: Default::default(),
        });
    }
    Ok(list)
}

fn parse_json(text: &str) -> Result<Playlist, String> {
    let data: Value =
        serde_json::from_str(text).map_err(|e| msg("Некорректный файл JSON. {}", &[&e]))?;
    let favorites = data
        .as_array()
        .or_else(|| data["favorites"].as_array())
        .ok_or(tr("В файле нет списка избранных станций."))?;
    if favorites.len() > MAX_LINES {
        return Err(tr("Слишком много записей в плейлисте.").into());
    }
    // One invalid station need not prevent importing the rest of the library.
    let mut list = Playlist::default();
    for item in favorites {
        if let Ok(station) = serde_json::from_value(item.clone()) {
            list.favorites.push(station);
        }
    }
    if !favorites.is_empty() && list.favorites.is_empty() {
        return Err(tr("Не удалось прочитать станции из JSON.").into());
    }
    if let Some(folders) = data["folders"].as_array() {
        for folder in folders {
            if let Ok(item) = serde_json::from_value(folder.clone()) {
                list.folders.push(item);
            }
        }
    }
    Ok(list)
}

fn pls_field(line: &str) -> Option<(u32, bool, &str)> {
    let (key, value) = line.split_once('=')?;
    let key = key.trim().to_ascii_lowercase();
    let (file, digits) = if let Some(s) = key.strip_prefix("file") {
        (true, s)
    } else {
        (false, key.strip_prefix("title")?)
    };
    if digits.len() > 8 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((digits.parse().ok()?, file, value.trim()))
}

fn parse_pls(lines: &[&str]) -> Playlist {
    let mut entries: BTreeMap<u32, Station> = BTreeMap::new();
    for (index, file, value) in lines.iter().filter_map(|line| pls_field(line)) {
        let item = entries.entry(index).or_default();
        if file {
            item.url = value.into();
        } else {
            item.name = value.into();
        }
    }
    Playlist {
        favorites: entries.into_values().collect(),
        folders: Vec::new(),
    }
}

#[derive(Default)]
struct Info {
    name: String,
    logo: String,
    group: String,
}

fn extinf(line: &str) -> Info {
    let mut quoted = false;
    let comma = line.find(|c| {
        if c == '"' {
            quoted = !quoted;
        }
        c == ',' && !quoted
    });
    let (mut fields, name) = comma.map_or((line, ""), |i| (&line[..i], &line[i + 1..]));
    let mut info = Info {
        name: name.trim().into(),
        ..Info::default()
    };
    while let Some((head, tail)) = fields.split_once('=') {
        let key = head.split_whitespace().next_back().unwrap_or_default();
        let tail = tail.trim_start();
        let value;
        if let Some(rest) = tail.strip_prefix('"') {
            let Some((s, more)) = rest.split_once('"') else {
                break;
            };
            (value, fields) = (s, more);
        } else {
            (value, fields) = tail.split_once(char::is_whitespace).unwrap_or((tail, ""));
        }
        let value = value.replace("&quot;", "\"").replace("&amp;", "&");
        match key.to_ascii_lowercase().as_str() {
            "group-title" => info.group = value,
            "tvg-logo" => info.logo = value,
            "tvg-name" if info.name.is_empty() => info.name = value,
            _ => {}
        }
    }
    info
}

fn parse_m3u(lines: &[&str]) -> Result<Playlist, String> {
    let mut list = Playlist::default();
    let mut groups = HashMap::new();
    let mut info = Info::default();
    for &line in lines {
        if line.starts_with('#') {
            let (key, value) = line.split_once(':').unwrap_or((line, ""));
            match key.to_ascii_uppercase().as_str() {
                "#EXTINF" => info = extinf(value),
                "#EXTGRP" => info.group = value.trim().into(),
                key if key.starts_with("#EXT-X-") => {
                    return Err(tr("Для HLS добавьте адрес самого потока по ссылке.").into())
                }
                _ => {}
            }
        } else if !line.starts_with(';') {
            let Info { name, logo, group } = std::mem::take(&mut info);
            // The '@' prefix ensures this reference becomes a stable URL hash in normalize.
            let id = format!("@{}", list.favorites.len());
            // M3U groups exist only through their tracks. Ignore a group's invalid
            // links here so they cannot create empty folders or consume the limit.
            if !group.is_empty() && web_url(line).is_some() {
                let index = *groups.entry(group.clone()).or_insert_with(|| {
                    list.folders.push(Folder {
                        name: group,
                        ..Folder::default()
                    });
                    list.folders.len() - 1
                });
                list.folders[index].ids.push(id.clone());
            }
            list.favorites.push(Station {
                id,
                name,
                url: line.into(),
                logo,
                ..Station::default()
            });
        }
    }
    Ok(list)
}

fn parse(text: &str) -> Result<Playlist, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let pls_header = text
        .get(.."[playlist]".len())
        .is_some_and(|s| s.eq_ignore_ascii_case("[playlist]"));
    if text.starts_with('{') || (text.starts_with('[') && !pls_header) {
        return normalize(parse_json(text)?);
    }
    let lines: Vec<_> = text
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(MAX_LINES + 1)
        .collect();
    if lines.len() > MAX_LINES {
        return Err(tr("Слишком много строк в плейлисте.").into());
    }
    let is_pls = lines.iter().any(|s| {
        s.eq_ignore_ascii_case("[playlist]") || matches!(pls_field(s), Some((_, true, _)))
    });
    let list = if is_pls {
        parse_pls(&lines)
    } else {
        parse_m3u(&lines)?
    };
    if list.favorites.is_empty() {
        return Err(tr("В плейлисте нет станций.").into());
    }
    normalize(list)
}

fn quote(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;")
}

fn to_m3u(list: &Playlist) -> Result<String, String> {
    let mut groups = HashMap::<&str, Vec<&str>>::new();
    for folder in &list.folders {
        for id in &folder.ids {
            groups.entry(id).or_default().push(&folder.name);
        }
    }
    let mut output = String::from("#EXTM3U\r\n");
    for station in &list.favorites {
        let names = groups
            .get(station.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[""]);
        for group in names {
            output.push_str("#EXTINF:-1");
            if !group.is_empty() {
                write!(&mut output, " group-title=\"{}\"", quote(group)).unwrap();
            }
            if !station.logo.is_empty() {
                write!(&mut output, " tvg-logo=\"{}\"", quote(&station.logo)).unwrap();
            }
            write!(&mut output, ",{}\r\n{}\r\n", station.name, station.url).unwrap();
            if output.len() > MAX_BYTES {
                return Err(tr("Размер M3U превышает 5 МБ. Попробуйте JSON.").into());
            }
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn playlists_round_trip_preserves_multiple_memberships() {
        let data = parse(concat!(
            "\u{FEFF}#EXTM3U\r\n",
            "#EXTINF:-1 tvg-logo=\"https://radio.example/logo.png?x=3&y=4\" group-title=\"Road, trip\",Wave, FM\r\n",
            "https://radio.example/live\r\n",
            "#EXTINF:0,Вести\n#EXTGRP:Jazz & \"Blues\"\nhttps://example.test/stream.M3U8?b=1\n",
            "#EXTINF:0 group-title=\"Jazz & &quot;Blues&quot;\",Duplicate\nhttps://RADIO.example/live\n",
        )).unwrap();
        assert_eq!(data.favorites.len(), 2);
        assert!(data.favorites[0].id.starts_with("custom-"));
        assert_eq!(data.favorites[0].name, "Wave, FM");
        assert!(data.favorites[1].hls);
        assert_eq!(data.folders[0].name, "Road, trip");
        assert_eq!(data.folders[1].ids.len(), 2);
        let again = parse(&to_m3u(&data).unwrap()).unwrap();
        assert_eq!(again.favorites, data.favorites);
        assert_eq!(again.folders[1].name, data.folders[1].name);
        assert_eq!(again.folders[1].ids.len(), 2);
    }

    #[test]
    fn m3u_merge_matches_folder_names_like_the_ui_and_skips_invalid_groups() {
        let data = parse(concat!(
            "#EXTM3U\n#EXTINF:-1 group-title=\"Локальные\",Bad\nfile:///song.wav\n",
            "#EXTINF:-1 group-title=\"джаз\",One\nhttps://radio.example/one\n",
            "#EXTINF:-1 group-title=\"ДЖАЗ\",Two\nhttps://radio.example/two\n",
        ))
        .unwrap();
        let imported = Library {
            favorites: data.favorites,
            folders: data.folders,
            ..Default::default()
        };
        let mut lib = Library {
            folders: vec![Folder {
                id: "original".into(),
                name: "Джаз".into(),
                ids: vec![],
                cover: Default::default(),
            }],
            ..Default::default()
        };
        assert_eq!(lib.merge(imported.clone()), 2);
        assert_eq!(lib.merge(imported), 0);
        assert_eq!(lib.folders.len(), 1);
        assert_eq!(lib.folders[0].id, "original");
        assert_eq!(lib.folders[0].name, "Джаз");
        let ids: Vec<_> = lib.favorites.iter().map(|s| s.id.clone()).collect();
        assert_eq!(lib.folders[0].ids, ids);
    }

    #[test]
    fn json_array_skips_invalid_first_record_without_losing_valid_stations() {
        let list = parse(r#"[null, {"url":"https://radio.example/live","name":"Радио"}]"#).unwrap();
        assert_eq!(list.favorites.len(), 1);
        assert_eq!(list.favorites[0].name, "Радио");
        let pls = parse("[PlayList]\nFile1=https://radio.example/live\n").unwrap();
        assert_eq!(pls.favorites[0].url, list.favorites[0].url);
    }

    #[test]
    fn pls_order_and_legacy_cyrillic_encoding() {
        let path = std::env::temp_dir().join(format!("{}.pls", Uuid::new_v4()));
        let text = "[playlist]\nFile10=http://example.org/live?x=y\nTITLE2=Джаз = FM\nFile2=https://test.example/r\nLength2=-1\n";
        let bytes = WINDOWS_1251.encode(text).0;
        fs::write(&path, bytes.as_ref()).unwrap();
        let data = import(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(data.favorites[0].name, "Джаз = FM");
        assert_eq!(data.favorites[1].name, "example.org");
        assert_eq!(data.favorites[1].url, "http://example.org/live?x=y");
    }

    #[test]
    fn json_preserves_metadata_but_no_settings_or_local_paths() {
        let data = parse(r#"{
            "favorites":[
                {"id":"a","url":"https://radio.example/live","code":"ru","tags":["jazz"],"localLogo":"assets/logos/a.png","logo":"file:///x.png","votes":6},
                {"id":"b","url":"https://radio.example/live"},
                {"id":"x","url":"file:///local.wav"}
            ],
            "folders":[{"id":"f","name":"Jazz","ids":["x","b","a"]},{"id":"empty","name":"Empty","ids":[]}],
            "settings":{"volume":1}
        }"#).unwrap();
        assert_eq!(data.favorites.len(), 1);
        assert_eq!(data.favorites[0].code, "RU");
        assert_eq!(data.favorites[0].votes, 6);
        assert!(data.favorites[0].logo.is_empty() && data.favorites[0].local_logo.is_empty());
        assert_eq!(data.folders[0].ids, ["a"]);
        let lib = Library {
            favorites: data.favorites,
            folders: data.folders,
            ..Library::default()
        };
        let path = std::env::temp_dir().join(format!("{}.json", Uuid::new_v4()));
        export(&path, &lib, true).unwrap();
        let file = fs::read_to_string(&path).unwrap();
        assert!(
            !file.contains("settings") && !file.contains("history") && !file.contains("localLogo")
        );
        assert_eq!(import(&path).unwrap(), lib);
        export(&path, &lib, false).unwrap();
        assert_eq!(import(&path).unwrap().favorites.len(), 1);
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn merging_preserves_existing_ids_and_resolves_collisions() {
        let old = Station {
            id: "original".into(),
            url: "https://example.org/1".into(),
            ..Station::default()
        };
        let mut lib = Library {
            favorites: vec![old],
            ..Library::default()
        };
        let import = Library {
            favorites: vec![
                Station {
                    id: "alias".into(),
                    url: "https://example.org/1".into(),
                    ..Station::default()
                },
                Station {
                    id: "original".into(),
                    url: "https://example.org/2".into(),
                    ..Station::default()
                },
            ],
            folders: vec![Folder {
                id: "f".into(),
                name: "F".into(),
                ids: vec!["alias".into(), "original".into()],
                cover: Default::default(),
            }],
            ..Library::default()
        };
        assert_eq!(lib.merge(import.clone()), 1);
        assert_eq!(lib.merge(import), 0);
        assert_eq!(lib.folders.len(), 1);
        assert_eq!(lib.folders[0].ids, ["original", &lib.favorites[1].id]);
        assert_ne!(lib.favorites[1].id, "original");
    }

    #[test]
    fn malformed_input_and_station_limits() {
        for bad in [
            "",
            "broken",
            "{}",
            "{",
            "file:///x",
            "https://u:p@radio.example/",
            "#EXTM3U\n#EXT-X-TARGETDURATION:5\nhttps://example.org/part1.ts",
        ] {
            assert!(parse(bad).is_err());
        }
        let raw: String = (0..=MAX_STATIONS)
            .map(|i| format!("https://example.org/{i}\n"))
            .collect();
        assert!(parse(&raw).is_err());
        let safe =
            parse("https://example.org/live\nhttps://EXAMPLE.org/live\nftp://bad.example").unwrap();
        assert_eq!(safe.favorites.len(), 1);
    }
}
