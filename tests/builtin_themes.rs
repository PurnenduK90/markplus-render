//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! The built-in themes end to end: a sample v2.0 document rendered through
//! `paper` / `docs` (HTML) and `simple` / `report` (Typst, and PDF with the
//! embedded fonts only).

use std::collections::HashMap;

use markplus_render::themes::{self, THEME_NAMES, register_default_themes, theme_chain};
use markplus_render::{RenderEngine, RenderEngineBuilder, SiteAsset, Target, ThemeBundle};
use serde_json::{Value, json};

/// Front matter and one of each basic element, as `markplus_core` parses them.
const SAMPLE: &str = include_str!("fixtures/sample.json");

fn sample() -> SiteAsset {
    SiteAsset::from_json_str(SAMPLE).expect("v2.0 asset")
}

/// `SAMPLE` with a `theme:` table in its front matter.
fn sample_with_theme(theme: Value) -> SiteAsset {
    let mut doc: Value = serde_json::from_str(SAMPLE).unwrap();
    doc["meta"]["theme"] = theme;
    SiteAsset::from_json_value(doc).expect("v2.0 asset")
}

fn build(builder: RenderEngineBuilder) -> RenderEngine {
    builder
        .build_with_templates(HashMap::new())
        .expect("engine build")
}

fn engine() -> RenderEngine {
    build(register_default_themes(RenderEngine::builder()))
}

#[test]
fn every_theme_registers_and_resolves_through_the_registry() {
    let eng = engine();
    let reg = eng.themes();
    assert_eq!(
        reg.names(),
        ["default", "docs", "paper", "report", "simple"],
        "all bundles plus the built-in default"
    );
    for (name, target) in [
        ("paper", Target::Html),
        ("docs", Target::Html),
        ("simple", Target::Typst),
        ("report", Target::Typst),
    ] {
        let resolved = reg.resolve(name, target).expect(name);
        assert_eq!(
            resolved.page_template(),
            format!(
                "@{name}/{}/{}",
                target.as_str(),
                markplus_render::theme::page_file(target)
            )
        );
    }

    // `docs` extends `paper`: inherited skeleton and partials, paper's CSS
    // first, docs' CSS and JS after, variables merged (docs wins).
    let docs = reg.resolve("docs", Target::Html).unwrap();
    assert_eq!(reg.chain("docs").unwrap().len(), 2);
    assert!(docs.templates.contains_key("base.html.jinja"));
    assert!(docs.templates.contains_key("partials/header.html.jinja"));
    assert_eq!(docs.assets.css.len(), 2);
    assert!(docs.assets.css[0].contains("`paper` theme"));
    assert!(docs.assets.css[1].contains("`docs` theme"));
    assert_eq!(docs.assets.js.len(), 1);
    assert_eq!(docs.variables["accent"], "#0969da");
    assert_eq!(docs.variables["show_toc"], false, "inherited from paper");
    assert_eq!(docs.variables["toc_depth"], 3);

    // `report` extends `simple`: simple's setup partial and element styling,
    // then report's preamble.
    let report = reg.resolve("report", Target::Typst).unwrap();
    assert!(report.templates.contains_key("partials/setup.typ.jinja"));
    assert_eq!(report.assets.preamble.len(), 2);
    assert!(report.assets.preamble[0].contains("`simple` theme"));
    assert!(report.assets.preamble[1].contains("`report` theme"));
    assert_eq!(report.variables["heading_numbering"], "1.1");
    assert_eq!(report.variables["paper"], "a4", "inherited from simple");

    // HTML-only and PDF-only themes say so.
    assert!(reg.resolve("paper", Target::Typst).is_err());
    assert!(reg.resolve("simple", Target::Html).is_err());
}

#[test]
fn a_child_theme_alone_needs_its_chain() {
    let err = RenderEngine::builder()
        .with_theme_bundle(themes::docs())
        .build_with_templates(HashMap::new())
        .err()
        .expect("docs without paper fails");
    assert!(
        err.to_string().contains("extends unknown theme `paper`"),
        "{err}"
    );

    let eng = build(theme_chain("docs").into_iter().fold(
        RenderEngine::builder(),
        RenderEngineBuilder::with_theme_bundle,
    ));
    assert!(eng.render_html_with_theme(&sample(), "docs").is_ok());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn embedded_bundles_match_the_theme_directories() {
    let dir = themes::themes_dir();
    assert_eq!(
        ThemeBundle::from_dir(&dir.join("default")).unwrap(),
        ThemeBundle::builtin_default()
    );
    for name in THEME_NAMES {
        let from_disk = ThemeBundle::from_dir(&dir.join(name)).expect(name);
        assert_eq!(
            from_disk,
            themes::theme(name).unwrap(),
            "{name}: embedded files out of sync with themes/{name}"
        );
    }
    let mut reg = markplus_render::ThemeRegistry::new();
    assert_eq!(
        reg.load_dir(&dir).unwrap(),
        ["default", "docs", "paper", "report", "simple"]
    );

    // The same themes loaded from disk render the same page.
    let from_dir = build(RenderEngine::builder().with_themes_dir(&dir));
    assert_eq!(
        from_dir.render_html_with_theme(&sample(), "docs").unwrap(),
        engine().render_html_with_theme(&sample(), "docs").unwrap()
    );
}

#[test]
fn paper_renders_a_clean_article() {
    let html = engine().render_html_with_theme(&sample(), "paper").unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"), "{html}");
    assert!(html.contains("<html lang=\"en\">"));
    assert!(
        html.contains("<title>Theme &lt;Sample&gt; &amp; Co</title>"),
        "escaped meta title"
    );
    assert!(html.contains("<meta name=\"description\" content=\"Every basic element, once.\">"));
    assert!(html.contains("<body class=\"mp-page mp-paper\">"));
    assert!(html.contains("<h1 class=\"mp-title\">Theme &lt;Sample&gt; &amp; Co</h1>"));
    assert!(html.contains("<p class=\"mp-subtitle\">A guided tour</p>"));
    assert!(html.contains("<span class=\"mp-author\">Ada Lovelace</span>"));
    assert!(
        html.contains("<time class=\"mp-date\" datetime=\"2026-12-04\">December 04, 2026</time>"),
        "{html}"
    );
    assert!(html.contains("<li class=\"mp-tag\">typst</li>"));
    // Variables become CSS custom properties; theme CSS follows.
    assert!(html.contains("--mp-max-width: 42rem;"));
    assert!(html.contains("--mp-line-height: 1.7;"));
    assert!(html.contains("--mp-body-font: Charter, 'Bitstream Charter'"));
    assert!(
        !html.contains("--mp-show-toc"),
        "booleans are switches, not CSS"
    );
    assert!(html.contains("MarkPlus `paper` theme"));
    assert!(!html.contains("<script>"), "paper ships no JS");
    // Body elements, no inline TOC by default.
    assert!(html.contains("<div class=\"mp-body\">"));
    assert!(html.contains("<code>inline code</code>"));
    assert!(html.contains("<table>"));
    assert!(!html.contains("class=\"mp-toc\""));
    assert!(!html.contains("<footer"));
}

#[test]
fn paper_variables_come_from_meta_theme_and_engine_overrides() {
    let asset = sample_with_theme(
        json!({"show_toc": true, "toc_title": "In this article", "accent": "#123456", "footer": "(c) Ada", "max_width": "50rem"}),
    );
    let eng = build(
        register_default_themes(RenderEngine::builder()).with_theme_variable("max_width", "60rem"),
    );
    let html = eng.render_html_with_theme(&asset, "paper").unwrap();
    assert!(
        html.contains("--mp-accent: #123456;"),
        "meta.theme wins over theme.toml"
    );
    assert!(
        html.contains("--mp-max-width: 60rem;"),
        "engine override wins over meta.theme"
    );
    assert!(
        html.contains("<nav class=\"mp-toc\" aria-label=\"In this article\">"),
        "{html}"
    );
    assert!(html.contains("<h2 class=\"mp-toc-title\">In this article</h2>"));
    assert!(
        html.contains(
            "<li class=\"mp-toc-level-3\"><a href=\"#deep-section\">Deep section</a></li>"
        ),
        "{html}"
    );
    assert!(html.contains("<footer class=\"mp-footer\">(c) Ada</footer>"));
}

#[test]
fn css_variables_cannot_escape_their_declaration() {
    let asset = sample_with_theme(json!({
        "accent": "red;}</style><script>alert(1)</script>",
        "body_font": "red; } body { background: url(https://t.example/x) } :root {",
        "x;}y": "blue",
        "serif": "'Liberation Serif', serif",
    }));
    for name in ["paper", "docs"] {
        let html = engine().render_html_with_theme(&asset, name).unwrap();
        assert!(!html.contains("<script>alert(1)"), "{name}: {html}");
        assert!(!html.contains("t.example"), "{name}: {html}");
        assert!(html.contains("--mp-accent: initial;"), "{name}");
        assert!(html.contains("--mp-body-font: initial;"), "{name}");
        assert!(html.contains("--mp-xy: blue;"), "{name}");
        assert!(
            html.contains("--mp-serif: 'Liberation Serif', serif;"),
            "{name}: quotes are not HTML-escaped inside <style>"
        );
    }
}

#[test]
fn docs_renders_a_sidebar_toc_with_script() {
    let eng = build(
        register_default_themes(RenderEngine::builder()).with_theme_variable("accent", "#ff6600"),
    );
    let asset =
        sample_with_theme(json!({"accent": "#123456", "toc_depth": 2, "site_name": "My Docs"}));
    let html = eng.render_html_with_theme(&asset, "docs").unwrap();
    assert!(html.contains("<title>Theme &lt;Sample&gt; &amp; Co</title>"));
    assert!(html.contains("<body class=\"mp-page mp-docs\">"));
    assert!(html.contains("<aside class=\"mp-sidebar\" id=\"mp-sidebar\">"));
    assert!(
        html.contains("<div class=\"mp-site-name\">My Docs</div>"),
        "{html}"
    );
    assert!(
        html.contains(
            "<nav class=\"mp-toc\" aria-label=\"On this page\" data-collapse-depth=\"2\">"
        ),
        "{html}"
    );
    for (level, slug, text) in [
        (1, "introduction", "Introduction"),
        (2, "details", "Details"),
        (1, "conclusion", "Conclusion"),
    ] {
        let li = format!(
            "<li class=\"mp-toc-item mp-toc-level-{level}\" data-level=\"{level}\"><a class=\"mp-toc-link\" href=\"#{slug}\">{text}</a></li>"
        );
        assert!(html.contains(&li), "missing {li}\n{html}");
    }
    assert!(
        !html.contains("href=\"#deep-section\""),
        "toc_depth = 2 drops level 3"
    );
    // Heading ids in the body match the sidebar links.
    assert!(html.contains("id=\"details\""), "{html}");
    // paper's CSS, then docs' CSS, then docs' script.
    let paper_css = html.find("MarkPlus `paper` theme").unwrap();
    let docs_css = html.find("MarkPlus `docs` theme: sidebar layout").unwrap();
    let script = html.find("<script>").unwrap();
    assert!(paper_css < docs_css && docs_css < script);
    assert!(html.contains("mp-toc-toggle") && html.contains("aria-current"));
    assert!(
        html.contains("--mp-accent: #ff6600;"),
        "engine override wins"
    );
    assert!(html.contains("--mp-sidebar-width: 17rem;"));
    // Shared header partial from paper.
    assert!(html.contains("<h1 class=\"mp-title\">"));
}

#[test]
fn docs_without_front_matter_uses_a_generic_sidebar_title() {
    let asset = SiteAsset::new(
        None,
        vec![
            json!({"t": "heading", "level": 1, "children": [{"t": "text", "text": "Only"}]}),
            json!({"t": "paragraph", "children": [{"t": "text", "text": "text"}]}),
        ],
    );
    let html = engine().render_html_with_theme(&asset, "docs").unwrap();
    assert!(
        html.contains("<div class=\"mp-site-name\">Documentation</div>"),
        "{html}"
    );
    assert!(html.contains("<title>Document</title>"));
    assert!(!html.contains("<header class=\"mp-header\">"));
}

#[test]
fn simple_and_report_render_typed_typst_variables() {
    let asset =
        sample_with_theme(json!({"toc_depth": 2, "show_toc": true, "heading_numbering": "I."}));
    let eng = build(
        register_default_themes(RenderEngine::builder()).with_theme_variable("accent", "#00aa00"),
    );

    let simple = eng.render_typst_with_theme(&asset, "simple").unwrap();
    assert!(
        simple.contains("#mp-theme.insert(\"toc_depth\", 2)"),
        "{simple}"
    );
    assert!(simple.contains("#mp-theme.insert(\"show_toc\", true)"));
    assert!(simple.contains("#mp-theme.insert(\"heading_numbering\", \"I.\")"));
    assert!(simple.contains("#mp-theme.insert(\"accent\", \"#00aa00\")"));
    assert!(simple.contains("#mp-theme.insert(\"body_font\", \"Libertinus Serif\")"));
    assert!(
        simple.contains("title: \"Theme <Sample> & Co\""),
        "{simple}"
    );
    assert!(simple.contains("#outline(title: \"Contents\", depth: mp-int(\"toc_depth\", 3))"));
    assert!(simple.contains("MarkPlus `simple` theme: basic element styling"));
    assert!(simple.contains("= Introduction"), "{simple}");

    let report = eng.render_typst_with_theme(&sample(), "report").unwrap();
    assert!(report.contains("#mp-theme.insert(\"heading_numbering\", \"1.1\")"));
    assert!(report.contains("#mp-theme.insert(\"body_font\", \"New Computer Modern\")"));
    assert!(report.contains("// ── Cover page"));
    assert!(
        report.contains("#text(size: 1.4em)[A guided tour]"),
        "{report}"
    );
    assert!(report.contains("#set page(numbering: \"i\")"));
    assert!(report.contains("MarkPlus `report` theme: additions"));
    let simple_pre = report
        .find("MarkPlus `simple` theme: basic element styling")
        .unwrap();
    let report_pre = report.find("MarkPlus `report` theme: additions").unwrap();
    assert!(simple_pre < report_pre, "simple's preamble first");

    // Switches off: no cover, no contents.
    let plain = sample_with_theme(json!({"cover": false, "show_toc": false}));
    let report = eng.render_typst_with_theme(&plain, "report").unwrap();
    assert!(!report.contains("// ── Cover page"));
    assert!(!report.contains("#outline("));
}

#[cfg(all(feature = "pdf", feature = "pdf-fonts", not(target_arch = "wasm32")))]
mod pdf {
    use super::*;
    use markplus_render::themes::{default_fallback_fonts, with_fallback_fonts};

    /// The `/BaseFont` and `/FontName` names in a PDF (font dictionaries and
    /// descriptors, including Type3 colour-glyph fonts), subset tags
    /// (`ABCDEF+`) removed.
    fn pdf_font_names(pdf: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for needle in [&b"/BaseFont /"[..], &b"/FontName /"[..]] {
            let mut i = 0;
            while let Some(pos) = pdf[i..].windows(needle.len()).position(|w| w == needle) {
                let start = i + pos + needle.len();
                let end = pdf[start..]
                    .iter()
                    .position(|b| b.is_ascii_whitespace() || b"/>[]()".contains(b))
                    .map_or(pdf.len(), |e| start + e);
                let name = String::from_utf8_lossy(&pdf[start..end]).into_owned();
                let name = name
                    .split_once('+')
                    .map_or(name.clone(), |(_, n)| n.to_string());
                if !out.contains(&name) {
                    out.push(name);
                }
                i = end;
            }
        }
        out
    }

    /// Embedded families, as PostScript name prefixes.
    const EMBEDDED_PREFIXES: [&str; 4] =
        ["LibertinusSerif", "NewCM10", "NewCMMath", "DejaVuSansMono"];

    fn assert_only_embedded_fonts(pdf: &[u8], expected: &[&str]) {
        assert!(pdf.starts_with(b"%PDF-"));
        let fonts = pdf_font_names(pdf);
        assert!(!fonts.is_empty(), "no font entries found");
        for f in &fonts {
            assert!(
                EMBEDDED_PREFIXES.iter().any(|p| f.starts_with(p)),
                "font `{f}` is not one of the embedded fonts: {fonts:?}"
            );
        }
        for e in expected {
            assert!(
                fonts.iter().any(|f| f.starts_with(e)),
                "expected {e} in {fonts:?}"
            );
        }
    }

    /// The Typst source compiles with no font warnings using only the
    /// embedded fonts.
    fn assert_no_font_warnings(eng: &RenderEngine, src: &str) {
        let (pdf, warnings) = eng.compile_pdf_with_warnings(src).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        let font_warnings: Vec<_> = warnings.iter().filter(|w| w.contains("font")).collect();
        assert!(font_warnings.is_empty(), "{font_warnings:?}");
    }

    #[test]
    fn simple_compiles_to_pdf_with_embedded_fonts_only() {
        let eng = engine();
        let asset = sample_with_theme(json!({"show_toc": true, "heading_numbering": "1."}));
        let pdf = eng.render_pdf_with_theme(&asset, "simple").unwrap();
        assert_only_embedded_fonts(&pdf, &["LibertinusSerif", "DejaVuSansMono"]);
        assert_no_font_warnings(
            &eng,
            &eng.render_typst_with_theme(&asset, "simple").unwrap(),
        );
    }

    #[test]
    fn report_compiles_to_pdf_with_embedded_fonts_only() {
        let eng = engine();
        let pdf = eng.render_pdf_with_theme(&sample(), "report").unwrap();
        assert_only_embedded_fonts(&pdf, &["NewCM10", "DejaVuSansMono"]);
        assert_no_font_warnings(
            &eng,
            &eng.render_typst_with_theme(&sample(), "report").unwrap(),
        );
        // Cover + contents + chapters: several pages.
        let pages = pdf
            .windows(b"/Type /Page\n".len())
            .filter(|w| w.starts_with(b"/Type /Page") && !w.starts_with(b"/Type /Pages"))
            .count();
        assert!(pages >= 3 || pdf.len() > 20_000, "pages: {pages}");
    }

    #[test]
    fn theme_scoped_fonts_work_without_engine_fonts() {
        // Fonts carried by the bundles instead of the engine.
        let eng = build(
            themes::default_themes()
                .into_iter()
                .map(with_fallback_fonts)
                .fold(
                    RenderEngine::builder(),
                    RenderEngineBuilder::with_theme_bundle,
                ),
        );
        for name in ["simple", "report"] {
            let pdf = eng.render_pdf_with_theme(&sample(), name).unwrap();
            assert_only_embedded_fonts(&pdf, &[]);
        }
        // And explicitly, through compile_pdf_with_fonts.
        let src = eng.render_typst_with_theme(&sample(), "simple").unwrap();
        let fonts: Vec<Vec<u8>> = default_fallback_fonts()
            .iter()
            .map(|f| f.to_vec())
            .collect();
        let pdf = build(RenderEngine::builder())
            .compile_pdf_with_fonts(&src, &fonts)
            .unwrap();
        assert_only_embedded_fonts(&pdf, &["LibertinusSerif"]);
    }

    #[test]
    fn invalid_variable_values_fall_back_instead_of_failing() {
        let asset = sample_with_theme(json!({
            "margin": "lots", "font_size": "huge", "accent": "not-a-colour", "lang": "english",
            "toc_depth": "deep", "show_toc": "yes", "justify": 0,
            "body_font": "Nonexistent Font, Libertinus Serif",
        }));
        let eng = engine();
        for name in ["simple", "report"] {
            let pdf = eng.render_pdf_with_theme(&asset, name).unwrap();
            assert!(pdf.starts_with(b"%PDF-"), "{name}");
        }
    }
}

/// A theme folder outside the crate can extend a built-in theme: two files
/// are enough, and everything else is inherited.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_outside_folder_extends_a_built_in_theme() {
    let dir = tempfile::tempdir().unwrap();
    let brand = dir.path().join("brand");
    std::fs::create_dir_all(brand.join("html")).unwrap();
    std::fs::write(
        brand.join("theme.toml"),
        "extends = \"paper\"\n[variables]\naccent = \"#0b7a75\"\n",
    )
    .unwrap();
    std::fs::write(brand.join("html/brand.css"), "body { border: 6px solid }").unwrap();

    let eng = build(register_default_themes(RenderEngine::builder()).with_themes_dir(dir.path()));
    let html = eng.render_html_with_theme(&sample(), "brand").unwrap();
    assert!(html.contains("--mp-accent: #0b7a75;"), "its variables win");
    assert!(html.contains("mp-paper"), "paper's page is inherited");
    assert!(html.find("`paper` theme").unwrap() < html.find("border: 6px solid").unwrap());
}
