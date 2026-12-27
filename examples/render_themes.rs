//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! Render an AST `v2.0` JSON file (`mpc core notes.md -o notes.json`) through
//! every built-in theme.
//!
//! ```text
//! cargo run --example render_themes -- notes.json out_dir
//! ```
//!
//! Writes `paper.html`, `docs.html`, `simple.typ`, `report.typ` and, with the
//! `pdf` feature, `simple.pdf` and `report.pdf`.

use std::path::Path;

use markplus_render::{RenderEngine, SiteAsset, themes};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(out)) = (args.next(), args.next()) else {
        anyhow::bail!("usage: render_themes <asset.json> <out_dir>");
    };
    let asset = SiteAsset::from_json_str(&std::fs::read_to_string(input)?)?;
    let engine = themes::register_default_themes(RenderEngine::builder())
        .build_with_templates(Default::default())?;

    let out = Path::new(&out);
    std::fs::create_dir_all(out)?;
    for name in themes::HTML_THEMES {
        let html = engine.render_html_with_theme(&asset, name)?;
        std::fs::write(out.join(format!("{name}.html")), html)?;
    }
    for name in themes::PDF_THEMES {
        let typ = engine.render_typst_with_theme(&asset, name)?;
        std::fs::write(out.join(format!("{name}.typ")), typ)?;
        #[cfg(feature = "pdf")]
        std::fs::write(
            out.join(format!("{name}.pdf")),
            engine.render_pdf_with_theme(&asset, name)?,
        )?;
    }
    println!("wrote {}", out.display());
    Ok(())
}
