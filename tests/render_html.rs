//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! Integration tests for AST `v2.0` HTML rendering (independent of `markplus_core`).

use markplus_render::{RenderEngine, SiteAsset, Target};
use serde_json::{Value, json};
use std::collections::HashMap;

const TEMPLATE: &str = include_str!("../templates/default/article.html.jinja");

fn engine() -> RenderEngine {
    RenderEngine::builder()
        .build_with_templates(HashMap::from([(
            "default/article.html.jinja".into(),
            TEMPLATE.into(),
        )]))
        .expect("engine build failed")
}

fn render_ast(ast: Vec<Value>) -> String {
    let asset = SiteAsset::new(None, ast);
    engine()
        .render_html(&asset, "default/article.html.jinja")
        .expect("render failed")
}

fn render_asset(meta: Option<Value>, ast: Vec<Value>) -> String {
    let asset = SiteAsset::new(meta, ast);
    engine()
        .render_html(&asset, "default/article.html.jinja")
        .expect("render failed")
}

// ---------------------------------------------------------------------------
// Heading tests (including AST v2.0 id / classes / attrs)
// ---------------------------------------------------------------------------

#[test]
fn html_h1_heading_and_fallback_slug() {
    let out = render_ast(vec![json!({
        "t": "heading",
        "level": 1,
        "children": [{ "t": "text", "text": "My Title" }]
    })]);
    assert!(out.contains("<h1 id=\"my-title\">My Title</h1>"), "{out}");
}

#[test]
fn html_heading_explicit_id_classes_attrs() {
    let out = render_ast(vec![json!({
        "t": "heading",
        "level": 2,
        "id": "custom-id",
        "classes": ["lead", "featured"],
        "attrs": { "data-section": "intro", "hidden": true, "ignored": false, "custom-key": "drop" },
        "children": [{ "t": "text", "text": "Sub-section" }]
    })]);
    assert!(
        out.contains("<h2 id=\"custom-id\" class=\"lead featured\" data-section=\"intro\" hidden>Sub-section</h2>"),
        "{out}"
    );
    assert!(!out.contains("custom-key"), "{out}");
}

// ---------------------------------------------------------------------------
// Paragraph & Inline AST v2.0 nodes
// ---------------------------------------------------------------------------

#[test]
fn html_paragraph_inline_formatting_and_code_span() {
    let out = render_ast(vec![json!({
        "t": "paragraph",
        "children": [
            { "t": "strong", "children": [{ "t": "text", "text": "bold" }] },
            { "t": "text", "text": " " },
            { "t": "em", "children": [{ "t": "text", "text": "italic" }] },
            { "t": "text", "text": " " },
            { "t": "del", "children": [{ "t": "text", "text": "old" }] },
            { "t": "text", "text": " x" },
            { "t": "sup", "children": [{ "t": "text", "text": "2" }] },
            { "t": "text", "text": " H" },
            { "t": "sub", "children": [{ "t": "text", "text": "2" }] },
            { "t": "text", "text": "O " },
            { "t": "code_span", "text": "let x = 1;" },
            { "t": "hard_break" },
            { "t": "raw_html", "html": "<span class=\"raw\">ok</span>" }
        ]
    })]);
    assert!(out.contains("<strong>bold</strong>"), "{out}");
    assert!(out.contains("<em>italic</em>"), "{out}");
    assert!(out.contains("<del>old</del>"), "{out}");
    assert!(out.contains("<sup>2</sup>"), "{out}");
    assert!(out.contains("<sub>2</sub>"), "{out}");
    assert!(out.contains("<code>let x = 1;</code>"), "{out}");
    assert!(!out.contains("<span class=\"raw\">"), "{out}");
}

#[test]
fn html_in_documents_is_shown_as_text() {
    // The page template has markup of its own, so look only inside the article.
    fn article(page: &str) -> &str {
        let start = page.find("<article").expect("article");
        let body = start + page[start..].find('>').expect("tag end") + 1;
        &page[body..page.rfind("</article>").expect("article end")]
    }
    let cases = [
        "<script>alert(1)</script>",
        "<ScRiPt src=//evil.example/x.js>",
        "<img src=x onerror=alert(1)>",
        "<svg/onload=alert(1)>",
        "<iframe src=\"javascript:alert(1)\"></iframe>",
        "<a href=\"javascript:alert(1)\">",
        "<!-- a --><script>alert(1)</script><!-- b -->",
        "<!-- unclosed <script>",
        "<style>body{display:none}</style>",
        "<b>",
    ];
    for html in cases {
        for (label, out) in [
            (
                "block",
                render_ast(vec![json!({ "t": "html_block", "html": html })]),
            ),
            (
                "inline",
                render_ast(vec![json!({ "t": "paragraph", "children": [
                    { "t": "raw_html", "html": html }
                ] })]),
            ),
        ] {
            let rest = article(&out).replace("<p>", "").replace("</p>", "");
            assert!(!rest.contains('<'), "{label} {html}: {out}");
            assert!(rest.contains("&lt;"), "{label} {html}: {out}");
        }
    }
    let out = render_ast(vec![
        json!({ "t": "html_block", "html": "<!-- note -->\n" }),
    ]);
    assert_eq!(article(&out).trim(), "");
}

#[test]
fn html_link_and_image_children_title_and_attrs() {
    let out = render_ast(vec![json!({
        "t": "paragraph",
        "children": [
            {
                "t": "link",
                "href": "https://example.com?q=a\"b",
                "title": "Docs",
                "id": "ext",
                "classes": ["btn"],
                "attrs": { "target": "_blank", "rel": "noopener" },
                "children": [{ "t": "text", "text": "Example" }]
            },
            { "t": "text", "text": " " },
            {
                "t": "image",
                "src": "pic.png",
                "title": "Diagram",
                "id": "fig1",
                "classes": ["hero"],
                "attrs": { "width": 480, "loading": "lazy" },
                "children": [
                    { "t": "text", "text": "System " },
                    { "t": "strong", "children": [{ "t": "text", "text": "Overview" }] }
                ]
            }
        ]
    })]);
    assert!(
        out.contains("<a href=\"https://example.com?q=a%22b\" title=\"Docs\" id=\"ext\" class=\"btn\" rel=\"noopener\" target=\"_blank\">Example</a>"),
        "{out}"
    );
    assert!(
        out.contains("<img src=\"pic.png\" alt=\"System Overview\" title=\"Diagram\" id=\"fig1\" class=\"hero\" loading=\"lazy\" width=\"480\">"),
        "{out}"
    );
}

#[test]
fn html_widget_children_and_semantic_hooks() {
    let out = render_ast(vec![json!({
        "t": "paragraph",
        "children": [
            {
                "t": "widget",
                "name": "tooltip",
                "id": "tip-1",
                "classes": ["term"],
                "attrs": { "text": "Hover help", "delay": 200 },
                "children": [{ "t": "strong", "children": [{ "t": "text", "text": "LO" }] }]
            }
        ]
    })]);
    assert!(
        out.contains("<span id=\"tip-1\" class=\"mp-widget mp-widget-tooltip term\" data-delay=\"200\" data-text=\"Hover help\"><strong>LO</strong></span>"),
        "{out}"
    );
}

// ---------------------------------------------------------------------------
// Fenced & Directive blocks (semantic DOM hooks)
// ---------------------------------------------------------------------------

#[test]
fn html_fenced_block_with_attrs_and_escaping() {
    let out = render_ast(vec![
        json!({
            "t": "fenced",
            "name": "rust",
            "id": "ex-1",
            "classes": ["linenos"],
            "attrs": { "highlight": ["1", "3"] },
            "raw": "fn main() {}"
        }),
        json!({
            "t": "fenced",
            "name": "html",
            "raw": "<div>hello</div>"
        }),
        json!({
            "t": "fenced",
            "name": "c++",
            "raw": ""
        }),
        json!({
            "t": "fenced",
            "name": "föö",
            "raw": "x"
        }),
    ]);
    assert!(
        out.contains("<pre id=\"ex-1\" class=\"linenos\" data-highlight=\"1 3\"><code class=\"language-rust\">fn main() {}\n</code></pre>"),
        "{out}"
    );
    assert!(
        out.contains(
            "<pre><code class=\"language-html\">&lt;div&gt;hello&lt;/div&gt;\n</code></pre>"
        ),
        "{out}"
    );
    assert!(
        out.contains("<pre><code class=\"language-c++\"></code></pre>"),
        "{out}"
    );
    assert!(
        out.contains("<pre><code class=\"language-föö\">x\n</code></pre>"),
        "{out}"
    );
}

#[test]
fn html_directive_semantic_hooks_and_children() {
    let out = render_ast(vec![json!({
        "t": "directive",
        "name": "callout",
        "id": "note-1",
        "classes": ["warn"],
        "attrs": { "kind": "warning", "title": "Be Careful" },
        "children": [
            { "t": "paragraph", "children": [{ "t": "text", "text": "Stay safe." }] }
        ]
    })]);
    assert!(
        out.contains("<div id=\"note-1\" class=\"mp-directive mp-directive-callout warn\" data-kind=\"warning\" data-title=\"Be Careful\">"),
        "{out}"
    );
    assert!(
        out.contains("<div class=\"mp-directive-header\">Be Careful</div>"),
        "{out}"
    );
    assert!(
        out.contains("<div class=\"mp-directive-body\">\n<p>Stay safe.</p>\n</div>"),
        "{out}"
    );
}

// ---------------------------------------------------------------------------
// Table (including align), Math, Blockquote, List, DefinitionList, HtmlBlock, Footnotes
// ---------------------------------------------------------------------------

#[test]
fn html_table_has_headers_and_column_align() {
    let out = render_ast(vec![json!({
        "t": "table",
        "align": ["left", "center", "right", "none"],
        "headers": [
            { "t": "_cell", "children": [{ "t": "text", "text": "A" }] },
            { "t": "_cell", "children": [{ "t": "text", "text": "B" }] },
            { "t": "_cell", "children": [{ "t": "text", "text": "C" }] },
            { "t": "_cell", "children": [{ "t": "text", "text": "D" }] }
        ],
        "rows": [[
            { "t": "_cell", "children": [{ "t": "text", "text": "1" }] },
            { "t": "_cell", "children": [{ "t": "text", "text": "2" }] },
            { "t": "_cell", "children": [{ "t": "text", "text": "3" }] },
            { "t": "_cell", "children": [{ "t": "text", "text": "4" }] }
        ]]
    })]);
    assert!(
        out.contains("<th style=\"text-align: left\">A</th>"),
        "{out}"
    );
    assert!(
        out.contains("<th style=\"text-align: center\">B</th>"),
        "{out}"
    );
    assert!(
        out.contains("<td style=\"text-align: right\">3</td>"),
        "{out}"
    );
    assert!(out.contains("<td>4</td>"), "{out}");
}

#[test]
fn html_math_falls_back_to_its_source_and_brings_its_styles() {
    let engine = RenderEngine::builder()
        .build_with_templates(Default::default())
        .unwrap();
    let body = |src: &str| {
        let asset = SiteAsset::new(None, vec![json!({ "t": "math_block", "src": src })]);
        engine.render_body(&asset, Target::Html).unwrap()
    };
    let known = body("x");
    assert_eq!(known.assets.css.len(), 1);
    let unknown = body(r"\nosuchcommand <b>");
    assert!(
        unknown.body.contains(r"$$\nosuchcommand &lt;b&gt;$$"),
        "{}",
        unknown.body
    );
    assert!(unknown.assets.css.is_empty());
}

#[test]
fn html_math_and_blockquote_and_hr() {
    let out = render_ast(vec![
        json!({ "t": "math_block", "src": "E = mc^2" }),
        json!({ "t": "paragraph", "children": [{ "t": "math_inline", "src": "x^2" }] }),
        json!({ "t": "blockquote", "kind": "note", "children": [
            { "t": "paragraph", "children": [{ "t": "text", "text": "Alert body." }] }
        ] }),
        json!({ "t": "hr" }),
    ]);
    assert!(out.contains("math-block"), "{out}");
    assert!(
        out.contains("<p class=\"math-block\" data-math=\"E = mc^2\"><math display=\"block\">"),
        "{out}"
    );
    assert!(
        out.contains("data-math=\"x^2\"><math display=\"inline\"><msup><mi>x</mi><mn>2</mn></msup></math></span>"),
        "{out}"
    );
    assert!(out.contains("math-inline"), "{out}");
    assert!(out.contains("<blockquote class=\"note\">"), "{out}");
    assert!(out.contains("<hr>"), "{out}");
}

#[test]
fn html_lists_tasks_definition_list_html_block_and_footnotes() {
    let out = render_ast(vec![
        json!({
            "t": "list",
            "ordered": false,
            "items": [
                { "t": "list_item", "children": [
                    { "t": "task_marker", "checked": true },
                    { "t": "text", "text": "Done task" }
                ] },
                { "t": "list_item", "children": [
                    { "t": "task_marker", "checked": false },
                    { "t": "text", "text": "Open task" }
                ] }
            ]
        }),
        json!({
            "t": "list",
            "ordered": true,
            "start": 5,
            "items": [
                { "t": "list_item", "children": [{ "t": "text", "text": "Fifth" }] }
            ]
        }),
        json!({
            "t": "definition_list",
            "items": [
                { "t": "_def_title", "children": [{ "t": "text", "text": "AST" }] },
                { "t": "_def_body", "children": [{ "t": "text", "text": "Abstract Syntax Tree" }] }
            ]
        }),
        json!({ "t": "html_block", "html": "<section><p>Custom</p></section>" }),
        json!({ "t": "paragraph", "children": [
            { "t": "text", "text": "Ref" },
            { "t": "footnote_ref", "label": "n1" }
        ] }),
        json!({ "t": "footnote_def", "label": "n1", "children": [
            { "t": "paragraph", "children": [{ "t": "text", "text": "Note text" }] }
        ] }),
    ]);
    assert!(out.contains("<li class=\"task-list-item\"><input"), "{out}");
    assert!(out.contains("checked> Done task"), "{out}");
    assert!(out.contains("disabled> Open task"), "{out}");
    assert!(out.contains("<ol start=\"5\">"), "{out}");
    assert!(
        out.contains("<dl>\n<dt>AST</dt>\n<dd>Abstract Syntax Tree</dd>\n</dl>"),
        "{out}"
    );
    assert!(out.contains("&lt;section&gt;"), "{out}");
    assert!(out.contains("href=\"#fn-n1\""), "{out}");
    assert!(out.contains("id=\"fn-n1\""), "{out}");
}

// ---------------------------------------------------------------------------
// Meta / TOC / R5 Security / R7 Deduplication tests
// ---------------------------------------------------------------------------

#[test]
fn html_meta_and_toc_with_explicit_id() {
    let out = render_asset(
        Some(json!({
            "title": "Test <Doc>",
            "date": "2026-11-29",
            "tags": ["rust", "wasm"]
        })),
        vec![
            json!({ "t": "heading", "level": 1, "id": "sec-a", "children": [{ "t": "text", "text": "A" }] }),
            json!({ "t": "heading", "level": 2, "children": [{ "t": "text", "text": "B" }] }),
        ],
    );
    assert!(out.contains("Test &lt;Doc&gt;"), "{out}");
    assert!(out.contains("November 29, 2026"), "{out}");
    assert!(out.contains("rust"), "{out}");
    assert!(out.contains("wasm"), "{out}");
    assert!(out.contains("class=\"toc\""), "{out}");
    assert!(out.contains("href=\"#sec-a\""), "{out}");
}

#[test]
fn html_safety_blocks_dangerous_urls_and_strips_unsafe_attributes() {
    let out = render_ast(vec![
        json!({
            "t": "heading",
            "level": 2,
            "attrs": { "onclick": "alert(1)", "style": "color:red", "aria-label": "Sec", "data-k": "ok" },
            "children": [{ "t": "text", "text": "Head" }]
        }),
        json!({
            "t": "paragraph",
            "children": [
                {
                    "t": "link",
                    "href": "javascript:alert(1)",
                    "attrs": { "onmouseover": "evil()", "hreflang": "en" },
                    "children": [{ "t": "text", "text": "BadJS" }]
                },
                { "t": "text", "text": " " },
                {
                    "t": "link",
                    "href": "vbscript:msgbox(1)",
                    "children": [{ "t": "text", "text": "BadVBS" }]
                },
                { "t": "text", "text": " " },
                {
                    "t": "image",
                    "src": "data:text/html,<script>alert(1)</script>",
                    "attrs": { "onerror": "alert(2)", "srcdoc": "<p>x</p>", "width": 100 },
                    "children": [{ "t": "text", "text": "BadData" }]
                },
                { "t": "text", "text": " " },
                {
                    "t": "image",
                    "src": "data:image/png;base64,iVBOR",
                    "children": [{ "t": "text", "text": "GoodData" }]
                }
            ]
        }),
    ]);
    assert!(
        out.contains("<h2 id=\"head\" aria-label=\"Sec\" data-k=\"ok\">Head</h2>"),
        "{out}"
    );
    assert!(
        out.contains("<a href=\"\" hreflang=\"en\">BadJS</a>"),
        "{out}"
    );
    assert!(out.contains("<a href=\"\">BadVBS</a>"), "{out}");
    assert!(
        out.contains("<img src=\"\" alt=\"BadData\" width=\"100\">"),
        "{out}"
    );
    assert!(
        out.contains("<img src=\"data:image/png;base64,iVBOR\" alt=\"GoodData\">"),
        "{out}"
    );
    assert!(!out.contains("javascript:"), "{out}");
    assert!(!out.contains("vbscript:"), "{out}");
    assert!(!out.contains("data:text/html"), "{out}");
    assert!(!out.contains("onclick"), "{out}");
    assert!(!out.contains("onmouseover"), "{out}");
    assert!(!out.contains("onerror"), "{out}");
    assert!(!out.contains("srcdoc"), "{out}");
    assert!(!out.contains("color:red"), "{out}");
}

#[test]
fn html_deduplicates_heading_and_colliding_footnote_ids() {
    let out = render_ast(vec![
        json!({ "t": "heading", "level": 1, "children": [{ "t": "text", "text": "Foo" }] }),
        json!({ "t": "heading", "level": 1, "children": [{ "t": "text", "text": "Foo" }] }),
        json!({ "t": "heading", "level": 1, "id": "foo-1", "children": [{ "t": "text", "text": "Explicit" }] }),
        json!({ "t": "heading", "level": 1, "children": [{ "t": "text", "text": "Foo" }] }),
        json!({
            "t": "paragraph",
            "children": [
                { "t": "text", "text": "One" },
                { "t": "footnote_ref", "label": "a b" },
                { "t": "text", "text": "Two" },
                { "t": "footnote_ref", "label": "a-b" },
                { "t": "text", "text": "Three" },
                { "t": "footnote_ref", "label": "a b" }
            ]
        }),
        json!({
            "t": "footnote_def",
            "label": "a b",
            "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "First def." }] }]
        }),
        json!({
            "t": "footnote_def",
            "label": "a-b",
            "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "Second def." }] }]
        }),
    ]);
    assert!(out.contains("<h1 id=\"foo\">Foo</h1>"), "{out}");
    assert!(out.contains("<h1 id=\"foo-1\">Foo</h1>"), "{out}");
    assert!(out.contains("<h1 id=\"foo-1-1\">Explicit</h1>"), "{out}");
    assert!(out.contains("<h1 id=\"foo-2\">Foo</h1>"), "{out}");
    assert!(out.contains("href=\"#foo\""), "{out}");
    assert!(out.contains("href=\"#foo-1\""), "{out}");
    assert!(out.contains("href=\"#foo-1-1\""), "{out}");
    assert!(out.contains("href=\"#foo-2\""), "{out}");

    assert!(out.contains("id=\"fnref-a-b\""), "{out}");
    assert!(out.contains("id=\"fnref-a-b-1\""), "{out}");
    assert!(out.contains("id=\"fnref-a-b-2\""), "{out}");
    assert!(out.contains("id=\"fn-a-b\""), "{out}");
    assert!(out.contains("id=\"fn-a-b-1\""), "{out}");
}
