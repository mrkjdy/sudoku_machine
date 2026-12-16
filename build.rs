use std::{collections::BTreeSet, env, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    const DATE_FONT: &str = "assets/fonts/OpenSans-Regular.ttf";
    println!("cargo:rerun-if-changed={DATE_FONT}");

    if env::var("CARGO_CFG_TARGET_FAMILY")? != "wasm" {
        return Ok(());
    }

    // Ship the date font's character coverage without embedding another copy of the font.
    let data = fs::read(DATE_FONT)?;
    let font = ttf_parser::Face::parse(&data, 0)?;
    let cmap = font.tables().cmap.ok_or("Date font has no character map")?;
    let mut codepoints = BTreeSet::new();
    for table in cmap
        .subtables
        .into_iter()
        .filter(|table| table.is_unicode())
    {
        table.codepoints(|codepoint| {
            if table.glyph_index(codepoint).is_some() {
                codepoints.insert(codepoint);
            }
        });
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").ok_or("Missing OUT_DIR")?);
    let codepoints: Vec<_> = codepoints.into_iter().collect();
    fs::write(
        output.join("date_font_codepoints.rs"),
        format!("&{codepoints:?}"),
    )?;
    Ok(())
}
