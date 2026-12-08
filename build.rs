fn main() -> std::io::Result<()> {
    let amber = "assets/brand/cargopets-amber.ico";
    let purple = "assets/brand/cargopets-purple.ico";
    println!("cargo:rerun-if-changed={amber}");
    println!("cargo:rerun-if-changed={purple}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon(amber)
            .set_icon_with_id(purple, "2")
            .compile()?;
    }

    Ok(())
}
