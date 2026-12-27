//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! Contract tests for standalone `SiteAsset`, `PostProcessPipeline`, `RenderEngine`,
//! disk template loading, `render_to_file`, error handling, and `RenderPlugin` dispatch.

use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use markplus_render::{
    ImagePathRewriter, PostProcessPipeline, RenderEngine, RenderError, SchemaVersion, SiteAsset,
    Target,
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::Arc;

const HTML_TMPL: &str = include_str!("../templates/default/article.html.jinja");
const TYP_TMPL: &str = include_str!("../templates/default/article.typ.jinja");

struct MockBadgeWidgetPlugin;

impl RenderPlugin for MockBadgeWidgetPlugin {
    fn name(&self) -> &str {
        "test_badge"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Widget
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        match cx.target() {
            Target::Html => cx.push_str("<span class=\"custom-badge\">"),
            Target::Typst => cx.push_str("#box[BADGE: "),
        }
        cx.render_inlines(node_children(node));
        match cx.target() {
            Target::Html => cx.push_str("</span>"),
            Target::Typst => cx.push_str("]"),
        }
    }
}

struct MockPanelDirectivePlugin;

impl RenderPlugin for MockPanelDirectivePlugin {
    fn name(&self) -> &str {
        "test_panel_dir"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        match cx.target() {
            Target::Html => {
                cx.push_str("<section class=\"custom-panel\">");
                cx.render_blocks(node_children(node));
                cx.push_str("</section>\n");
            }
            Target::Typst => cx.push_str("#block[PANEL]\n\n"),
        }
    }
}

struct MockDiagramFencedPlugin;

impl RenderPlugin for MockDiagramFencedPlugin {
    fn name(&self) -> &str {
        "test_diagram_fence"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Fenced
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        match cx.target() {
            Target::Html => {
                let raw = node.get("raw").and_then(Value::as_str).unwrap_or("");
                cx.push_str(&format!("<figure class=\"diagram\">{raw}</figure>\n"));
            }
            Target::Typst => cx.push_str("#figure[DIAGRAM]\n\n"),
        }
    }
}

#[test]
fn site_asset_v2_roundtrip_and_rejects_wrong_major() {
    let mut pdata = Map::new();
    pdata.insert("toc".into(), json!([]));
    let asset = SiteAsset::new(
        Some(json!({ "title": "Hello" })),
        vec![json!({ "t": "paragraph", "children": [{ "t": "text", "text": "Hi" }] })],
    )
    .with_plugin_data(pdata);

    let wire = asset.to_json_pretty().unwrap();
    let decoded = SiteAsset::from_json_str(&wire).unwrap();
    assert_eq!(decoded.schema, SchemaVersion { major: 2, minor: 0 });
    assert!(decoded.plugin_data.is_some());

    let v1_json = json!({
        "schema": { "major": 1, "minor": 2 },
        "ast": []
    });
    let err = SiteAsset::from_json_value(v1_json).unwrap_err();
    assert!(matches!(err, RenderError::InvalidContext(_)));
    assert!(err.to_string().contains("expected major version 2"));
}

#[test]
fn render_error_display_and_conversions() {
    let e_tpl = RenderError::TemplateRender("bad tmpl".into());
    let e_typ = RenderError::TypstCompile("bad typst".into());
    let e_io = RenderError::from(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"));
    let e_json = RenderError::from(serde_json::from_str::<Value>("{bad").unwrap_err());

    assert!(
        e_tpl
            .to_string()
            .contains("template render error: bad tmpl")
    );
    assert!(e_typ.to_string().contains("typst compile error: bad typst"));
    assert!(e_io.to_string().contains("io error:"));
    assert!(e_json.to_string().contains("invalid context:"));

    let mut env = minijinja::Environment::new();
    let jinja_err = env.add_template("x", "{{ unclosed").unwrap_err();
    assert!(matches!(
        RenderError::from(jinja_err),
        RenderError::TemplateRender(_)
    ));
}

#[test]
fn postprocess_rewrites_nested_images_and_respects_external_urls() {
    let mut asset = SiteAsset::new(
        None,
        vec![
            json!({ "t": "heading", "level": 1, "id": "top", "children": [{ "t": "text", "text": "Top" }] }),
            json!({
                "t": "paragraph",
                "children": [
                    { "t": "image", "src": "local.png", "title": "", "children": [] },
                    { "t": "image", "src": "https://cdn.example/a.png", "title": "", "children": [] },
                    { "t": "image", "src": "data:image/png;base64,AAA", "title": "", "children": [] }
                ]
            }),
            json!({
                "t": "table",
                "align": ["none"],
                "headers": [{ "t": "_cell", "children": [{ "t": "image", "src": "h.png", "title": "", "children": [] }] }],
                "rows": [[{ "t": "_cell", "children": [{ "t": "image", "src": "c.png", "title": "", "children": [] }] }]]
            }),
            json!({
                "t": "list",
                "ordered": false,
                "items": [{ "t": "list_item", "children": [{ "t": "image", "src": "l.png", "title": "", "children": [] }] }]
            }),
        ],
    );

    let pipeline = PostProcessPipeline::new().add_processor(ImagePathRewriter {
        prefix: "/assets/".into(),
    });
    pipeline.run(&mut asset).unwrap();
    let json_str = asset.to_json().unwrap();
    assert!(json_str.contains("\"/assets/local.png\""), "{json_str}");
    assert!(
        json_str.contains("\"https://cdn.example/a.png\""),
        "{json_str}"
    );
    assert!(
        json_str.contains("\"data:image/png;base64,AAA\""),
        "{json_str}"
    );
    assert!(json_str.contains("\"/assets/h.png\""), "{json_str}");
    assert!(json_str.contains("\"/assets/c.png\""), "{json_str}");
    assert!(json_str.contains("\"/assets/l.png\""), "{json_str}");
}

#[test]
fn engine_loads_templates_from_disk_and_writes_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("default");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("article.html.jinja"), HTML_TMPL).unwrap();
    std::fs::write(sub.join("article.typ.jinja"), TYP_TMPL).unwrap();

    let engine = RenderEngine::builder()
        .with_templates(dir.path())
        .build()
        .unwrap();

    let asset = SiteAsset::new(
        Some(json!({ "title": "Disk Test" })),
        vec![json!({ "t": "paragraph", "children": [{ "t": "text", "text": "Body" }] })],
    );

    let html_path = dir.path().join("out.html");
    let typ_path = dir.path().join("out.typ");
    let bad_path = dir.path().join("out.md");

    engine
        .render_to_file(&asset, "default/article.html.jinja", &html_path)
        .unwrap();
    engine
        .render_to_file(&asset, "default/article.typ.jinja", &typ_path)
        .unwrap();
    let err = engine
        .render_to_file(&asset, "default/article.html.jinja", &bad_path)
        .unwrap_err();
    assert!(matches!(err, RenderError::Io(_)));

    assert!(
        std::fs::read_to_string(html_path)
            .unwrap()
            .contains("Disk Test")
    );
    assert!(std::fs::read_to_string(typ_path).unwrap().contains("Body"));
}

#[test]
fn plugins_and_inline_fallback_edges_render_to_html_and_typst() {
    let eng = RenderEngine::builder()
        .with_plugin(Arc::new(MockBadgeWidgetPlugin))
        .with_plugin(Arc::new(MockPanelDirectivePlugin))
        .with_plugin(Arc::new(MockDiagramFencedPlugin))
        .build_with_templates(HashMap::new())
        .unwrap();
    let asset = SiteAsset::new(
        None,
        vec![
            json!({ "t": "heading", "level": 1, "id": "top", "children": [{ "t": "text", "text": "Top" }] }),
            json!({
                "t": "paragraph",
                "children": [
                    {
                        "t": "widget",
                        "name": "test_badge",
                        "attrs": {},
                        "children": [{ "t": "strong", "children": [{ "t": "text", "text": "NEW" }] }]
                    },
                    { "t": "text", "text": " " },
                    { "t": "link", "href": "#top", "children": [{ "t": "text", "text": "Top" }] },
                    { "t": "text", "text": " " },
                    { "t": "link", "href": "https://example.org", "children": [{ "t": "text", "text": "Org" }] },
                    { "t": "text", "text": " " },
                    { "t": "image", "src": "diagram.png", "id": "fig-1", "children": [{ "t": "text", "text": "Cap" }] },
                    { "t": "text", "text": " " },
                    { "t": "image", "src": "bare.png", "alt": "LegacyAlt" },
                    { "t": "text", "text": " " },
                    { "t": "del", "children": [{ "t": "text", "text": "old" }] },
                    { "t": "sup", "children": [{ "t": "text", "text": "2" }] },
                    { "t": "sub", "children": [{ "t": "text", "text": "0" }] },
                    { "t": "hard_break" },
                    { "t": "raw_html", "html": "<i>hi</i>" },
                    { "t": "unknown_inline", "text": "fallback<text>" }
                ]
            }),
            json!({
                "t": "directive",
                "name": "test_panel_dir",
                "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "Inner" }] }]
            }),
            json!({
                "t": "fenced",
                "name": "test_diagram_fence",
                "raw": "A->B"
            }),
            json!({
                "t": "raw_html",
                "html": "<div>block</div>"
            }),
            json!({ "t": "unknown_block", "text": "raw" }),
        ],
    );

    let html = eng.render_html_body(&asset).unwrap();
    let typ = eng.render_typst_body(&asset).unwrap();

    assert!(html.contains("<span class=\"custom-badge\"><strong>NEW</strong></span>"));
    assert!(html.contains("<section class=\"custom-panel\"><p>Inner</p>"));
    assert!(html.contains("<figure class=\"diagram\">A->B</figure>"));
    assert!(html.contains("<p>&lt;div&gt;block&lt;/div&gt;</p>"));
    assert!(html.contains("fallback&lt;text&gt;"));

    assert!(typ.contains("#box[BADGE: #strong[NEW]]"));
    assert!(typ.contains("#link(<top>)[Top]"));
    assert!(typ.contains("#link(\"https://example.org\")[Org]"));
    assert!(typ.contains("#image(\"diagram.png\", alt: \"Cap\")<fig-1>"));
    assert!(typ.contains("#image(\"bare.png\", alt: \"LegacyAlt\")"));
    assert!(typ.contains("#strike[old]#super[2]#sub[0]"));
    assert!(typ.contains("#block[PANEL]"));
    assert!(typ.contains("#figure[DIAGRAM]"));
}

#[cfg(feature = "pdf")]
#[test]
fn invalid_typst_source_returns_typst_compile_error() {
    let eng = RenderEngine::builder()
        .build_with_templates(HashMap::new())
        .unwrap();
    let err = eng.compile_pdf("= Unclosed #[bracket").unwrap_err();
    assert!(matches!(err, RenderError::TypstCompile(_)));
}

#[test]
fn image_sizes_reach_typst() {
    let eng = RenderEngine::builder()
        .build_with_templates(HashMap::new())
        .unwrap();
    for (attrs, want) in [
        (
            json!({ "width": 200 }),
            "#box(image(\"a.png\", width: 150pt))",
        ),
        (
            json!({ "width": "50%", "height": 9 }),
            "#box(image(\"a.png\", width: 50%))",
        ),
        (
            json!({ "width": 1200 }),
            "#box(image(\"a.png\", width: 100%))",
        ),
        (
            json!({ "height": "2cm" }),
            "#box(image(\"a.png\", height: 2cm))",
        ),
        (json!({ "width": "1pt)#x(" }), "#image(\"a.png\")"),
        (json!({ "width": -5 }), "#image(\"a.png\")"),
    ] {
        let asset = SiteAsset::new(
            None,
            vec![json!({ "t": "paragraph", "children": [
                { "t": "image", "src": "a.png", "attrs": attrs, "children": [] }
            ]})],
        );
        let typ = eng.render_typst_body(&asset).unwrap();
        assert_eq!(typ.trim(), want);
    }
}
