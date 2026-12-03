//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! Integration tests for AST `v2.0` Typst rendering & PDF compilation
//! (completely independent of `markplus_core`).

use markplus_render::{RenderEngine, SiteAsset};
use serde_json::{Value, json};
use std::collections::HashMap;

const TEMPLATE: &str = include_str!("../templates/default/article.typ.jinja");

fn engine() -> RenderEngine {
    RenderEngine::builder()
        .build_with_templates(HashMap::from([(
            "default/article.typ.jinja".into(),
            TEMPLATE.into(),
        )]))
        .expect("engine build failed")
}

fn render_typ(ast: Vec<Value>) -> String {
    let asset = SiteAsset::new(None, ast);
    engine()
        .render_typst_string(&asset, "default/article.typ.jinja")
        .expect("render failed")
}

fn render_typ_asset(meta: Option<Value>, ast: Vec<Value>) -> String {
    let asset = SiteAsset::new(meta, ast);
    engine()
        .render_typst_string(&asset, "default/article.typ.jinja")
        .expect("render failed")
}

#[test]
fn typst_headings_with_and_without_id() {
    let out = render_typ(vec![
        json!({ "t": "heading", "level": 1, "children": [{ "t": "text", "text": "My Title" }] }),
        json!({ "t": "heading", "level": 2, "id": "sub-id", "children": [{ "t": "text", "text": "Sub" }] }),
        json!({ "t": "heading", "level": 3, "children": [{ "t": "text", "text": "Deep" }] }),
    ]);
    assert!(out.contains("= My Title\n"), "{out}");
    assert!(out.contains("== Sub <sub-id>\n"), "{out}");
    assert!(out.contains("=== Deep\n"), "{out}");
}

#[test]
fn typst_paragraph_inline_and_safe_escaping() {
    let out = render_typ(vec![json!({
        "t": "paragraph",
        "children": [
            { "t": "text", "text": "Hello, Typst world. " },
            { "t": "strong", "children": [{ "t": "text", "text": "bold text" }] },
            { "t": "text", "text": " " },
            { "t": "em", "children": [{ "t": "text", "text": "italic text" }] },
            { "t": "text", "text": " Escaped #tag *x* $100 @u [b] ~ \\" },
            { "t": "text", "text": " " },
            { "t": "code_span", "text": "a `b` c" }
        ]
    })]);
    assert!(out.contains("Hello, Typst world."), "{out}");
    assert!(out.contains("#strong[bold text]"), "{out}");
    assert!(out.contains("#emph[italic text]"), "{out}");
    assert!(
        out.contains("\\#tag \\*x\\* \\$100 \\@u \\[b\\] \\~ \\\\"),
        "{out}"
    );
    assert!(out.contains("#raw(\"a `b` c\")"), "{out}");
}

#[test]
fn typst_fenced_block_and_dynamic_fence_for_inner_backticks() {
    let out = render_typ(vec![
        json!({ "t": "fenced", "name": "rust", "raw": "fn main() {}" }),
        json!({ "t": "fenced", "name": "md", "raw": "```\ncode\n```" }),
    ]);
    assert!(out.contains("```rust\nfn main() {}\n```"), "{out}");
    assert!(out.contains("````md\n```\ncode\n```\n````"), "{out}");
}

#[test]
fn typst_math_table_align_list_start_and_blockquote_kind() {
    let out = render_typ(vec![
        json!({ "t": "math_block", "src": "E = mc^2" }),
        json!({ "t": "paragraph", "children": [{ "t": "math_inline", "src": "x^2" }] }),
        json!({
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
        }),
        json!({
            "t": "list",
            "ordered": false,
            "items": [
                { "t": "list_item", "children": [{ "t": "text", "text": "item one" }] },
                { "t": "list_item", "children": [
                    { "t": "task_marker", "checked": true },
                    { "t": "text", "text": "done" }
                ] }
            ]
        }),
        json!({
            "t": "list",
            "ordered": true,
            "start": 5,
            "items": [
                { "t": "list_item", "children": [{ "t": "text", "text": "fifth" }] },
                { "t": "list_item", "children": [{ "t": "text", "text": "sixth" }] }
            ]
        }),
        json!({
            "t": "blockquote",
            "kind": "warning",
            "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "Careful!" }] }]
        }),
        json!({ "t": "hr" }),
    ]);
    assert!(out.contains("$ E = m c^2 $"), "{out}");
    assert!(out.contains("$x^2$"), "{out}");
    assert!(
        out.contains("table(\n  columns: 4,\n  align: (left, center, right, auto),"),
        "{out}"
    );
    assert!(out.contains("[#strong[A]],"), "{out}");
    assert!(out.contains("- item one"), "{out}");
    assert!(out.contains("#sym.ballot.check done"), "{out}");
    assert!(out.contains("5. fifth\n+ sixth"), "{out}");
    assert!(out.contains("*WARNING*"), "{out}");
    assert!(out.contains("#line("), "{out}");
}

#[test]
fn typst_inline_footnote_resolution_and_widget_image_deflist() {
    let out = render_typ(vec![
        json!({
            "t": "paragraph",
            "children": [
                { "t": "text", "text": "Claim" },
                { "t": "footnote_ref", "label": "src1" },
                { "t": "text", "text": " and again" },
                { "t": "footnote_ref", "label": "src1" },
                { "t": "text", "text": " plus missing" },
                { "t": "footnote_ref", "label": "missing" },
                { "t": "text", "text": " " },
                {
                    "t": "widget",
                    "name": "kbd",
                    "attrs": {},
                    "children": [{ "t": "text", "text": "Ctrl+S" }]
                }
            ]
        }),
        json!({
            "t": "definition_list",
            "items": [
                { "t": "_def_title", "children": [{ "t": "text", "text": "Term: A" }] },
                { "t": "_def_body", "children": [{ "t": "text", "text": "Body text" }] }
            ]
        }),
        json!({
            "t": "html_block",
            "html": "<!-- raw html comment should not break typst -->"
        }),
        json!({
            "t": "footnote_def",
            "label": "src1",
            "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "Primary source." }] }]
        }),
    ]);
    assert!(out.contains("#footnote[Primary source.]<mp-fn-1>"), "{out}");
    assert!(out.contains("#footnote(<mp-fn-1>)"), "{out}");
    assert!(out.contains("\\[^missing\\]"), "{out}");
    assert!(
        !out.contains("#footnote[<fn-"),
        "invalid fn label syntax: {out}"
    );
    assert!(out.contains("#box(") && out.contains("Ctrl+S"), "{out}");
    assert!(
        out.contains("#terms(\n  terms.item([Term: A], [Body text]),\n)"),
        "{out}"
    );
}

#[test]
fn typst_meta_document_header_is_escaped() {
    let out = render_typ_asset(
        Some(json!({
            "title": "My \"Quoted\" #Article",
            "author": "A. Writer",
            "date": "2026-11-29",
            "tags": ["rust", "c++"]
        })),
        vec![json!({ "t": "heading", "level": 1, "children": [{ "t": "text", "text": "Hello" }] })],
    );
    assert!(out.contains("#set document("), "{out}");
    assert!(out.contains("#set page("), "{out}");
    assert!(
        out.contains("title: \"My \\\"Quoted\\\" #Article\""),
        "{out}"
    );
    assert!(out.contains("\\#Article"), "{out}");
    assert!(out.contains("rust"), "{out}");
}

#[test]
fn typst_fixes_r1_r2_r8_and_r11_edge_cases() {
    let out = render_typ(vec![
        json!({
            "t": "list",
            "ordered": false,
            "items": [{
                "t": "list_item",
                "children": [
                    { "t": "text", "text": "a" },
                    { "t": "list", "ordered": false, "items": [{ "t": "list_item", "children": [{ "t": "text", "text": "b" }] }] }
                ]
            }]
        }),
        json!({
            "t": "paragraph",
            "children": [
                { "t": "text", "text": "foo" },
                { "t": "strong", "children": [{ "t": "text", "text": "bar" }] },
                { "t": "text", "text": "baz " },
                { "t": "link", "href": "", "children": [{ "t": "text", "text": "empty" }] },
                { "t": "text", "text": " " },
                { "t": "link", "href": "#nope", "children": [{ "t": "text", "text": "missing" }] },
                { "t": "text", "text": " " },
                { "t": "link", "href": "/url1", "children": [{ "t": "text", "text": "foo" }] },
                { "t": "text", "text": "(not a link) " },
                { "t": "image", "src": "https://example.com/pic.png", "children": [{ "t": "text", "text": "Remote" }] }
            ]
        }),
        json!({ "t": "paragraph", "children": [{ "t": "text", "text": "1. not list\n/ term: not term" }] }),
        json!({
            "t": "table",
            "align": ["none"],
            "headers": [{ "t": "_cell", "children": [] }],
            "rows": [[{ "t": "_cell", "children": [{ "t": "text", "text": "cell" }] }]]
        }),
    ]);

    assert!(out.contains("- a\n  - b"), "{out}");
    assert!(out.contains("foo#strong[bar]baz"), "{out}");
    assert!(!out.contains("#link(\"\")"), "{out}");
    assert!(!out.contains("#link(<nope>)"), "{out}");
    assert!(out.contains("[#link(\"/url1\")[foo]](not a link)"), "{out}");
    assert!(out.contains("[Image: Remote]"), "{out}");
    assert!(out.contains("1\\. not list\n\\/ term: not term"), "{out}");
    assert!(out.contains("table.header(\n    [],\n  )"), "{out}");
    assert!(
        out.contains("#show raw.where(block: true): it => block("),
        "{out}"
    );
}

#[cfg(feature = "pdf")]
#[test]
fn typst_compiles_escaped_v2_ast_to_real_pdf_bytes() {
    let eng = engine();
    let asset = SiteAsset::new(
        Some(json!({
            "title": "AST \"v2\" #Report",
            "author": "MarkPlus",
            "tags": ["pdf", "v2"]
        })),
        vec![
            json!({ "t": "heading", "level": 1, "id": "top", "children": [{ "t": "text", "text": "Overview" }] }),
            json!({
                "t": "paragraph",
                "children": [
                    { "t": "text", "text": "Chars: # * _ ` $ @ <tag> [x] ~ // end " },
                    { "t": "code_span", "text": "fn `test`" },
                    { "t": "footnote_ref", "label": "f1" }
                ]
            }),
            json!({
                "t": "table",
                "align": ["left", "right"],
                "headers": [
                    { "t": "_cell", "children": [{ "t": "text", "text": "K" }] },
                    { "t": "_cell", "children": [{ "t": "text", "text": "V" }] }
                ],
                "rows": [[
                    { "t": "_cell", "children": [{ "t": "text", "text": "A" }] },
                    { "t": "_cell", "children": [{ "t": "text", "text": "1" }] }
                ]]
            }),
            json!({
                "t": "definition_list",
                "items": [
                    { "t": "_def_title", "children": [{ "t": "text", "text": "Mode" }] },
                    { "t": "_def_body", "children": [{ "t": "text", "text": "Strict" }] }
                ]
            }),
            json!({
                "t": "blockquote",
                "kind": "tip",
                "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "Keep it light." }] }]
            }),
            json!({
                "t": "directive",
                "name": "callout",
                "attrs": { "title": "Notice" },
                "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "Body." }] }]
            }),
            json!({
                "t": "list",
                "ordered": true,
                "start": 3,
                "items": [
                    { "t": "list_item", "children": [
                        { "t": "task_marker", "checked": true },
                        { "t": "text", "text": "Verified" }
                    ] }
                ]
            }),
            json!({ "t": "footnote_def", "label": "f1", "children": [
                { "t": "paragraph", "children": [{ "t": "text", "text": "Compiled cleanly." }] }
            ] }),
        ],
    );
    let typ_src = eng
        .render_typst_string(&asset, "default/article.typ.jinja")
        .expect("typst render failed");
    let pdf = eng
        .compile_pdf(&typ_src)
        .expect("typst PDF compilation failed");
    assert!(pdf.starts_with(b"%PDF-"), "expected PDF header");
}

#[cfg(feature = "pdf")]
#[test]
fn typst_pdf_compiles_latex_math_placeholder_images_and_returns_warnings() {
    let eng = engine();
    let asset = SiteAsset::new(
        None,
        vec![
            json!({ "t": "math_block", "src": "\\sum_{k=1}^n a_k = \\frac{n(n+1)}{2}" }),
            json!({
                "t": "paragraph",
                "children": [
                    { "t": "math_inline", "src": "\\text{Hello $x^2$}" },
                    { "t": "text", "text": " " },
                    { "t": "math_inline", "src": "bad $ #panic(\"nope\")" },
                    { "t": "text", "text": " " },
                    { "t": "image", "src": "missing.png", "children": [{ "t": "text", "text": "P" }] },
                    { "t": "image", "src": "missing.jpg", "children": [{ "t": "text", "text": "J" }] },
                    { "t": "image", "src": "missing.gif", "children": [{ "t": "text", "text": "G" }] },
                    { "t": "image", "src": "missing.webp", "children": [{ "t": "text", "text": "W" }] },
                    { "t": "image", "src": "missing.svg", "children": [{ "t": "text", "text": "S" }] },
                    { "t": "image", "src": "/url", "children": [{ "t": "text", "text": "U" }] }
                ]
            }),
            json!({
                "t": "table",
                "align": ["none"],
                "headers": [{ "t": "_cell", "children": [] }],
                "rows": [[{ "t": "_cell", "children": [{ "t": "text", "text": "row" }] }]]
            }),
        ],
    );
    let typ_src = eng
        .render_typst_string(&asset, "default/article.typ.jinja")
        .expect("typst render failed");
    let (pdf, warnings) = eng
        .compile_pdf_with_warnings(&typ_src)
        .expect("typst PDF with placeholders & math failed");
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("missing image replaced with placeholder: missing.png")),
        "{warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("missing image replaced with placeholder: missing.svg")),
        "{warnings:?}"
    );
}
