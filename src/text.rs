//! Встроенные тексты приложения из каталога локализации.

use std::sync::atomic::{AtomicU32, Ordering};

/// Язык одного из встроенных каталогов.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub(crate) enum Locale {
    /// Английский.
    En = 1,
    /// Русский.
    Ru = 2,
    /// Немецкий.
    De = 3,
    /// Испанский.
    Es = 4,
    /// Французский.
    Fr = 5,
    /// Японский.
    Ja = 6,
    /// Китайский с упрощённой письменностью.
    ZhCn = 7,
}

impl Locale {
    /// Поддерживаемые языки в порядке показа в настройках.
    #[cfg(windows)]
    pub(crate) const ALL: [Self; 7] = [
        Self::En,
        Self::Ru,
        Self::De,
        Self::Es,
        Self::Fr,
        Self::Ja,
        Self::ZhCn,
    ];

    /// Восстанавливает язык по сохранённому коду.
    pub(crate) const fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::En),
            2 => Some(Self::Ru),
            3 => Some(Self::De),
            4 => Some(Self::Es),
            5 => Some(Self::Fr),
            6 => Some(Self::Ja),
            7 => Some(Self::ZhCn),
            _ => None,
        }
    }

    /// Возвращает стабильный код языка для настроек.
    pub(crate) const fn code(self) -> u32 {
        self as u32
    }

    /// Имя языка, понятное его носителям.
    #[cfg(windows)]
    pub(crate) const fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ru => "Русский",
            Self::De => "Deutsch",
            Self::Es => "Español",
            Self::Fr => "Français",
            Self::Ja => "日本語",
            Self::ZhCn => "简体中文",
        }
    }

    /// Сопоставляет язык интерфейса Windows со встроенным каталогом.
    /// Для неподдерживаемых языков выбирает английский.
    #[cfg(any(windows, test))]
    pub(crate) const fn from_windows_language_id(id: u16) -> Self {
        match id & 0x03ff {
            0x04 if matches!(id, 0x0004 | 0x0804 | 0x1004 | 0x7804) => Self::ZhCn,
            0x07 => Self::De,
            0x0a => Self::Es,
            0x0c => Self::Fr,
            0x11 => Self::Ja,
            0x19 => Self::Ru,
            _ => Self::En,
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/text_resources.rs"));

static LOCALE: AtomicU32 = AtomicU32::new(match BUILD_LOCALE {
    Some(locale) => locale.code(),
    None => Locale::En.code(),
});

/// Выбирает язык для последующих обращений к встроенным текстам.
#[cfg(windows)]
pub(crate) fn set_locale(locale: Locale) {
    LOCALE.store(locale.code(), Ordering::Relaxed);
}

/// Возвращает язык, который используют макросы текстовых ресурсов.
pub(crate) fn locale() -> Locale {
    Locale::from_code(LOCALE.load(Ordering::Relaxed)).unwrap_or(Locale::En)
}

/// Кодирует динамическую подпись с завершающим нулём для Win32.
#[cfg(windows)]
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
#[path = "../tools/text_catalog.rs"]
mod text_catalog;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_language_ids_select_the_matching_catalog() {
        for (id, locale) in [
            (0x0809, Locale::En),
            (0x0419, Locale::Ru),
            (0x0c07, Locale::De),
            (0x080a, Locale::Es),
            (0x0c0c, Locale::Fr),
            (0x0411, Locale::Ja),
            (0x0804, Locale::ZhCn),
            (0x1004, Locale::ZhCn),
        ] {
            assert_eq!(Locale::from_windows_language_id(id), locale, "{id:#06x}");
        }
    }

    #[test]
    fn unsupported_windows_languages_fall_back_to_english() {
        assert_eq!(Locale::from_windows_language_id(0x0404), Locale::En);
        assert_eq!(Locale::from_windows_language_id(0x0412), Locale::En);
    }

    #[test]
    fn saved_language_codes_restore_the_same_catalog() {
        for (code, locale) in [
            (1, Locale::En),
            (2, Locale::Ru),
            (3, Locale::De),
            (4, Locale::Es),
            (5, Locale::Fr),
            (6, Locale::Ja),
            (7, Locale::ZhCn),
        ] {
            assert_eq!(locale.code(), code);
            assert_eq!(Locale::from_code(code), Some(locale));
        }
        assert_eq!(Locale::from_code(0), None);
        assert_eq!(Locale::from_code(8), None);
    }

    #[test]
    fn the_formatted_diagnostic_keeps_the_system_detail_verbatim() {
        let detail = "123: ошибка ввода {operation}";
        let diagnostic = resource!(format ERROR_DIALOG, error = detail);
        assert_eq!(
            diagnostic,
            resource!(ERROR_DIALOG).replace("{error}", detail)
        );
    }
}
