//! Public Radio Browser client. Call the blocking APIs from a worker thread.
use crate::model::{self, Station};
use reqwest::blocking::Client;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    LazyLock,
};
use std::time::Duration;
use url::Url;

const MIRRORS: [&str; 2] = [
    "https://de1.api.radio-browser.info/json/",
    "https://de2.api.radio-browser.info/json/",
];
pub const PAGE_SIZE: usize = 60;
const UNAVAILABLE: &str =
    "Каталог Radio Browser сейчас недоступен. Проверьте подключение к интернету.";

static PREFERRED: LazyLock<AtomicUsize> =
    LazyLock::new(|| AtomicUsize::new(rand::random::<usize>() % MIRRORS.len()));
static CLIENT: LazyLock<Result<Client, reqwest::Error>> = LazyLock::new(|| {
    Client::builder()
        .user_agent(concat!("InternetRadioDesktop/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_millis(5500))
        .redirect(reqwest::redirect::Policy::none())
        .build()
});

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Filters {
    pub name: String,
    pub tag: String,
    pub countrycode: String,
    pub codec: String,
    pub order: String,
    pub language: String,
    pub bitrate_min: u32,
    pub bitrate_max: u32,
    pub known_listeners: bool,
    pub listeners_min: u32,
    pub listeners_max: u32,
}

fn request_with(
    first: usize,
    mut fetch: impl FnMut(&str) -> Option<Vec<Value>>,
) -> Result<(usize, Vec<Value>), String> {
    for step in 0..MIRRORS.len() {
        let index = (first + step) % MIRRORS.len();
        if let Some(rows) = fetch(MIRRORS[index]) {
            return Ok((index, rows));
        }
    }
    Err(crate::i18n::tr(UNAVAILABLE).to_owned())
}

fn request(endpoint: &str, query: &str) -> Result<Vec<Value>, String> {
    let client = CLIENT
        .as_ref()
        .map_err(|_| crate::i18n::tr(UNAVAILABLE).to_owned())?;
    let (index, rows) = request_with(PREFERRED.load(Ordering::Relaxed), |base| {
        let response = client
            .get(format!("{base}{endpoint}?{query}"))
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        // Unparseable JSON and non-array replies trigger the same mirror fallback.
        response.json::<Vec<Value>>().ok()
    })?;
    PREFERRED.store(index, Ordering::Relaxed);
    Ok(rows)
}

fn clean(text: &str, limit: usize) -> String {
    model::clean(text, limit)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn code(text: &str) -> String {
    let value = text.trim();
    if value.len() == 2 && value.bytes().all(|b| b.is_ascii_alphabetic()) {
        value.to_ascii_uppercase()
    } else {
        String::new()
    }
}

fn number(value: &Value) -> u32 {
    let n = value
        .as_f64()
        .or_else(|| value.as_str()?.parse::<f64>().ok())
        .unwrap_or_default();
    (n as u32).min(i32::MAX as u32)
}

fn technical_suffix(suffix: &str) -> bool {
    let lower = suffix.to_ascii_lowercase();
    let digits = lower.bytes().take_while(u8::is_ascii_digit).count();
    let mut rest = lower.as_str();
    if (2..=4).contains(&digits) {
        let Some(after_k) = rest[digits..].trim_start().strip_prefix('k') else {
            return false;
        };
        rest = after_k.strip_prefix("bps").unwrap_or(after_k).trim_start();
    }
    matches!(rest, "" | "mp3" | "aac" | "aac+" | "ogg" | "flac")
}

fn station_name(name: &str, url: &Url) -> String {
    let text = clean(name, 160);
    let trimmed = text.trim_start_matches(|c: char| "!*_.=#·~ -".contains(c));
    let mut display = text.as_str();
    if text[..text.len() - trimmed.len()].chars().count() >= 3 {
        display = trimmed;
    }
    if let Some((main, suffix)) = display.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) {
        if technical_suffix(suffix) {
            display = main.trim();
        }
    }
    if display.is_empty() {
        url.host_str().unwrap_or_default().to_owned()
    } else {
        display.to_owned()
    }
}

fn normalize(row: &Value) -> Option<Station> {
    if row["lastcheckok"].as_i64() == Some(0) {
        return None;
    }
    let text = |key: &str| row[key].as_str().unwrap_or_default();
    let id = clean(text("stationuuid"), 64);
    if id.len() != 36 || !id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') {
        return None;
    }
    let url = model::web_url(text("url_resolved")).or_else(|| model::web_url(text("url")))?;
    let address = Url::parse(&url).ok()?;
    let mut tags = Vec::new();
    for tag in clean(text("tags"), 1024).split(',').map(str::trim) {
        if matches!(
            tag.to_ascii_lowercase().as_str(),
            "" | "(null)" | "null" | "unknown" | "undefined"
        ) {
            continue;
        }
        if !tags.iter().any(|t: &String| t == tag) {
            tags.push(tag.to_owned());
        }
        if tags.len() == 20 {
            break;
        }
    }
    let bitrate = number(&row["bitrate"]);
    let mut codec = clean(text("codec"), 16).to_uppercase();
    if codec == "UNKNOWN" {
        codec.clear();
    }
    Some(Station {
        id,
        name: station_name(text("name"), &address),
        hls: number(&row["hls"]) != 0 || address.path().to_ascii_lowercase().ends_with(".m3u8"),
        url,
        logo: model::web_url(text("favicon")).unwrap_or_default(),
        country: clean(text("country"), 80),
        code: code(text("countrycode")),
        tags,
        codec,
        bitrate: if bitrate >= 10_000 {
            (bitrate + 500) / 1000
        } else {
            bitrate
        },
        homepage: model::web_url(text("homepage")).unwrap_or_default(),
        votes: number(&row["votes"]),
        clicks: number(&row["clickcount"]),
        ..Station::default()
    })
}

fn search_query(filters: &Filters, offset: usize) -> String {
    let order = match filters.order.as_str() {
        value @ ("clickcount" | "votes" | "name" | "bitrate" | "country" | "clicktrend"
        | "lastchangetime" | "random" | "language" | "codec") => value,
        _ => "clickcount",
    };
    let ascending = matches!(order, "name" | "country" | "language" | "codec");
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query
        .append_pair("hidebroken", "true")
        .append_pair("order", order)
        .append_pair("reverse", if ascending { "false" } else { "true" })
        .append_pair("limit", &PAGE_SIZE.to_string())
        .append_pair("offset", &offset.min(1_000_000).to_string());
    for (key, value) in [
        ("name", &filters.name),
        ("tag", &filters.tag),
        ("language", &filters.language),
        ("codec", &filters.codec),
    ] {
        let value = clean(value, 160);
        if !value.is_empty() {
            query.append_pair(key, &value);
        }
    }
    let country = code(&filters.countrycode);
    if !country.is_empty() {
        query.append_pair("countrycode", &country);
    }
    for (key, bitrate) in [
        ("bitrateMin", filters.bitrate_min),
        ("bitrateMax", filters.bitrate_max),
    ] {
        if bitrate > 0 {
            query.append_pair(key, &bitrate.min(10000).to_string());
        }
    }
    query.finish()
}

fn parse_page(rows: &[Value], filters: &Filters) -> (Vec<Station>, bool) {
    // Count raw results, because duplicate stations must not hide the next page.
    let more = rows.len() == PAGE_SIZE;
    let mut ids = HashSet::new();
    let mut urls = HashSet::new();
    let mut stations = Vec::new();
    for station in rows.iter().filter_map(normalize) {
        // Some catalog entries report bits/s. Re-check after converting to kbit/s.
        if station.bitrate < filters.bitrate_min.min(10000)
            || (filters.bitrate_max > 0 && station.bitrate > filters.bitrate_max.min(10000))
            || ids.contains(&station.id)
            || urls.contains(&station.url)
        {
            continue;
        }
        ids.insert(station.id.clone());
        urls.insert(station.url.clone());
        stations.push(station);
    }
    (stations, more)
}

pub fn search(filters: &Filters, offset: usize) -> Result<(Vec<Station>, bool), String> {
    let rows = request("stations/search", &search_query(filters, offset))?;
    Ok(parse_page(&rows, filters))
}

fn parse_countries(rows: &[Value]) -> Vec<(String, u32)> {
    let mut seen = HashSet::new();
    let mut countries = Vec::new();
    for row in rows {
        let code = code(row["iso_3166_1"].as_str().unwrap_or_default());
        let count = number(&row["stationcount"]);
        if count > 0 && !code.is_empty() && seen.insert(code.clone()) {
            countries.push((code, count));
        }
    }
    countries
}

pub fn countries() -> Result<Vec<(String, u32)>, String> {
    let rows = request(
        "countries",
        "order=stationcount&reverse=true&hidebroken=true",
    )?;
    Ok(parse_countries(&rows))
}

// Russian region names from Intl.DisplayNames('ru'), also available offline.
pub fn country(iso_code: &str) -> String {
    let code = code(iso_code);
    if !code.is_empty() && crate::i18n::current().code != "ru" {
        return crate::i18n::region(&code);
    }
    match code.as_str() {
        "AC" => "о-в Вознесения",
        "AD" => "Андорра",
        "AE" => "ОАЭ",
        "AF" => "Афганистан",
        "AG" => "Антигуа и Барбуда",
        "AI" => "Ангилья",
        "AL" => "Албания",
        "AM" => "Армения",
        "AO" => "Ангола",
        "AQ" => "Антарктида",
        "AR" => "Аргентина",
        "AS" => "Американское Самоа",
        "AT" => "Австрия",
        "AU" => "Австралия",
        "AW" => "Аруба",
        "AX" => "Аландские о-ва",
        "AZ" => "Азербайджан",
        "BA" => "Босния и Герцеговина",
        "BB" => "Барбадос",
        "BD" => "Бангладеш",
        "BE" => "Бельгия",
        "BF" => "Буркина-Фасо",
        "BG" => "Болгария",
        "BH" => "Бахрейн",
        "BI" => "Бурунди",
        "BJ" => "Бенин",
        "BL" => "Сен-Бартелеми",
        "BM" => "Бермудские о-ва",
        "BN" => "Бруней",
        "BO" => "Боливия",
        "BQ" => "Бонэйр, Синт-Эстатиус и Саба",
        "BR" => "Бразилия",
        "BS" => "Багамы",
        "BT" => "Бутан",
        "BV" => "о-в Буве",
        "BW" => "Ботсвана",
        "BY" => "Беларусь",
        "BZ" => "Белиз",
        "CA" => "Канада",
        "CC" => "Кокосовые о-ва",
        "CD" => "Конго - Киншаса",
        "CF" => "Центрально-Африканская Республика",
        "CG" => "Конго - Браззавиль",
        "CH" => "Швейцария",
        "CI" => "Кот-д’Ивуар",
        "CK" => "о-ва Кука",
        "CL" => "Чили",
        "CM" => "Камерун",
        "CN" => "Китай",
        "CO" => "Колумбия",
        "CP" => "о-в Клиппертон",
        "CQ" => "Сарк",
        "CR" => "Коста-Рика",
        "CU" => "Куба",
        "CV" => "Кабо-Верде",
        "CW" => "Кюрасао",
        "CX" => "о-в Рождества",
        "CY" => "Кипр",
        "CZ" => "Чехия",
        "DE" => "Германия",
        "DG" => "Диего-Гарсия",
        "DJ" => "Джибути",
        "DK" => "Дания",
        "DM" => "Доминика",
        "DO" => "Доминиканская Республика",
        "DZ" => "Алжир",
        "EA" => "Сеута и Мелилья",
        "EC" => "Эквадор",
        "EE" => "Эстония",
        "EG" => "Египет",
        "EH" => "Западная Сахара",
        "ER" => "Эритрея",
        "ES" => "Испания",
        "ET" => "Эфиопия",
        "FI" => "Финляндия",
        "FJ" => "Фиджи",
        "FK" => "Фолклендские о-ва",
        "FM" => "Федеративные Штаты Микронезии",
        "FO" => "Фарерские о-ва",
        "FR" => "Франция",
        "GA" => "Габон",
        "GB" => "Великобритания",
        "GD" => "Гренада",
        "GE" => "Грузия",
        "GF" => "Французская Гвиана",
        "GG" => "Гернси",
        "GH" => "Гана",
        "GI" => "Гибралтар",
        "GL" => "Гренландия",
        "GM" => "Гамбия",
        "GN" => "Гвинея",
        "GP" => "Гваделупа",
        "GQ" => "Экваториальная Гвинея",
        "GR" => "Греция",
        "GS" => "Южная Георгия и Южные Сандвичевы о-ва",
        "GT" => "Гватемала",
        "GU" => "Гуам",
        "GW" => "Гвинея-Бисау",
        "GY" => "Гайана",
        "HK" => "Гонконг (САР)",
        "HM" => "о-ва Херд и Макдональд",
        "HN" => "Гондурас",
        "HR" => "Хорватия",
        "HT" => "Гаити",
        "HU" => "Венгрия",
        "IC" => "Канарские о-ва",
        "ID" => "Индонезия",
        "IE" => "Ирландия",
        "IL" => "Израиль",
        "IM" => "о-в Мэн",
        "IN" => "Индия",
        "IO" => "Британская территория в Индийском океане",
        "IQ" => "Ирак",
        "IR" => "Иран",
        "IS" => "Исландия",
        "IT" => "Италия",
        "JE" => "Джерси",
        "JM" => "Ямайка",
        "JO" => "Иордания",
        "JP" => "Япония",
        "KE" => "Кения",
        "KG" => "Киргизия",
        "KH" => "Камбоджа",
        "KI" => "Кирибати",
        "KM" => "Коморы",
        "KN" => "Сент-Китс и Невис",
        "KP" => "КНДР",
        "KR" => "Республика Корея",
        "KW" => "Кувейт",
        "KY" => "о-ва Кайман",
        "KZ" => "Казахстан",
        "LA" => "Лаос",
        "LB" => "Ливан",
        "LC" => "Сент-Люсия",
        "LI" => "Лихтенштейн",
        "LK" => "Шри-Ланка",
        "LR" => "Либерия",
        "LS" => "Лесото",
        "LT" => "Литва",
        "LU" => "Люксембург",
        "LV" => "Латвия",
        "LY" => "Ливия",
        "MA" => "Марокко",
        "MC" => "Монако",
        "MD" => "Молдова",
        "ME" => "Черногория",
        "MF" => "Сен-Мартен",
        "MG" => "Мадагаскар",
        "MH" => "Маршалловы о-ва",
        "MK" => "Северная Македония",
        "ML" => "Мали",
        "MM" => "Мьянма (Бирма)",
        "MN" => "Монголия",
        "MO" => "Макао (САР)",
        "MP" => "Северные Марианские о-ва",
        "MQ" => "Мартиника",
        "MR" => "Мавритания",
        "MS" => "Монтсеррат",
        "MT" => "Мальта",
        "MU" => "Маврикий",
        "MV" => "Мальдивы",
        "MW" => "Малави",
        "MX" => "Мексика",
        "MY" => "Малайзия",
        "MZ" => "Мозамбик",
        "NA" => "Намибия",
        "NC" => "Новая Каледония",
        "NE" => "Нигер",
        "NF" => "о-в Норфолк",
        "NG" => "Нигерия",
        "NI" => "Никарагуа",
        "NL" => "Нидерланды",
        "NO" => "Норвегия",
        "NP" => "Непал",
        "NR" => "Науру",
        "NU" => "Ниуэ",
        "NZ" => "Новая Зеландия",
        "OM" => "Оман",
        "PA" => "Панама",
        "PE" => "Перу",
        "PF" => "Французская Полинезия",
        "PG" => "Папуа — Новая Гвинея",
        "PH" => "Филиппины",
        "PK" => "Пакистан",
        "PL" => "Польша",
        "PM" => "Сен-Пьер и Микелон",
        "PN" => "о-ва Питкэрн",
        "PR" => "Пуэрто-Рико",
        "PS" => "Палестинские территории",
        "PT" => "Португалия",
        "PW" => "Палау",
        "PY" => "Парагвай",
        "QA" => "Катар",
        "RE" => "Реюньон",
        "RO" => "Румыния",
        "RS" => "Сербия",
        "RU" => "Россия",
        "RW" => "Руанда",
        "SA" => "Саудовская Аравия",
        "SB" => "Соломоновы о-ва",
        "SC" => "Сейшельские о-ва",
        "SD" => "Судан",
        "SE" => "Швеция",
        "SG" => "Сингапур",
        "SH" => "о-в Св. Елены",
        "SI" => "Словения",
        "SJ" => "Шпицберген и Ян-Майен",
        "SK" => "Словакия",
        "SL" => "Сьерра-Леоне",
        "SM" => "Сан-Марино",
        "SN" => "Сенегал",
        "SO" => "Сомали",
        "SR" => "Суринам",
        "SS" => "Южный Судан",
        "ST" => "Сан-Томе и Принсипи",
        "SV" => "Сальвадор",
        "SX" => "Синт-Мартен",
        "SY" => "Сирия",
        "SZ" => "Эсватини",
        "TA" => "Тристан-да-Кунья",
        "TC" => "Тёркс и Кайкос",
        "TD" => "Чад",
        "TF" => "Французские Южные территории",
        "TG" => "Того",
        "TH" => "Таиланд",
        "TJ" => "Таджикистан",
        "TK" => "Токелау",
        "TL" => "Восточный Тимор",
        "TM" => "Туркменистан",
        "TN" => "Тунис",
        "TO" => "Тонга",
        "TR" => "Турция",
        "TT" => "Тринидад и Тобаго",
        "TV" => "Тувалу",
        "TW" => "Тайвань",
        "TZ" => "Танзания",
        "UA" => "Украина",
        "UG" => "Уганда",
        "UK" => "Великобритания",
        "UM" => "Внешние малые о-ва (США)",
        "US" => "США",
        "UY" => "Уругвай",
        "UZ" => "Узбекистан",
        "VA" => "Ватикан",
        "VC" => "Сент-Винсент и Гренадины",
        "VE" => "Венесуэла",
        "VG" => "Виргинские о-ва (Великобритания)",
        "VI" => "Виргинские о-ва (США)",
        "VN" => "Вьетнам",
        "VU" => "Вануату",
        "WF" => "Уоллис и Футуна",
        "WS" => "Самоа",
        "XK" => "Косово",
        "YE" => "Йемен",
        "YT" => "Майотта",
        "ZA" => "Южно-Африканская Республика",
        "ZM" => "Замбия",
        "ZW" => "Зимбабве",
        _ => code.as_str(),
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    fn sample() -> Value {
        json!({
            "stationuuid": "768e271d-9f48-434d-ae79-c58dca29fd68",
            "name": "\t  *** Rock  FM (128k MP3) ",
            "countrycode": "ru",
            "url_resolved": "https://radio.example.com/live",
            "url": "http://radio.example.com/",
            "favicon": "file:///local.png",
            "tags": "rock, music,, rock, (null)",
            "bitrate": 128000, "codec": "mp3", "hls": 0, "clickcount": 37
        })
    }

    #[test]
    fn search_encodes_filters_and_bounds_pagination() {
        let filters = Filters {
            name: "Эфир & Jazz".into(),
            tag: "alt-pop".into(),
            countrycode: "ru".into(),
            language: "russian".into(),
            order: "name".into(),
            codec: "AAC+".into(),
            bitrate_min: 96,
            bitrate_max: 256,
            ..Default::default()
        };
        let query = search_query(&filters, usize::MAX);
        let params: HashMap<_, _> = url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect();
        for (k, v) in [
            ("name", "Эфир & Jazz"),
            ("tag", "alt-pop"),
            ("codec", "AAC+"),
            ("countrycode", "RU"),
            ("language", "russian"),
            ("order", "name"),
            ("reverse", "false"),
            ("limit", "60"),
            ("offset", "1000000"),
            ("bitrateMin", "96"),
            ("bitrateMax", "256"),
            ("hidebroken", "true"),
        ] {
            assert_eq!(params[k], v);
        }
        assert!(search_query(&Filters::default(), 0).contains("order=clickcount&reverse=true"));
    }

    #[test]
    fn live_listener_filters_are_local_and_do_not_change_pagination() {
        let local = Filters {
            order: "listeners".into(),
            known_listeners: true,
            listeners_min: 12,
            listeners_max: 345,
            ..Default::default()
        };
        assert_eq!(
            search_query(&local, PAGE_SIZE),
            search_query(&Filters::default(), PAGE_SIZE)
        );
        assert_eq!(parse_page(&[sample()], &local).0.len(), 1);
    }

    #[test]
    fn normalizes_station_names_links_and_formats() {
        let mut row = sample();
        let station = normalize(&row).unwrap();
        assert_eq!(station.name, "Rock FM");
        assert_eq!(station.url, "https://radio.example.com/live");
        assert_eq!(station.code, "RU");
        assert_eq!(station.tags, ["rock", "music"]);
        assert_eq!(station.codec, "MP3");
        assert_eq!(station.bitrate, 128);
        assert_eq!(station.clicks, 37);
        assert!(station.logo.is_empty());
        assert!(!station.hls);
        row["name"] = json!("Эфир (Москва)");
        row["url_resolved"] = json!("file:///local");
        row["url"] = json!("https://radio.example.org/live.m3u8?q=1");
        row["homepage"] = json!("javascript:alert(1)");
        let station = normalize(&row).unwrap();
        assert_eq!(station.name, "Эфир (Москва)");
        assert!(station.hls && station.homepage.is_empty());
        row["url"] = json!("https://user:pass@example.org/live");
        assert!(normalize(&row).is_none());
        row["url"] = json!("https://radio.example.org/live");
        row["lastcheckok"] = json!(0);
        assert!(normalize(&row).is_none());
    }

    #[test]
    fn pagination_counts_rows_before_filters_or_deduplication() {
        let mut rows = vec![sample(); PAGE_SIZE];
        rows[1]["stationuuid"] = json!("d6d9447d-1bda-4063-91d1-1b70169d4b8c");
        rows[2]["url_resolved"] = json!("https://radio.example.org/other");
        let (stations, more) = parse_page(&rows, &Filters::default());
        assert!(more);
        assert_eq!(stations.len(), 1);
        assert!(!parse_page(&rows[1..], &Filters::default()).1);
        let filters = Filters {
            bitrate_min: 192,
            ..Default::default()
        };
        assert!(parse_page(&rows, &filters).0.is_empty());
        let filters = Filters {
            bitrate_max: 96,
            ..Default::default()
        };
        assert!(parse_page(&rows, &filters).0.is_empty());
    }

    #[test]
    fn tries_each_mirror_and_distinguishes_empty_results_from_an_outage() {
        let mut tried = Vec::new();
        let (idx, rows) = request_with(1, |base| {
            tried.push(base.to_owned());
            (tried.len() == 2).then(Vec::new)
        })
        .unwrap();
        assert_eq!(tried, [MIRRORS[1], MIRRORS[0]]);
        assert_eq!(idx, 0);
        assert!(rows.is_empty());
        assert!(request_with(0, |_| None)
            .unwrap_err()
            .contains("Radio Browser"));
    }

    #[test]
    fn countries_keep_order_and_have_offline_russian_names() {
        let rows = [
            json!({"iso_3166_1":"us","stationcount":123}),
            json!({"iso_3166_1":"RU","stationcount":89}),
            json!({"iso_3166_1":"ru","stationcount":5}),
            json!({"iso_3166_1":"","stationcount":7}),
        ];
        assert_eq!(
            parse_countries(&rows),
            vec![("US".to_string(), 123), ("RU".to_string(), 89)]
        );
        assert_eq!(country("us"), "США");
        assert_eq!(country("ru"), "Россия");
        assert_eq!(country("GB"), "Великобритания");
        assert_eq!(country(""), "");
    }
}

#[test]
#[ignore = "requests the public Radio Browser catalog"]
fn live_catalog() {
    let (page, more) = search(
        &Filters {
            tag: "jazz".into(),
            ..Default::default()
        },
        0,
    )
    .unwrap();
    assert!(!page.is_empty());
    assert!(page.iter().all(|s| model::web_url(&s.url).is_some()));
    let regions = countries().unwrap();
    assert!(regions.iter().any(|e| e.0 == "RU"));
    eprintln!(
        "Radio Browser: {} jazz stations, more={more}, {} countries",
        page.len(),
        regions.len()
    );
}
