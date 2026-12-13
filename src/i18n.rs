//! Offline interface translations. Station metadata, search terms and user
//! folders are data, never translation keys. Native Win32 menus use logical text.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::CString,
    fmt::{Display, Write},
    sync::{LazyLock, OnceLock},
};
use windows_sys::Win32::Globalization::{
    u_shapeArabic, ubidi_close, ubidi_open, ubidi_setPara, ubidi_writeReordered,
    uloc_getDisplayCountry, UBIDI_DO_MIRRORING, UBIDI_REMOVE_BIDI_CONTROLS, U_SHAPE_LETTERS_SHAPE,
};

type Messages = HashMap<String, String>;

pub struct Language {
    pub code: &'static str,
    pub native: &'static str,
    pub english: &'static str,
    json: &'static str,
    messages: OnceLock<Messages>,
}
impl Language {
    const fn new(
        code: &'static str,
        native: &'static str,
        english: &'static str,
        json: &'static str,
    ) -> Self {
        Self {
            code,
            native,
            english,
            json,
            messages: OnceLock::new(),
        }
    }

    fn translations(&self) -> &Messages {
        self.messages.get_or_init(|| {
            serde_json::from_str(self.json).expect("bundled interface translations")
        })
    }
}

pub static LANGUAGES: [Language; 18] = [
    Language::new("ru", "Русский", "Russian", "{}"),
    Language::new("en", "English", "English", include_str!("locales/en.json")),
    Language::new("de", "Deutsch", "German", include_str!("locales/de.json")),
    Language::new("fr", "Français", "French", include_str!("locales/fr.json")),
    Language::new("es", "Español", "Spanish", include_str!("locales/es.json")),
    Language::new("it", "Italiano", "Italian", include_str!("locales/it.json")),
    Language::new(
        "pt-BR",
        "Português (Brasil)",
        "Portuguese (Brazil)",
        include_str!("locales/pt-BR.json"),
    ),
    Language::new("pl", "Polski", "Polish", include_str!("locales/pl.json")),
    Language::new(
        "uk",
        "Українська",
        "Ukrainian",
        include_str!("locales/uk.json"),
    ),
    Language::new("tr", "Türkçe", "Turkish", include_str!("locales/tr.json")),
    Language::new("nl", "Nederlands", "Dutch", include_str!("locales/nl.json")),
    Language::new(
        "id",
        "Bahasa Indonesia",
        "Indonesian",
        include_str!("locales/id.json"),
    ),
    Language::new(
        "vi",
        "Tiếng Việt",
        "Vietnamese",
        include_str!("locales/vi.json"),
    ),
    Language::new(
        "zh-Hans",
        "简体中文",
        "Chinese (Simplified)",
        include_str!("locales/zh-Hans.json"),
    ),
    Language::new(
        "zh-Hant",
        "繁體中文",
        "Chinese (Traditional)",
        include_str!("locales/zh-Hant.json"),
    ),
    Language::new("ja", "日本語", "Japanese", include_str!("locales/ja.json")),
    Language::new("ko", "한국어", "Korean", include_str!("locales/ko.json")),
    Language::new("ar", "العربية", "Arabic", include_str!("locales/ar.json")),
];

pub fn language(code: &str) -> &'static Language {
    LANGUAGES
        .iter()
        .find(|l| l.code == code)
        .unwrap_or(&LANGUAGES[0])
}

thread_local! {
    static CURRENT: Cell<&'static Language> = const { Cell::new(&LANGUAGES[0]) };
    static REGIONS: RefCell<HashMap<String, String>> = RefCell::default();
    static ARABIC_REGIONS: RefCell<HashMap<String, String>> = RefCell::default();
}

pub fn current() -> &'static Language {
    CURRENT.get()
}

pub fn select(code: &str) {
    if current().code != code {
        CURRENT.set(language(code));
        REGIONS.with_borrow_mut(HashMap::clear);
        ARABIC_REGIONS.with_borrow_mut(HashMap::clear);
    }
}

pub fn native(key: &str) -> &str {
    current()
        .translations()
        .get(key)
        .map_or(key, String::as_str)
}

// egui 0.31 lays out glyphs from left to right. Windows menus and file
// dialogs, on the other hand, perform their own bidi shaping.
static ARABIC: LazyLock<Messages> = LazyLock::new(|| {
    language("ar")
        .translations()
        .iter()
        .map(|(key, value)| (key.clone(), arabic(value)))
        .collect()
});

pub fn tr(key: &str) -> &str {
    if current().code == "ar" {
        ARABIC.get(key).map_or(key, String::as_str)
    } else {
        native(key)
    }
}

/// Substitute the template in one pass so braces in titles and paths remain literal.
/// Callers format numerical values before substitution (e.g. zero-padded seconds).
pub fn msg(key: &str, values: &[&dyn Display]) -> String {
    let mut rest = native(key);
    let mut text = String::new();
    for value in values {
        let Some((head, tail)) = rest.split_once('{') else {
            break;
        };
        let Some((_, tail)) = tail.split_once('}') else {
            break;
        };
        text.push_str(head);
        let _ = write!(text, "{value}");
        rest = tail;
    }
    text.push_str(rest);
    if current().code == "ar" {
        arabic(&text)
    } else {
        text
    }
}

/// The Windows ICU database includes region names for the active interface
/// language. Keep the existing short Russian names in the bundled directory.
pub fn region(code: &str) -> String {
    REGIONS.with_borrow_mut(|names| {
        if let Some(name) = names.get(code) {
            return name.clone();
        }
        let Ok(locale) = CString::new(format!("und_{code}")) else {
            return code.to_owned();
        };
        let language = CString::new(current().code.replace('-', "_")).unwrap();
        let mut buf = [0u16; 160];
        let mut err = 0;
        // SAFETY: both locale IDs are NUL-terminated. The writable buffer's
        // capacity is measured in UTF-16 code units, as required by ICU.
        let len = unsafe {
            uloc_getDisplayCountry(
                locale.as_ptr().cast(),
                language.as_ptr().cast(),
                buf.as_mut_ptr(),
                buf.len() as i32,
                &mut err,
            )
        };
        let mut name = if err <= 0 && len > 0 && len as usize <= buf.len() {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            code.to_owned()
        };
        if current().code == "ar" {
            ARABIC_REGIONS.with_borrow_mut(|raw| raw.insert(code.to_owned(), name.clone()));
            name = arabic(&name);
        }
        names.insert(code.to_owned(), name.clone());
        name
    })
}

/// Search terms use logical Unicode order, unlike the shaped label that egui displays.
pub fn matches_arabic_region(code: &str, query: &str) -> bool {
    if current().code != "ar" || code.is_empty() {
        return false;
    }
    let code = code.to_ascii_uppercase();
    region(&code);
    ARABIC_REGIONS.with_borrow(|names| names.get(&code).is_some_and(|value| value.contains(query)))
}

pub fn arabic(value: &str) -> String {
    let input: Vec<u16> = value.encode_utf16().collect();
    if input.is_empty() || input.len() > (i32::MAX as usize - 16) / 2 {
        return value.to_owned();
    }
    let mut shaped = vec![0u16; input.len() * 2 + 16];
    let mut output = vec![0u16; shaped.len()];
    let mut err = 0;
    // SAFETY: all buffers live until ubidi_close, their lengths fit i32,
    // the paragraph borrows only the shaped text and is released on every path.
    let len = unsafe {
        let size = u_shapeArabic(
            input.as_ptr(),
            input.len() as i32,
            shaped.as_mut_ptr(),
            shaped.len() as i32,
            U_SHAPE_LETTERS_SHAPE,
            &mut err,
        );
        if err > 0 || size <= 0 || size as usize > shaped.len() {
            return value.to_owned();
        }
        let bidi = ubidi_open();
        if bidi.is_null() {
            return value.to_owned();
        }
        ubidi_setPara(
            bidi,
            shaped.as_ptr(),
            size,
            1,
            std::ptr::null_mut(),
            &mut err,
        );
        let len = if err <= 0 {
            ubidi_writeReordered(
                bidi,
                output.as_mut_ptr(),
                output.len() as i32,
                (UBIDI_DO_MIRRORING | UBIDI_REMOVE_BIDI_CONTROLS) as u16,
                &mut err,
            )
        } else {
            0
        };
        ubidi_close(bidi);
        len
    };
    if err > 0 || len <= 0 || len as usize > output.len() {
        return value.to_owned();
    }
    String::from_utf16_lossy(&output[..len as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_cover_every_key_and_preserve_arguments() {
        let baseline = language("en").translations();
        assert!(baseline.len() >= 360);
        let mut codes = std::collections::HashSet::new();
        for l in &LANGUAGES {
            assert!(codes.insert(l.code));
            if l.code == "ru" {
                continue;
            }
            let actual = l.translations();
            assert_eq!(baseline.len(), actual.len(), "{}", l.code);
            for key in baseline.keys() {
                let value = actual
                    .get(key)
                    .unwrap_or_else(|| panic!("{} missing {key}", l.code));
                assert!(!value.trim().is_empty(), "{} {key}", l.code);
                assert_eq!(
                    key.matches("{}").count(),
                    value.matches("{}").count(),
                    "{} {key}",
                    l.code
                );
            }
        }
    }

    #[test]
    fn regions_change_with_the_language_and_values_are_literal() {
        select("en");
        assert_eq!(crate::catalog::country("de"), "Germany");
        let value = "Radio {} {name} | 100%";
        assert!(msg("Сейчас играет  ·  {}", &[&value]).ends_with(value));
        select("de");
        assert_eq!(crate::catalog::country("de"), "Deutschland");
        select("ar");
        assert_ne!(tr("Настройки"), native("Настройки"));
        assert!(matches_arabic_region("eg", "مصر"));
        assert!(msg("{} кбит/с", &[&128]).contains("128"));
        select("unknown");
        assert_eq!(current().code, "ru");
        assert_eq!(crate::catalog::country("de"), "Германия");
    }
}
