//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! Integration tests for themes (TASK-RENDER-03): in-memory `ThemeBundle`s,
//! `--themes-dir` loading, variable merging, asset ordering, the built-in
//! `default` theme, and PDF compilation with fonts given as bytes.

use std::collections::HashMap;
use std::path::Path;

use markplus_render::theme::{merge_variables, page_assets};
use markplus_render::{
    Assets, RenderEngine, RenderError, SiteAsset, Target, ThemeBundle, ThemeManifest, ThemeSet,
};
use serde_json::{Map, Value, json};

fn doc(meta: Option<Value>) -> SiteAsset {
    SiteAsset::new(
        meta,
        vec![
            json!({ "t": "heading", "level": 1, "children": [{ "t": "text", "text": "Intro" }] }),
            json!({ "t": "paragraph", "children": [{ "t": "text", "text": "Hello theme" }] }),
        ],
    )
}

fn assets(css: &[&str], js: &[&str], preamble: &[&str]) -> Assets {
    let mut a = Assets::default();
    css.iter().for_each(|c| a.push_css(*c));
    js.iter().for_each(|j| a.push_js(*j));
    preamble.iter().for_each(|p| a.push_preamble(*p));
    a
}

/// A small theme with both sets, a partial and variables.
fn synthetic(name: &str, marker: &str) -> ThemeBundle {
    ThemeBundle::new(
        ThemeManifest::new(name)
            .with_variable("accent", "blue")
            .with_variable("title", "Untitled"),
    )
    .with_set(
        Target::Html,
        ThemeSet::new()
            .with_page(
                "<html data-accent=\"{{ theme.accent }}\">{% include \"nav.html.jinja\" %}\
                 {% for c in assets.css %}<style>{{ c | safe }}</style>{% endfor %}\
                 {% for j in assets.js %}<script>{{ j | safe }}</script>{% endfor %}\
                 <main>{{ body | safe }}</main></html>",
            )
            .with_template("nav.html.jinja", format!("<nav>{marker}</nav>"))
            .with_assets(assets(&[".synthetic{}"], &["console.log(1)"], &[])),
    )
    .with_set(
        Target::Typst,
        ThemeSet::new()
            .with_page(
                "// {{ theme.title | safe_typst_str }}\n\
                 {% for p in assets.preamble %}{{ p | safe }}\n{% endfor %}{{ body | safe }}",
            )
            .with_assets(assets(&[], &[], &["#set text(size: 12pt)"])),
    )
}

fn engine_with(bundles: Vec<ThemeBundle>) -> RenderEngine {
    bundles
        .into_iter()
        .fold(RenderEngine::builder(), |b, t| b.with_theme_bundle(t))
        .build_with_templates(HashMap::new())
        .expect("engine build")
}

fn first_font() -> Vec<u8> {
    typst_assets::fonts()
        .next()
        .expect("embedded font")
        .to_vec()
}

#[test]
fn synthetic_bundle_renders_html_and_typst() {
    let eng = engine_with(vec![synthetic("alpha", "A"), synthetic("beta", "B")]);
    let asset = doc(None);

    let html = eng.render_html_with_theme(&asset, "alpha").unwrap();
    assert!(
        html.starts_with("<html data-accent=\"blue\"><nav>A</nav>"),
        "{html}"
    );
    assert!(html.contains("<style>.synthetic{}</style>"), "{html}");
    assert!(html.contains("<script>console.log(1)</script>"), "{html}");
    assert!(html.contains("<p>Hello theme</p>"), "{html}");

    // Same partial name in another theme: namespaced, no collision.
    let html_b = eng.render_with_theme(&asset, Target::Html, "beta").unwrap();
    assert!(html_b.contains("<nav>B</nav>"), "{html_b}");

    let typ = eng.render_typst_with_theme(&asset, "alpha").unwrap();
    assert!(
        typ.starts_with("// Untitled\n#set text(size: 12pt)\n"),
        "{typ}"
    );
    assert!(typ.contains("= Intro"), "{typ}");

    assert_eq!(eng.themes().names(), ["alpha", "beta", "default"]);
    assert!(eng.themes().get("alpha").is_some());
    assert_eq!(eng.themes().list().count(), eng.themes().len());
}

#[test]
fn theme_templates_are_namespaced_in_the_environment() {
    let eng = engine_with(vec![synthetic("alpha", "A")]);
    let out = eng
        .render_page(&doc(None), Target::Html, "@alpha/html/nav.html.jinja")
        .unwrap();
    assert_eq!(out, "<nav>A</nav>");
    // The built-in default theme's page is reachable by its namespaced name.
    let page = eng
        .render_page(&doc(None), Target::Html, "@default/html/page.html.jinja")
        .unwrap();
    assert!(page.contains("<!DOCTYPE html>"));
}

#[test]
fn child_theme_extends_parent_page_and_assets() {
    let child = ThemeBundle::new(
        ThemeManifest::new("child")
            .with_extends("alpha")
            .with_variable("accent", "red"),
    )
    .with_set(
        Target::Html,
        ThemeSet::new()
            .with_template("nav.html.jinja", "<nav>child</nav>")
            .with_assets(assets(&[".child{}"], &[], &[])),
    );
    let eng = engine_with(vec![synthetic("alpha", "A"), child]);
    let html = eng.render_html_with_theme(&doc(None), "child").unwrap();
    assert!(
        html.starts_with("<html data-accent=\"red\"><nav>child</nav>"),
        "{html}"
    );
    let parent_css = html.find(".synthetic{}").unwrap();
    let child_css = html.find(".child{}").unwrap();
    assert!(parent_css < child_css, "{html}");
    // Typst set inherited wholesale from the parent.
    let typ = eng.render_typst_with_theme(&doc(None), "child").unwrap();
    assert!(typ.contains("#set text(size: 12pt)"), "{typ}");
}

#[test]
fn variables_merge_theme_then_document_then_engine() {
    let mut defaults = Map::new();
    defaults.insert("a".into(), json!("theme"));
    defaults.insert("b".into(), json!("theme"));
    defaults.insert("c".into(), json!("theme"));
    let meta = json!({ "theme": { "b": "doc", "c": "doc", "d": "doc" } });
    let mut overrides = Map::new();
    overrides.insert("c".into(), json!("engine"));
    let merged = merge_variables(&defaults, Some(&meta), &overrides);
    assert_eq!(
        Value::Object(merged),
        json!({ "a": "theme", "b": "doc", "c": "engine", "d": "doc" })
    );

    // A non-table `meta.theme` (e.g. a theme name) is ignored.
    let named = merge_variables(&defaults, Some(&json!({ "theme": "paper" })), &Map::new());
    assert_eq!(named, defaults);
    assert_eq!(merge_variables(&defaults, None, &Map::new()), defaults);

    // End to end through the engine.
    let eng = RenderEngine::builder()
        .with_theme_bundle(synthetic("alpha", "A"))
        .with_theme_variable("title", "From engine")
        .build_with_templates(HashMap::new())
        .unwrap();
    let asset = doc(Some(
        json!({ "theme": { "accent": "green", "title": "From doc" } }),
    ));
    let html = eng.render_html_with_theme(&asset, "alpha").unwrap();
    assert!(html.contains("data-accent=\"green\""), "{html}");
    let typ = eng.render_typst_with_theme(&asset, "alpha").unwrap();
    assert!(typ.starts_with("// From engine\n"), "{typ}");
}

#[test]
fn default_theme_css_variables_cannot_escape_their_declaration() {
    let eng = RenderEngine::builder()
        .build_with_templates(HashMap::new())
        .unwrap();
    let asset = doc(Some(json!({ "theme": {
        "accent": "red; } body { background: url(https://t.example/x) } :root {",
        "x;}y": "</style><script>alert(1)</script>",
        "font": "\"Liberation Serif\", serif",
    } })));
    let html = eng.render_html_with_theme(&asset, "default").unwrap();
    assert!(!html.contains("t.example"), "{html}");
    assert!(!html.contains("<script>alert(1)"), "{html}");
    assert!(html.contains("--mp-accent: initial;"), "{html}");
    assert!(html.contains("--mp-xy: initial;"), "{html}");
    assert!(
        html.contains("--mp-font: \"Liberation Serif\", serif;"),
        "{html}"
    );
}

#[test]
fn page_assets_put_theme_first_then_plugins_deduplicated() {
    let theme = assets(&["theme.css", "shared.css"], &["theme.js"], &["#let t = 1"]);
    let plugins = assets(
        &["plugin.css", "shared.css"],
        &["plugin.js"],
        &["#let p = 2"],
    );
    let merged = page_assets(&theme, &plugins);
    assert_eq!(merged.css, ["theme.css", "shared.css", "plugin.css"]);
    assert_eq!(merged.js, ["theme.js", "plugin.js"]);
    assert_eq!(merged.preamble, ["#let t = 1", "#let p = 2"]);
}

#[test]
fn default_theme_works_without_any_templates_dir() {
    let eng = RenderEngine::builder()
        .with_templates(Path::new("definitely/missing/templates"))
        .build()
        .unwrap();
    let asset = doc(Some(
        json!({ "title": "No Dir", "theme": { "lang": "de" } }),
    ));

    let html = eng.render_html_with_theme(&asset, "default").unwrap();
    assert!(html.contains("<html lang=\"de\">"), "{html}");
    assert!(html.contains("--mp-max-width: 780px;"), "{html}");
    assert!(html.contains("blockquote.note"), "{html}");
    assert!(html.contains("<h1>No Dir</h1>"), "{html}");

    let typ = eng.render_typst_with_theme(&asset, "default").unwrap();
    assert!(typ.contains("#mp-theme.insert(\"lang\", \"de\")"), "{typ}");
    assert!(typ.contains("#show raw.where(block: true)"), "{typ}");
    // Theme preamble comes after the page's own `#set` rules, before the body.
    assert!(typ.find("#set page(").unwrap() < typ.find("#show raw").unwrap());
    assert!(typ.find("#show raw").unwrap() < typ.find("= Intro").unwrap());
}

#[test]
fn legacy_template_names_keep_default_theme_styling() {
    let eng = RenderEngine::builder()
        .build_with_templates(HashMap::from([(
            "default/article.html.jinja".to_string(),
            include_str!("../templates/default/article.html.jinja").to_string(),
        )]))
        .unwrap();
    let html = eng
        .render_html(&doc(None), "default/article.html.jinja")
        .unwrap();
    assert!(html.contains("box-sizing: border-box"), "{html}");
    assert!(html.contains("<html lang=\"en\">"), "{html}");
}

#[test]
fn themes_load_from_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    let t = dir.path().join("paper");
    std::fs::create_dir_all(t.join("html/partials")).unwrap();
    std::fs::create_dir_all(t.join("typst/fonts")).unwrap();
    std::fs::write(
        t.join("theme.toml"),
        "description = \"Paper\"\nversion = \"1.0.0\"\nextends = \"default\"\n\n[variables]\naccent = \"#c00\"\n",
    )
    .unwrap();
    std::fs::write(
        t.join("html/page.html.jinja"),
        "{% include \"partials/head.html.jinja\" %}|{{ theme.accent }}|{{ theme.lang }}|\
         {{ assets.css | join(\",\") }}|{{ assets.js | join(\",\") }}",
    )
    .unwrap();
    std::fs::write(t.join("html/partials/head.html.jinja"), "HEAD").unwrap();
    std::fs::write(t.join("html/b.css"), "b{}").unwrap();
    std::fs::write(t.join("html/a.css"), "a{}").unwrap();
    std::fs::write(t.join("html/site.js"), "js()").unwrap();
    std::fs::write(t.join("html/README.txt"), "ignored").unwrap();
    std::fs::write(t.join("typst/extra.typ"), "#let paper-extra = 1").unwrap();
    std::fs::write(t.join("typst/fonts/Embedded.otf"), first_font()).unwrap();
    // Not a theme (no theme.toml): skipped.
    std::fs::create_dir_all(dir.path().join("not-a-theme")).unwrap();

    let eng = RenderEngine::builder()
        .with_themes_dir(dir.path())
        .build_with_templates(HashMap::new())
        .unwrap();
    let bundle = eng.themes().get("paper").expect("loaded by directory name");
    assert_eq!(bundle.manifest.description, "Paper");
    assert_eq!(bundle.typst.as_ref().unwrap().fonts.len(), 1);
    assert_eq!(eng.themes().names(), ["default", "paper"]);

    let html = eng.render_html_with_theme(&doc(None), "paper").unwrap();
    // Parent (default) css first, then the child's files in path order.
    let parts: Vec<&str> = html.split('|').collect();
    assert_eq!(parts[0], "HEAD");
    assert_eq!(parts[1], "#c00");
    assert_eq!(parts[2], "en", "inherited variable");
    assert!(parts[3].contains("box-sizing"), "{}", parts[3]);
    assert!(parts[3].ends_with(",a{},b{}"), "{}", parts[3]);
    assert_eq!(parts[4], "js()");

    // Typst page inherited from `default`, preamble = default's then paper's.
    let typ = eng.render_typst_with_theme(&doc(None), "paper").unwrap();
    assert!(typ.find("#show raw").unwrap() < typ.find("#let paper-extra").unwrap());

    // Rendering into files by extension.
    let out = dir.path().join("out.html");
    eng.render_to_file_with_theme(&doc(None), "paper", &out)
        .unwrap();
    assert!(std::fs::read_to_string(&out).unwrap().starts_with("HEAD|"));
    let out = dir.path().join("out.typ");
    eng.render_to_file_with_theme(&doc(None), "paper", &out)
        .unwrap();
    assert!(
        std::fs::read_to_string(&out)
            .unwrap()
            .contains("Hello theme")
    );
    let err = eng
        .render_to_file_with_theme(&doc(None), "paper", &dir.path().join("out.md"))
        .unwrap_err();
    assert!(matches!(err, RenderError::Io(_)));
}

#[test]
fn theme_errors_are_reported() {
    // Missing themes dir: reported by build.
    let err = RenderEngine::builder()
        .with_themes_dir("definitely/missing/themes")
        .build_with_templates(HashMap::new())
        .err()
        .unwrap();
    assert!(matches!(err, RenderError::Io(_)), "{err}");

    // Bad theme.toml.
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("bad")).unwrap();
    std::fs::write(dir.path().join("bad/theme.toml"), "name = [").unwrap();
    assert!(
        RenderEngine::builder()
            .with_themes_dir(dir.path())
            .build_with_templates(HashMap::new())
            .is_err()
    );

    // Unknown parent.
    let orphan = ThemeBundle::new(ThemeManifest::new("orphan").with_extends("ghost"))
        .with_set(Target::Html, ThemeSet::new().with_page("x"));
    let err = RenderEngine::builder()
        .with_theme_bundle(orphan)
        .build_with_templates(HashMap::new())
        .err()
        .unwrap();
    assert!(err.to_string().contains("ghost"), "{err}");

    // Template syntax error inside a theme.
    let broken = ThemeBundle::new(ThemeManifest::new("broken"))
        .with_set(Target::Html, ThemeSet::new().with_page("{% if %}"));
    let err = RenderEngine::builder()
        .with_theme_bundle(broken)
        .build_with_templates(HashMap::new())
        .err()
        .unwrap();
    assert!(err.to_string().contains("theme `broken`"), "{err}");

    // Unknown theme, and a theme with no set for the target.
    let html_only = ThemeBundle::new(ThemeManifest::new("html-only"))
        .with_set(Target::Html, ThemeSet::new().with_page("ok"));
    let eng = engine_with(vec![html_only]);
    assert!(eng.render_html_with_theme(&doc(None), "nope").is_err());
    let err = eng
        .render_typst_with_theme(&doc(None), "html-only")
        .unwrap_err();
    assert!(err.to_string().contains("no typst page template"), "{err}");
}

#[test]
fn replacing_the_default_theme_changes_legacy_context() {
    let custom = ThemeBundle::new(ThemeManifest::new("default").with_variable("lang", "fr"))
        .with_set(Target::Html, ThemeSet::new().with_page("{{ theme.lang }}"));
    let eng = RenderEngine::builder()
        .with_theme_bundle(custom)
        .build_with_templates(HashMap::from([(
            "plain.typ.jinja".to_string(),
            "{{ assets.preamble | length }}:{{ theme | length }}".to_string(),
        )]))
        .unwrap();
    assert_eq!(
        eng.render_html_with_theme(&doc(None), "default").unwrap(),
        "fr"
    );
    // No Typst set in the replacement default: legacy pages get empty theme data.
    let out = eng
        .render_typst_string(&doc(None), "plain.typ.jinja")
        .unwrap();
    assert_eq!(out, "0:0");
}

#[cfg(feature = "pdf")]
mod pdf {
    use super::*;

    /// A Typst theme that requires the embedded font family and forbids
    /// falling back to anything else.
    fn font_theme(font: Option<Vec<u8>>) -> ThemeBundle {
        let mut set = ThemeSet::new()
            .with_page(
                "{% for p in assets.preamble %}{{ p | safe }}\n{% endfor %}{{ body | safe }}",
            )
            .with_assets(assets(
                &[],
                &[],
                &["#set text(font: \"Libertinus Serif\", fallback: false)"],
            ));
        if let Some(bytes) = font {
            set = set.with_font(bytes);
        }
        ThemeBundle::new(ThemeManifest::new("fonted")).with_set(Target::Typst, set)
    }

    fn libertinus() -> Vec<u8> {
        typst_assets::fonts()
            .find(|f| f.windows(10).any(|w| w == b"Libertinus"))
            .expect("Libertinus Serif in typst-assets")
            .to_vec()
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn theme_fonts_compile_to_real_pdf_bytes() {
        let eng = engine_with(vec![font_theme(Some(libertinus()))]);
        let pdf = eng.render_pdf_with_theme(&doc(None), "fonted").unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(contains(&pdf, b"Libertinus"), "theme font embedded");

        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.pdf");
        eng.render_to_file_with_theme(&doc(None), "fonted", &out)
            .unwrap();
        assert!(std::fs::read(out).unwrap().starts_with(b"%PDF-"));
    }

    #[test]
    fn engine_and_explicit_fonts_compile_to_real_pdf_bytes() {
        let eng = RenderEngine::builder()
            .with_font_bytes(libertinus())
            .with_theme_bundle(font_theme(None))
            .build_with_templates(HashMap::new())
            .unwrap();
        let pdf = eng.render_pdf_with_theme(&doc(None), "fonted").unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(contains(&pdf, b"Libertinus"));

        let plain = engine_with(vec![]);
        let src = "#set text(font: \"Libertinus Serif\", fallback: false)\nHello";
        let pdf = plain.compile_pdf_with_fonts(src, &[libertinus()]).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(contains(&pdf, b"Libertinus"));
        // The default theme compiles with its system-font fallback.
        assert!(
            plain
                .render_pdf_with_theme(&doc(None), "default")
                .unwrap()
                .starts_with(b"%PDF-")
        );
    }

    const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><rect width=\"40\" height=\"20\" fill=\"#c0ffee\"/></svg>";

    fn placeholder_warnings(warnings: &[String]) -> usize {
        warnings
            .iter()
            .filter(|w| w.contains("missing image replaced with placeholder"))
            .count()
    }

    #[test]
    fn images_load_from_the_image_root_only() {
        use markplus_render::PdfOptions;

        let outer = tempfile::tempdir().unwrap();
        let root = outer.path().join("doc");
        std::fs::create_dir_all(root.join("img")).unwrap();
        std::fs::write(root.join("img/pic.svg"), SVG).unwrap();
        std::fs::write(root.join("my pic.svg"), SVG).unwrap();
        std::fs::write(root.join("notes.txt"), "secret").unwrap();
        std::fs::write(outer.path().join("outside.svg"), SVG).unwrap();

        let eng = engine_with(vec![]);
        let with_root = PdfOptions::default().with_image_root(&root);
        let src = "#image(\"img/pic.svg\")\n#image(\"my%20pic.svg\")";

        let (pdf, warnings) = eng.compile_pdf_with_options(src, &with_root).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert_eq!(placeholder_warnings(&warnings), 0, "{warnings:?}");

        // No root: placeholders, reported.
        let (pdf_none, warnings) = eng.compile_pdf_with_warnings(src).unwrap();
        assert_eq!(placeholder_warnings(&warnings), 2, "{warnings:?}");
        assert_ne!(pdf, pdf_none);

        // A missing root behaves like no root.
        let gone = PdfOptions::default().with_image_root(outer.path().join("nope"));
        let (_, warnings) = eng.compile_pdf_with_options(src, &gone).unwrap();
        assert_eq!(placeholder_warnings(&warnings), 2, "{warnings:?}");

        // Non-image files and paths outside the root are never read.
        let (_, warnings) = eng
            .compile_pdf_with_options("#image(\"notes.txt\", format: \"png\")", &with_root)
            .unwrap();
        assert_eq!(placeholder_warnings(&warnings), 1, "{warnings:?}");
        match eng.compile_pdf_with_options("#image(\"../outside.svg\")", &with_root) {
            Ok((_, warnings)) => assert_eq!(placeholder_warnings(&warnings), 1, "{warnings:?}"),
            Err(e) => assert!(e.to_string().contains("outside"), "{e}"),
        }

        // A base inside the root: paths resolve from the base, `..` reaches
        // the rest of the root but not beyond it.
        let book = root.join("book");
        std::fs::create_dir_all(&book).unwrap();
        std::fs::write(book.join("cover.svg"), SVG).unwrap();
        let based = with_root.clone().with_image_base(&book);
        let (_, warnings) = eng
            .compile_pdf_with_options("#image(\"cover.svg\")\n#image(\"../img/pic.svg\")", &based)
            .unwrap();
        assert_eq!(placeholder_warnings(&warnings), 0, "{warnings:?}");
        match eng.compile_pdf_with_options("#image(\"../../outside.svg\")", &based) {
            Ok((_, warnings)) => assert_eq!(placeholder_warnings(&warnings), 1, "{warnings:?}"),
            Err(e) => assert!(e.to_string().contains("outside"), "{e}"),
        }
        // A base outside the root falls back to the root.
        let stray = with_root.clone().with_image_base(outer.path());
        let (_, warnings) = eng.compile_pdf_with_options(src, &stray).unwrap();
        assert_eq!(placeholder_warnings(&warnings), 0, "{warnings:?}");

        // End to end: a Markdown image through a theme.
        let asset = SiteAsset::new(
            None,
            vec![json!({"t": "paragraph", "children": [
                {"t": "image", "src": "img/pic.svg", "children": [{"t": "text", "text": "pic"}]}
            ]})],
        );
        let (pdf, warnings) = eng
            .render_pdf_with_options(&asset, "default", &with_root)
            .unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert_eq!(placeholder_warnings(&warnings), 0, "{warnings:?}");
        let (_, warnings) = eng
            .render_pdf_with_options(&asset, "default", &PdfOptions::default())
            .unwrap();
        assert_eq!(placeholder_warnings(&warnings), 1, "{warnings:?}");
    }

    #[test]
    fn invalid_font_bytes_are_errors() {
        let err = RenderEngine::builder()
            .with_font_bytes(b"not a font".to_vec())
            .build_with_templates(HashMap::new())
            .err()
            .unwrap();
        assert!(err.to_string().contains("invalid font data"), "{err}");

        let err = RenderEngine::builder()
            .with_theme_bundle(font_theme(Some(vec![0; 16])))
            .build_with_templates(HashMap::new())
            .err()
            .unwrap();
        assert!(err.to_string().contains("invalid font data"), "{err}");

        let eng = engine_with(vec![]);
        assert!(
            eng.compile_pdf_with_fonts("Hello", &[vec![1, 2, 3]])
                .is_err()
        );
    }
}
