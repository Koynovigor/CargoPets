use std::{collections::BTreeMap, io};

/// Читает основной каталог и заменяет переведённые значения из дополнительного файла.
/// Возвращает ошибку для повторяющихся или неизвестных ключей и некорректных значений.
pub(super) fn resolve<'a>(
    base: &'a str,
    translation: Option<&str>,
) -> io::Result<BTreeMap<&'a str, String>> {
    let mut values = parse(base)?;
    if let Some(translation) = translation {
        for (key, value) in parse(translation)? {
            let original = values
                .get_mut(key)
                .ok_or_else(|| invalid(format!("Неизвестный ключ перевода {key}")))?;
            *original = value;
        }
    }
    Ok(values)
}

fn parse(input: &str) -> io::Result<BTreeMap<&str, String>> {
    let mut values = BTreeMap::new();
    for (number, line) in input.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=').ok_or_else(|| {
            invalid(format!(
                "Строка {} должна иметь вид KEY = текст",
                number + 1
            ))
        })?;
        let key = key.trim();
        if !key.starts_with(|c: char| c.is_ascii_uppercase())
            || !key
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
        {
            return Err(invalid(format!("Некорректный ключ ресурса {key:?}")));
        }
        let value = decode(value.trim())
            .ok_or_else(|| invalid(format!("Некорректное значение ресурса {key}")))?;
        if values.insert(key, value).is_some() {
            return Err(invalid(format!("Повторяющийся ключ ресурса {key}")));
        }
    }
    Ok(values)
}

fn decode(value: &str) -> Option<String> {
    if value.is_empty() || value.contains('\0') {
        return None;
    }
    let mut text = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        text.push(match c {
            '\\' => match chars.next()? {
                'n' => '\n',
                '\\' => '\\',
                _ => return None,
            },
            _ => c,
        });
    }
    Some(text)
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_translation_overrides_only_supplied_messages() {
        let base = "OPEN = Открыть\nERROR = Сбой\\n{error}";
        let translated = resolve(base, Some("OPEN = Öffnen")).unwrap();
        assert_eq!(translated["OPEN"], "Öffnen");
        assert_eq!(translated["ERROR"], "Сбой\n{error}");
    }

    #[test]
    fn conflicting_and_unknown_translations_are_rejected() {
        let base = "OPEN = Открыть";
        for translation in ["OPEN = Open\nOPEN = Show", "OPNE = Open"] {
            let error = resolve(base, Some(translation)).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        }
    }
}
