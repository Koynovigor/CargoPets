//! Встроенные тексты приложения из каталога локализации.

include!(concat!(env!("OUT_DIR"), "/text_resources.rs"));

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
    #[test]
    fn the_formatted_diagnostic_keeps_the_system_detail_verbatim() {
        let detail = "123: ошибка ввода {operation}";
        let diagnostic = format!(resource!(ERROR_DIALOG), error = detail);
        assert!(diagnostic.contains(detail));
    }
}
