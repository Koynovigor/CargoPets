use std::{collections::BTreeMap, io};

type Catalog<'a> = BTreeMap<&'a str, String>;

/// Проверяет полноту переводов и генерирует макрос выбора встроенных строк.
/// Первым указывается исходный каталог, остальные должны содержать те же ключи и параметры.
///
/// # Errors
///
/// Возвращает ошибку, если нет ни одного каталога, нарушен формат или не совпадают ключи и параметры переводов.
pub(super) fn generate(
    sources: &[(&str, &str, &str)],
    build_locale: Option<&str>,
) -> io::Result<String> {
    let mut catalogs = Vec::new();
    for &(tag, variant, source) in sources {
        let with_path = |error| invalid(format!("resources/{tag}.properties: {error}"));
        let values = parse(source).map_err(with_path)?;
        if let Some((_, base)) = catalogs.first() {
            validate(base, &values).map_err(with_path)?;
        }
        catalogs.push((variant, values));
    }

    let (_, base) = catalogs
        .first()
        .ok_or_else(|| invalid("Нет встроенных каталогов".to_owned()))?;
    let mut output = String::new();
    let build_locale = build_locale.map_or_else(
        || "None".to_owned(),
        |variant| format!("Some(Locale::{variant})"),
    );
    output.push_str(&format!(
        "/// Язык, явно заданный при сборке через CARGOPETS_LOCALE.\n\
         pub(crate) const BUILD_LOCALE: Option<Locale> = {build_locale};\n"
    ));
    output.push_str(concat!(
        "/// Возвращает строку выбранного языка, кодирует её в UTF-16 для Win32 или форматирует её.\n",
        "macro_rules! resource {\n",
    ));
    for (&key, value) in base {
        if key == "APP_NAME" {
            output.push_str(&format!("    ({key}) => {{ {value:?} }};\n"));
            output.push_str(&format!(
                "    (wide {key}) => {{ ::windows_sys::w!({value:?}) }};\n"
            ));
            continue;
        }
        append_match(&mut output, &catalogs, key, key, |value| {
            format!("{value:?}")
        });
        append_match(
            &mut output,
            &catalogs,
            &format!("wide {key}"),
            key,
            |value| format!("::windows_sys::w!({value:?})"),
        );
        if !parameters(value, key)?.is_empty() {
            append_match(
                &mut output,
                &catalogs,
                &format!("format {key}, $($argument:tt)+"),
                key,
                |value| format!("::std::format!({value:?}, $($argument)+)"),
            );
        }
    }
    output.push_str("}\npub(crate) use resource;\n");
    Ok(output)
}

fn append_match(
    output: &mut String,
    catalogs: &[(&str, Catalog<'_>)],
    rule: &str,
    key: &str,
    expression: impl Fn(&str) -> String,
) {
    output.push_str(&format!(
        "    ({rule}) => {{\n        match $crate::text::locale() {{\n"
    ));
    for (variant, catalog) in catalogs {
        let value = expression(&catalog[key]);
        output.push_str(&format!(
            "            $crate::text::Locale::{variant} => {value},\n"
        ));
    }
    output.push_str("        }\n    };\n");
}

fn validate(base: &Catalog<'_>, translation: &Catalog<'_>) -> io::Result<()> {
    for &key in translation.keys() {
        if !base.contains_key(key) {
            return Err(invalid(format!("Неизвестный ключ перевода {key}")));
        }
    }
    for (&key, original) in base {
        let value = translation
            .get(key)
            .ok_or_else(|| invalid(format!("Пропущен ключ перевода {key}")))?;
        if key == "APP_NAME" && original != value {
            return Err(invalid(format!(
                "Значение {key} должно совпадать во всех каталогах"
            )));
        }
        if parameters(value, key)? != parameters(original, key)? {
            return Err(invalid(format!("Параметры шаблона {key} не совпадают")));
        }
    }
    Ok(())
}

fn parameters<'a>(mut text: &'a str, key: &str) -> io::Result<Vec<&'a str>> {
    let error = || invalid(format!("Некорректный шаблон ресурса {key}"));
    let mut arguments = Vec::new();
    while let Some(index) = text.find(['{', '}']) {
        let brace = text.as_bytes()[index];
        text = &text[index + 1..];
        if text.as_bytes().first() == Some(&brace) {
            text = &text[1..];
        } else if brace == b'{' {
            let end = text
                .find(['{', '}'])
                .filter(|&end| text.as_bytes()[end] == b'}')
                .ok_or_else(&error)?;
            arguments.push(&text[..end]);
            text = &text[end + 1..];
        } else {
            return Err(error());
        }
    }
    arguments.sort_unstable();
    Ok(arguments)
}

fn parse(input: &str) -> io::Result<Catalog<'_>> {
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
    fn translated_templates_can_reorder_arguments() {
        let base = "ERROR = {operation}: {error:?}";
        let translation = "ERROR = {error:?} ({operation})";
        assert!(generate(&[("ru", "Ru", base), ("de", "De", translation)], None).is_ok());
    }

    #[test]
    fn catalogs_require_every_key_and_each_template_argument() {
        let base = "OPEN = Открыть\nERROR = {operation}: {error:?}";
        for translation in [
            "OPEN = Open",
            "OPEN = Open\nOPEN = Show",
            "OPNE = Open\nERROR = {operation}: {error:?}",
            "OPEN = Open\nERROR = {operation}: {error}",
            "OPEN = Open\nERROR = {operation}: {other:?}",
            "OPEN = Open\nERROR = {operation}: {error:?",
            "OPEN = Open\nERROR = {operation}: {error:?}\nEXTRA = Extra",
        ] {
            let error =
                generate(&[("ru", "Ru", base), ("en", "En", translation)], None).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        }
    }
}
