//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! End-to-end example: consume an AST `v2.0` JSON [`SiteAsset`], render HTML,
//! Typst source, Markdown, and (with `--features pdf`) compile a PDF.
//!
//! Run with:
//!   cargo run --example render_doc -- path/to/asset.json
//!
//! Outputs are written alongside the input:
//!   asset.html, asset.typ, asset.md, asset.pdf

use markplus_render::{RenderEngine, SiteAsset};
use serde_json::json;
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let input_path: PathBuf = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            eprintln!("No AST JSON path given — using built-in AST v2.0 demo asset.");
            PathBuf::from("example.json")
        });

    let asset = if input_path.exists() {
        let raw = std::fs::read_to_string(&input_path)?;
        SiteAsset::from_json_str(&raw)?
    } else {
        SiteAsset::new(
            Some(json!({
                "title": "MarkPlus Render Demo",
                "author": "Demo User",
                "date": "2026-11-29",
                "tags": ["demo", "markplus", "v2"]
            })),
            vec![
                json!({
                    "t": "heading",
                    "level": 1,
                    "children": [{ "t": "text", "text": "MarkPlus Render Demo" }]
                }),
                json!({
                    "t": "paragraph",
                    "children": [
                        { "t": "text", "text": "This is a " },
                        { "t": "strong", "children": [{ "t": "text", "text": "demonstration" }] },
                        { "t": "text", "text": " document rendered by " },
                        { "t": "code_span", "text": "markplus_render" },
                        { "t": "text", "text": "." }
                    ]
                }),
                json!({
                    "t": "fenced",
                    "name": "rust",
                    "raw": "fn greet(name: &str) -> String {\n    format!(\"Hello, {name}!\")\n}"
                }),
                json!({
                    "t": "table",
                    "align": ["left", "center", "right"],
                    "headers": [
                        { "t": "_cell", "children": [{ "t": "text", "text": "Target" }] },
                        { "t": "_cell", "children": [{ "t": "text", "text": "Native" }] },
                        { "t": "_cell", "children": [{ "t": "text", "text": "WASM" }] }
                    ],
                    "rows": [[
                        { "t": "_cell", "children": [{ "t": "text", "text": "HTML / Typst" }] },
                        { "t": "_cell", "children": [{ "t": "text", "text": "Yes" }] },
                        { "t": "_cell", "children": [{ "t": "text", "text": "Yes" }] }
                    ]]
                }),
            ],
        )
    };
    println!("Loaded {} AST blocks", asset.ast.len());

    let templates_dir =
        PathBuf::from(std::env::var("MARKPLUS_TEMPLATES").unwrap_or_else(|_| "templates".into()));

    let engine = if templates_dir.exists() {
        RenderEngine::builder()
            .with_templates(&templates_dir)
            .build()?
    } else {
        let html_tpl = include_str!("../templates/default/article.html.jinja");
        let typ_tpl = include_str!("../templates/default/article.typ.jinja");
        RenderEngine::builder().build_with_templates(std::collections::HashMap::from([
            ("default/article.html.jinja".into(), html_tpl.into()),
            ("default/article.typ.jinja".into(), typ_tpl.into()),
        ]))?
    };

    let html = engine.render_html(&asset, "default/article.html.jinja")?;
    let html_path = input_path.with_extension("html");
    std::fs::write(&html_path, &html)?;
    println!("HTML written -> {}", html_path.display());

    let typ_src = engine.render_typst_string(&asset, "default/article.typ.jinja")?;
    let typ_path = input_path.with_extension("typ");
    std::fs::write(&typ_path, &typ_src)?;
    println!("Typst written -> {}", typ_path.display());

    let md_src = engine.render_markdown(&asset)?;
    let md_path = input_path.with_extension("md");
    std::fs::write(&md_path, &md_src)?;
    println!("Markdown written -> {}", md_path.display());

    #[cfg(feature = "pdf")]
    {
        println!("Compiling PDF via typst-as-lib...");
        match engine.compile_pdf(&typ_src) {
            Ok(pdf_bytes) => {
                let pdf_path = input_path.with_extension("pdf");
                std::fs::write(&pdf_path, &pdf_bytes)?;
                println!(
                    "PDF written  -> {} ({} bytes)",
                    pdf_path.display(),
                    pdf_bytes.len()
                );
            }
            Err(e) => eprintln!("PDF compile skipped: {e}"),
        }
    }

    Ok(())
}
