//! Public listener counters. Only explicit per-stream or per-channel counts
//! are useful here. A missing count is different from a live count of zero.
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

fn listeners(value: &Value) -> Option<u32> {
    if let Some(n) = value.as_u64() {
        return u32::try_from(n).ok();
    }
    let digits = value.as_str()?.trim();
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn path(value: &Value) -> Option<String> {
    let raw = value.as_str()?.trim();
    if raw.starts_with('/') {
        return Some(raw.split(['?', '#']).next()?.to_owned());
    }
    let url = Url::parse(raw).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.path().to_owned())
}

fn counters(
    entries: &Value,
    field: &str,
    key: impl Fn(&Value) -> Option<String>,
) -> HashMap<String, u32> {
    // Icecast uses an object for one source and an array for several.
    let rows = match entries {
        Value::Array(rows) => rows.as_slice(),
        Value::Object(_) => std::slice::from_ref(entries),
        _ => return HashMap::new(),
    };
    let mut counts = HashMap::new();
    for row in rows {
        let Some(key) = key(row) else { continue };
        let current = listeners(&row[field]);
        // Different streams can share a path and differ only by a query
        // parameter. Conflicting counters cannot be assigned by path alone.
        counts
            .entry(key)
            .and_modify(|old| {
                if *old != current {
                    *old = None;
                }
            })
            .or_insert(current);
    }
    counts
        .into_iter()
        .filter_map(|(key, n)| Some((key, n?)))
        .collect()
}

pub(super) fn icecast(json: &Value) -> HashMap<String, u32> {
    counters(&json["icestats"]["source"], "listeners", |source| {
        path(&source["listenurl"]).or_else(|| path(&source["mount"]))
    })
}

pub(super) fn shoutcast(json: &Value) -> HashMap<String, u32> {
    counters(&json["streams"], "currentlisteners", |stream| {
        path(&stream["streampath"])
    })
}

fn channel_id(id: &str) -> Option<String> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return None;
    }
    Some(id.to_owned())
}

pub(super) fn soma(json: &Value) -> HashMap<String, u32> {
    counters(&json["channels"], "listeners", |channel| {
        channel_id(channel["id"].as_str()?)
    })
}

// SomaFM publishes totals by channel, shared by its bitrate/codec variants.
pub(super) fn soma_channel(path: &str) -> Option<String> {
    let mount = path.split(['?', '#']).next()?.strip_prefix('/')?;
    let (prefix, codec) = mount.rsplit_once('-')?;
    let (id, bitrate) = prefix.rsplit_once('-')?;
    if !matches!(codec, "mp3" | "aac" | "aacp" | "ogg" | "flac")
        || !bitrate.bytes().all(|b| b.is_ascii_digit())
        || bitrate.parse::<u32>().ok()? == 0
    {
        return None;
    }
    channel_id(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn icecast_single_mount_keeps_zero() {
        let data = json!({"icestats": {
            "listeners": 120,
            "source": {"mount": "/silent", "listeners": "0", "listener_peak": 82}
        }});
        assert_eq!(icecast(&data), HashMap::from([("/silent".to_owned(), 0)]));
    }

    #[test]
    fn icecast_preserves_distinct_paths_and_ignores_missing_data() {
        let data = json!({"icestats": {"source": [
            {"listenurl":"http://radio.example/Live?token=x#part", "listeners": 19},
            {"listenurl":"https://radio.example/live/", "listeners": "15"},
            {"mount":"/live?param=1", "listeners": 6},
            {"mount":"/peak", "listener_peak": 99},
            {"listenurl":"invalid", "listeners": 101},
            {"listeners": 202}
        ]}});
        let counts = icecast(&data);
        assert_eq!(counts.len(), 3);
        assert_eq!(counts["/Live"], 19);
        assert_eq!(counts["/live/"], 15);
        assert_eq!(counts["/live"], 6);
        assert!(!counts.contains_key("/unknown"));
    }

    #[test]
    fn shoutcast_uses_only_current_stream_counts() {
        let data = json!({"currentlisteners": 205, "streams": [
            {"streampath":"/stream/1/#now", "currentlisteners": "13"},
            {"streampath":"/stream/2/", "currentlisteners": 0, "peaklisteners": 77},
            {"streampath":"/other", "peaklisteners": 12},
            {"id": 3, "currentlisteners": 192}
        ]});
        let counts = shoutcast(&data);
        assert_eq!(counts.len(), 2);
        assert_eq!(counts["/stream/1/"], 13);
        assert_eq!(counts["/stream/2/"], 0);
        assert!(shoutcast(&json!({"currentlisteners": 11})).is_empty());
    }

    #[test]
    fn conflicting_counts_for_one_path_are_not_guessed() {
        let data = json!({"streams": [
            {"streampath":"/?sid=1", "currentlisteners": 6},
            {"streampath":"/?sid=2", "currentlisteners": 7},
            {"streampath":"/?sid=3", "currentlisteners": 6}
        ]});
        assert!(shoutcast(&data).is_empty());
    }

    #[test]
    fn soma_matches_only_the_channel_in_a_stream_mount() {
        let data = json!({"channels": [
            {"id":"secretagent", "listeners":"7"},
            {"id":"groovesalad", "listeners":123},
            {"id":"reggae", "listeners":"0"},
            {"id":"silent", "peaklisteners":88}
        ]});
        let counts = soma(&data);
        assert_eq!(counts.len(), 3);
        assert_eq!(counts[&soma_channel("/groovesalad-128-mp3").unwrap()], 123);
        assert_eq!(counts[&soma_channel("/secretagent-64-aac?x=1").unwrap()], 7);
        assert_eq!(counts[&soma_channel("/reggae-256-mp3#live").unwrap()], 0);
        for bad in [
            "/",
            "/groovesalad",
            "/dir/reggae-128-mp3",
            "/reggae-0-mp3",
            "/reggae-128-mp3.pls",
        ] {
            assert!(soma_channel(bad).is_none());
        }
    }

    #[test]
    fn invalid_numbers_are_unknown_not_zero() {
        let data = json!([
            null,
            false,
            -1,
            3.5,
            4294967296_u64,
            "",
            "-1",
            "42 people",
            "4294967296"
        ]);
        for v in data.as_array().unwrap() {
            assert_eq!(listeners(v), None);
        }
        assert_eq!(listeners(&json!("4294967295")), Some(u32::MAX));
        assert!(icecast(&Value::Null).is_empty());
        assert!(soma(&json!({"listeners": 5})).is_empty());
    }
}
