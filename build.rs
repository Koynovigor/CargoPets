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
    const LOCALES: [(&str, &str); 7] = [
        ("ru", "Ru"),
        ("en", "En"),
        ("de", "De"),
        ("es", "Es"),
        ("fr", "Fr"),
        ("ja", "Ja"),
        ("zh-CN", "ZhCn"),
    ];
    const LOCALE_ENV: &str = "CARGOPETS_LOCALE";
    println!("cargo:rerun-if-env-changed={LOCALE_ENV}");
    let build_locale = match env::var(LOCALE_ENV) {
        Ok(locale) => {
            let (_, variant) = LOCALES
                .iter()
                .find(|(tag, _)| tag.eq_ignore_ascii_case(&locale))
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!(
                            "{LOCALE_ENV}: {locale:?}; допустимы en, ru, de, es, fr, ja, zh-CN"
                        ),
                    )
                })?;
            Some(*variant)
        }
        Err(env::VarError::NotPresent) => None,
        Err(error) => return Err(io::Error::other(error)),
    };
    let files = LOCALES
        .iter()
        .map(|(tag, _)| {
            let path = format!("resources/{tag}.properties");
            println!("cargo:rerun-if-changed={path}");
            fs::read_to_string(&path)
                .map_err(|error| io::Error::new(error.kind(), format!("{path}: {error}")))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let catalogs: Vec<_> = LOCALES
        .iter()
        .zip(&files)
        .map(|(&(tag, variant), source)| (tag, variant, source.as_str()))
        .collect();
    let output = text_catalog::generate(&catalogs, build_locale)?;
    let out =
        env::var_os("OUT_DIR").ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "OUT_DIR"))?;
    fs::write(PathBuf::from(out).join("text_resources.rs"), output)
}
