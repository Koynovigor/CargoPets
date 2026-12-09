use std::{env, fs, io, path::PathBuf};

#[path = "tools/text_catalog.rs"]
mod text_catalog;

fn main() -> std::io::Result<()> {
    embed_text()?;
    let amber = "assets/brand/cargopets-amber.ico";
    let purple = "assets/brand/cargopets-purple.ico";
    println!("cargo:rerun-if-changed={amber}");
    println!("cargo:rerun-if-changed={purple}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon(amber).set_icon_with_id(purple, "2");
        const RELEASE_VERSION: &str = "CARGOPETS_RELEASE_VERSION";
        println!("cargo:rerun-if-env-changed={RELEASE_VERSION}");
        match env::var(RELEASE_VERSION) {
            Ok(version) => {
                let number = windows_version(&version)?;
                println!("cargo:rustc-env=CARGOPETS_APP_VERSION={version}");
                resource
                    .set("FileVersion", &version)
                    .set("ProductVersion", &version)
                    .set_version_info(winresource::VersionInfo::FILEVERSION, number)
                    .set_version_info(winresource::VersionInfo::PRODUCTVERSION, number);
            }
            Err(env::VarError::NotPresent) => {
                println!(
                    "cargo:rustc-env=CARGOPETS_APP_VERSION={}",
                    env!("CARGO_PKG_VERSION")
                );
            }
            Err(error) => return Err(io::Error::other(format!("{RELEASE_VERSION}: {error}"))),
        }
        resource.compile()?;
    }

    Ok(())
}

fn windows_version(version: &str) -> io::Result<u64> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("CARGOPETS_RELEASE_VERSION: {version:?} (A.B.C, 0..=65535)"),
        )
    };
    let mut parts = version.splitn(3, '.');
    let mut number = 0;
    for shift in [48, 32, 16] {
        let part = parts.next().ok_or_else(&invalid)?;
        let value = part.parse::<u16>().map_err(|_| invalid())?;
        if !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(invalid());
        }
        number |= u64::from(value) << shift;
    }
    Ok(number)
}

fn embed_text() -> io::Result<()> {
    const BASE: &str = "resources/ru.properties";
    println!("cargo:rerun-if-changed={BASE}");
    println!("cargo:rerun-if-env-changed=CARGOPETS_LOCALE");
    let locale = match env::var("CARGOPETS_LOCALE") {
        Ok(locale) => locale,
        Err(env::VarError::NotPresent) => String::from("ru"),
        Err(error) => return Err(io::Error::other(error)),
    };
    if !locale
        .split('-')
        .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric()))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "CARGOPETS_LOCALE",
        ));
    }
    let base = fs::read_to_string(BASE)?;
    let translation = if locale == "ru" {
        None
    } else {
        let path = format!("resources/{locale}.properties");
        println!("cargo:rerun-if-changed={path}");
        Some(
            fs::read_to_string(&path)
                .map_err(|error| io::Error::other(format!("{path}: {error}")))?,
        )
    };
    let mut output = String::from(concat!(
        "/// Возвращает встроенную строку по ключу, при необходимости в UTF-16 для Win32.\n",
        "macro_rules! resource {\n",
    ));
    for (key, value) in text_catalog::resolve(&base, translation.as_deref())? {
        output.push_str(&format!(
            "    ({key}) => {{ {value:?} }};\n    (wide {key}) => {{ ::windows_sys::w!({value:?}) }};\n",
        ));
    }
    output.push_str("}\npub(crate) use resource;\n");
    let out =
        env::var_os("OUT_DIR").ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "OUT_DIR"))?;
    fs::write(PathBuf::from(out).join("text_resources.rs"), output)
}
