//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! Per-engine `RenderPlugin` registry: dispatch per node kind and target,
//! fallback to the built-in renderers, nested rendering through `RenderCx`,
//! and asset collection into `RenderedBody` and the page template.

use markplus_render::plugin::{NodeKind, PluginRegistry, RenderCx, RenderPlugin, node_children};
use markplus_render::{Assets, RenderEngine, RenderEngineBuilder, SiteAsset, Target};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

/// Directive `panel`: both targets; renders its children through `cx`.
struct Panel;

impl RenderPlugin for Panel {
    fn name(&self) -> &str {
        "panel"
    }
    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }
    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        match cx.target() {
            Target::Html => {
                cx.push_str("<section class=\"panel\">\n");
                cx.render_blocks(node_children(node));
                cx.push_str("</section>\n");
            }
            Target::Typst => {
                cx.push_str("#panel[\n");
                cx.render_blocks(node_children(node));
                cx.push_str("]\n\n");
            }
        }
    }
    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        match target {
            Target::Html => a.push_css(".panel{}"),
            Target::Typst => a.push_preamble("#let panel(body) = block(body)"),
        }
        a
    }
}

/// Widget `badge`: HTML only, so Typst falls back to the built-in widget box.
struct Badge;

impl RenderPlugin for Badge {
    fn name(&self) -> &str {
        "badge"
    }
    fn kind(&self) -> NodeKind {
        NodeKind::Widget
    }
    fn supports(&self, target: Target) -> bool {
        target == Target::Html
    }
    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let inner = cx.render_inlines_to_string(node_children(node));
        write!(cx, "<b class=\"badge\">{inner}</b>").unwrap();
    }
    fn assets(&self, target: Target) -> Assets {
        let mut a = Assets::default();
        if target == Target::Html {
            a.push_css(".badge{}");
            a.push_js("badge()");
        }
        // Never reached for Typst (unsupported), proving assets follow use.
        a.push_preamble("#let badge = none");
        a
    }
}

/// Fenced `chart`: both targets, node-dependent assets via `cx.assets_mut()`.
struct Chart;

impl RenderPlugin for Chart {
    fn name(&self) -> &str {
        "chart"
    }
    fn kind(&self) -> NodeKind {
        NodeKind::Fenced
    }
    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let raw = node.get("raw").and_then(Value::as_str).unwrap_or("");
        if cx.target() == Target::Html {
            cx.assets_mut().push_js("chart()");
        }
        // Same markup for both targets, written straight into the buffer.
        cx.out().push_str(&format!("<chart>{raw}</chart>\n"));
    }
}

fn engine(plugins: Vec<Arc<dyn RenderPlugin>>) -> RenderEngine {
    RenderEngine::builder()
        .with_plugins(plugins)
        .build_with_templates(HashMap::new())
        .unwrap()
}

fn all_plugins() -> Vec<Arc<dyn RenderPlugin>> {
    vec![Arc::new(Panel), Arc::new(Badge), Arc::new(Chart)]
}

fn para(children: Value) -> Value {
    json!({ "t": "paragraph", "children": children })
}

fn text(s: &str) -> Value {
    json!({ "t": "text", "text": s })
}

fn panel(children: Value) -> Value {
    json!({ "t": "directive", "name": "panel", "children": children })
}

fn badge(s: &str) -> Value {
    json!({ "t": "widget", "name": "badge", "children": [text(s)] })
}

fn doc(ast: Vec<Value>) -> SiteAsset {
    SiteAsset::new(None, ast)
}

#[test]
fn directive_widget_and_fenced_dispatch_in_html() {
    let eng = engine(all_plugins());
    let asset = doc(vec![
        panel(json!([para(json!([text("In "), badge("new")]))])),
        json!({ "t": "fenced", "name": "chart", "raw": "a,b" }),
    ]);
    let out = eng.render_body(&asset, Target::Html).unwrap();
    assert_eq!(
        out.body,
        "<section class=\"panel\">\n<p>In <b class=\"badge\">new</b></p>\n</section>\n<chart>a,b</chart>\n"
    );
    assert_eq!(out.assets.css, [".panel{}", ".badge{}"]);
    assert_eq!(out.assets.js, ["badge()", "chart()"]);
    assert!(
        out.assets
            .preamble
            .contains(&"#let badge = none".to_string())
    );
}

#[test]
fn typst_dispatch_and_fallback_for_unsupported_target() {
    let eng = engine(all_plugins());
    let asset = doc(vec![
        panel(json!([para(json!([text("In "), badge("new")]))])),
        json!({ "t": "fenced", "name": "chart", "raw": "a,b" }),
    ]);
    let out = eng.render_body(&asset, Target::Typst).unwrap();
    assert_eq!(
        out.body,
        "#panel[\nIn #box(fill: luma(240), inset: 2pt, radius: 2pt)[new]\n\n]\n\n<chart>a,b</chart>\n"
    );
    // Badge fell back to the built-in renderer, so none of its assets apply.
    assert_eq!(out.assets.preamble, ["#let panel(body) = block(body)"]);
    assert!(out.assets.css.is_empty());
    assert!(out.assets.js.is_empty());
}

#[test]
fn engines_are_isolated() {
    let a = engine(all_plugins());
    let b = engine(Vec::new());
    let asset = doc(vec![panel(json!([para(json!([text("x")]))]))]);

    let html_a = a.render_body(&asset, Target::Html).unwrap();
    let html_b = b.render_body(&asset, Target::Html).unwrap();
    assert!(html_a.body.starts_with("<section class=\"panel\">"));
    assert!(
        html_b.body.contains("mp-directive-panel"),
        "{}",
        html_b.body
    );
    assert!(html_b.assets.is_empty());

    assert_eq!(a.plugins().len(), 3);
    assert!(a.plugins().contains(NodeKind::Directive, "panel"));
    assert!(b.plugins().is_empty());
    assert!(!b.plugins().contains(NodeKind::Directive, "panel"));

    // The free document functions never see any engine's plugins.
    let mut free = String::new();
    markplus_render::blocks::render_html_document(&asset.ast, &mut free);
    assert_eq!(free, html_b.body);
}

#[test]
fn lookup_is_by_kind_and_name() {
    // `panel` is a directive plugin: a widget or fenced node named `panel`
    // keeps the built-in renderer.
    let eng = engine(all_plugins());
    let asset = doc(vec![
        para(json!([{ "t": "widget", "name": "panel", "children": [text("w")] }])),
        json!({ "t": "fenced", "name": "panel", "raw": "f" }),
        json!({ "t": "directive", "name": "badge", "children": [] }),
    ]);
    let html = eng.render_html_body(&asset).unwrap();
    assert!(html.contains("<span class=\"mp-widget mp-widget-panel\">w</span>"));
    assert!(html.contains("<code class=\"language-panel\">f\n</code>"));
    assert!(html.contains("mp-directive-badge"));
    assert!(!html.contains("panel\">\n<section"));
}

#[test]
fn nested_plugin_directives_dispatch_and_collect_assets_once() {
    let eng = engine(all_plugins());
    let asset = doc(vec![
        panel(json!([panel(json!([para(json!([badge("deep")]))]))])),
        panel(json!([])),
    ]);
    let out = eng.render_body(&asset, Target::Html).unwrap();
    assert_eq!(
        out.body,
        "<section class=\"panel\">\n<section class=\"panel\">\n<p><b class=\"badge\">deep</b></p>\n</section>\n</section>\n<section class=\"panel\">\n</section>\n"
    );
    assert_eq!(out.assets.css, [".panel{}", ".badge{}"]);
    assert_eq!(out.assets.js, ["badge()"]);
}

#[test]
fn headings_and_footnotes_inside_plugin_bodies_keep_document_scope() {
    let eng = engine(all_plugins());
    let heading = json!({ "t": "heading", "level": 2, "children": [text("Intro")] });
    let asset = doc(vec![
        heading.clone(),
        panel(json!([
            heading,
            para(json!([text("See"), { "t": "footnote_ref", "label": "n" }])),
        ])),
        json!({ "t": "footnote_def", "label": "n", "children": [para(json!([text("Note.")]))] }),
    ]);

    let html = eng.render_html_body(&asset).unwrap();
    assert!(html.contains("<h2 id=\"intro\">Intro</h2>"), "{html}");
    assert!(html.contains("<h2 id=\"intro-1\">Intro</h2>"), "{html}");
    assert!(
        html.contains("<sup><a href=\"#fn-n\" id=\"fnref-n\">[n]</a></sup>"),
        "{html}"
    );
    assert!(html.contains("id=\"fn-n\""), "{html}");

    let typ = eng.render_typst_body(&asset).unwrap();
    assert!(typ.contains("See#footnote[Note.]<mp-fn-1>"), "{typ}");
    assert_eq!(typ.matches("Note.").count(), 1, "{typ}");
}

#[test]
fn assets_only_for_plugins_used() {
    let eng = engine(all_plugins());
    let plain = doc(vec![para(json!([text("plain")]))]);
    assert!(
        eng.render_body(&plain, Target::Html)
            .unwrap()
            .assets
            .is_empty()
    );
    assert!(
        eng.render_body(&plain, Target::Typst)
            .unwrap()
            .assets
            .is_empty()
    );

    let only_badge = doc(vec![para(json!([badge("a"), badge("b")]))]);
    let out = eng.render_body(&only_badge, Target::Html).unwrap();
    assert_eq!(out.assets.css, [".badge{}"]);
    assert_eq!(out.assets.js, ["badge()"]);
}

#[test]
fn assets_reach_the_page_template() {
    let mut templates = HashMap::new();
    templates.insert(
        "page.txt".to_string(),
        "{% for c in assets.css %}<style>{{ c }}</style>\n{% endfor %}\
         {% for j in assets.js %}<script>{{ j }}</script>\n{% endfor %}\
         {% for p in assets.preamble %}{{ p }}\n{% endfor %}{{ body }}"
            .to_string(),
    );
    let eng = RenderEngineBuilder::new()
        .with_plugin(Arc::new(Panel))
        .with_plugin(Arc::new(Badge))
        .build_with_templates(templates)
        .unwrap();
    let asset = doc(vec![panel(json!([para(json!([badge("x")]))]))]);

    // The template-name API uses the built-in `default` theme, whose assets
    // come first; the plugins' assets follow, in first-use order.
    let html = eng.render_page(&asset, Target::Html, "page.txt").unwrap();
    assert!(
        html.starts_with("<style>/* MarkPlus default theme"),
        "{html}"
    );
    assert!(
        html.contains(
            "</style>\n<style>.panel{}</style>\n<style>.badge{}</style>\n\
             <script>badge()</script>\n#let badge = none\n<section class=\"panel\">"
        ),
        "{html}"
    );

    let typ = eng.render_page(&asset, Target::Typst, "page.txt").unwrap();
    let plugin_preamble = typ.find("#let panel(body) = block(body)\n#panel[\n");
    assert!(plugin_preamble.is_some_and(|i| i > 0), "{typ}");
}

#[test]
fn registering_again_replaces_and_registries_clone_independently() {
    struct Loud;
    impl RenderPlugin for Loud {
        fn name(&self) -> &str {
            "panel"
        }
        fn kind(&self) -> NodeKind {
            NodeKind::Directive
        }
        fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
            let inner = cx.render_blocks_to_string(node_children(node));
            cx.push_str(&inner.to_uppercase());
        }
    }

    let mut reg = PluginRegistry::new();
    assert!(reg.register(Arc::new(Panel)).is_none());
    let before = reg.clone();
    assert!(reg.register(Arc::new(Loud)).is_some());
    assert_eq!(reg.len(), 1);
    assert_eq!(before.len(), 1);
    assert_eq!(reg.iter().count(), 1);
    assert!(format!("{reg:?}").contains("directive:panel"));

    let eng = engine(vec![Arc::new(Panel), Arc::new(Loud)]);
    let asset = doc(vec![panel(json!([para(json!([text("hi")]))]))]);
    assert_eq!(eng.render_html_body(&asset).unwrap(), "<P>HI</P>\n");
    // `Loud` has no assets, and the replaced `Panel` contributes none.
    assert!(
        eng.render_body(&asset, Target::Html)
            .unwrap()
            .assets
            .is_empty()
    );
}

#[test]
fn render_cx_inline_helpers_in_typst() {
    struct Shout;
    impl RenderPlugin for Shout {
        fn name(&self) -> &str {
            "shout"
        }
        fn kind(&self) -> NodeKind {
            NodeKind::Widget
        }
        fn supports(&self, target: Target) -> bool {
            target == Target::Typst
        }
        fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
            cx.push_str("#upper[");
            cx.render_inlines(node_children(node));
            cx.push_str("]");
        }
    }

    let eng = engine(vec![Arc::new(Shout)]);
    let asset = doc(vec![para(json!([
        { "t": "widget", "name": "shout", "children": [{ "t": "strong", "children": [text("a")] }] }
    ]))]);
    assert_eq!(
        eng.render_typst_body(&asset).unwrap(),
        "#upper[#strong[a]]\n\n"
    );
    // HTML is unsupported: built-in widget span.
    assert!(
        eng.render_html_body(&asset)
            .unwrap()
            .contains("mp-widget-shout")
    );
}

#[test]
fn themed_page_lists_theme_assets_before_plugin_assets() {
    use markplus_render::theme::{ThemeBundle, ThemeManifest, ThemeSet};

    let mut theme_css = Assets::default();
    theme_css.push_css(".theme{}");
    let html = ThemeSet::new()
        .with_page("{% for c in assets.css %}[{{ c }}]{% endfor %}{{ body | safe }}")
        .with_assets(theme_css);
    let bundle = ThemeBundle::new(ThemeManifest::new("t")).with_set(Target::Html, html);
    let engine = RenderEngine::builder()
        .with_plugins(all_plugins())
        .with_theme_bundle(bundle)
        .build_with_templates(HashMap::new())
        .unwrap();

    let page = engine
        .render_html_with_theme(&doc(vec![panel(json!([para(json!([text("x")]))]))]), "t")
        .unwrap();
    assert!(page.starts_with("[.theme{}][.panel{}]"), "{page}");
    assert!(page.contains("<section class=\"panel\">"));
}
