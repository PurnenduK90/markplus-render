//    Copyright [2026] [Purnendu Kumar]
//    Apache-2.0 License

//! Integration tests for AST `v2.0` canonical Markdown emission
//! (completely independent of `markplus_core`).

use markplus_render::{RenderEngine, SiteAsset};
use serde_json::{Value, json};

fn render_md(ast: Vec<Value>) -> String {
    let eng = RenderEngine::builder()
        .build_with_templates(Default::default())
        .unwrap();
    let asset = SiteAsset::new(None, ast);
    eng.render_markdown(&asset).unwrap()
}

#[test]
fn markdown_headings_attrs_and_inline_nodes() {
    let out = render_md(vec![
        json!({
            "t": "heading",
            "level": 2,
            "id": "h-id",
            "classes": ["sub"],
            "attrs": { "toc": true },
            "children": [{ "t": "text", "text": "Heading" }]
        }),
        json!({
            "t": "paragraph",
            "children": [
                { "t": "strong", "children": [{ "t": "text", "text": "bold" }] },
                { "t": "text", "text": " " },
                { "t": "em", "children": [{ "t": "text", "text": "italic" }] },
                { "t": "text", "text": " " },
                { "t": "del", "children": [{ "t": "text", "text": "old" }] },
                { "t": "text", "text": " " },
                { "t": "code_span", "text": "a`b" },
                { "t": "text", "text": " " },
                { "t": "code", "text": "`edge`" },
                { "t": "text", "text": " x" },
                { "t": "sup", "children": [{ "t": "text", "text": "2" }] },
                { "t": "text", "text": " y" },
                { "t": "sub", "children": [{ "t": "text", "text": "0" }] },
                { "t": "text", "text": " " },
                {
                    "t": "link",
                    "href": "https://example.com",
                    "title": "Docs",
                    "id": "lnk",
                    "classes": ["btn"],
                    "attrs": { "rel": "noopener" },
                    "children": [{ "t": "text", "text": "Go" }]
                },
                { "t": "text", "text": " " },
                {
                    "t": "link",
                    "href": "/plain",
                    "children": [{ "t": "text", "text": "Plain" }]
                },
                { "t": "text", "text": " " },
                {
                    "t": "image",
                    "src": "img.png",
                    "title": "Logo",
                    "classes": ["small"],
                    "children": [{ "t": "text", "text": "Alt Text" }]
                },
                { "t": "text", "text": " " },
                {
                    "t": "image",
                    "src": "bare.png",
                    "alt": "Legacy Alt"
                },
                { "t": "text", "text": " " },
                { "t": "math_inline", "src": "x^2" },
                { "t": "text", "text": " " },
                { "t": "footnote_ref", "label": "1" },
                { "t": "hard_break" },
                { "t": "raw_html", "html": "<kbd>K</kbd>" },
                { "t": "text", "text": " " },
                {
                    "t": "widget",
                    "name": "tooltip",
                    "attrs": {
                        "text": "Hello world",
                        "tags": ["a", "b c"],
                        "flag": false,
                        "count": 3
                    },
                    "children": [{ "t": "strong", "children": [{ "t": "text", "text": "Term" }] }]
                },
                { "t": "text", "text": " " },
                { "t": "widget", "name": "", "text": "Legacy" }
            ]
        }),
    ]);
    assert!(out.contains("## Heading {#h-id .sub toc=true}"), "{out}");
    assert!(
        out.contains("**bold** *italic* ~~old~~ ``a`b`` `` `edge` ``"),
        "{out}"
    );
    assert!(out.contains("x^2^ y~0~"), "{out}");
    assert!(
        out.contains("[Go](https://example.com \"Docs\"){#lnk .btn rel=noopener}"),
        "{out}"
    );
    assert!(out.contains("[Plain](/plain)"), "{out}");
    assert!(
        out.contains("![Alt Text](img.png \"Logo\"){.small}"),
        "{out}"
    );
    assert!(out.contains("![Legacy Alt](bare.png)"), "{out}");
    assert!(out.contains("$x^2$ [^1]  \n<kbd>K</kbd>"), "{out}");
    assert!(
        out.contains(
            ":[**Term**]{tooltip count=3 flag=false tags=[a,\"b c\"] text=\"Hello world\"}"
        ),
        "{out}"
    );
    assert!(out.contains(":[Legacy]{widget}"), "{out}");
}

#[test]
fn markdown_fenced_blockquote_kind_table_align_and_lists() {
    let out = render_md(vec![
        json!({
            "t": "fenced",
            "name": "rust",
            "id": "sn1",
            "attrs": { "linenos": true, "title": "123", "empty": "", "quoted": "a \"b\"" },
            "raw": "fn main() {}\n```\neof"
        }),
        json!({
            "t": "blockquote",
            "kind": "note",
            "children": [
                { "t": "paragraph", "children": [{ "t": "text", "text": "Quote 1" }] },
                { "t": "paragraph", "children": [{ "t": "text", "text": "Quote 2" }] }
            ]
        }),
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
                { "t": "_cell", "children": [{ "t": "text", "text": "1|2" }] },
                { "t": "_cell", "children": [{ "t": "text", "text": "x" }] },
                { "t": "_cell", "children": [{ "t": "text", "text": "y" }] },
                { "t": "_cell", "children": [{ "t": "text", "text": "z" }] }
            ]]
        }),
        json!({
            "t": "list",
            "ordered": true,
            "start": 5,
            "items": [
                { "t": "list_item", "children": [
                    { "t": "task_marker", "checked": true },
                    { "t": "text", "text": "Fifth" }
                ] },
                { "t": "list_item", "children": [
                    { "t": "task_marker", "checked": false },
                    { "t": "text", "text": "Sixth" }
                ] }
            ]
        }),
        json!({
            "t": "list",
            "ordered": false,
            "items": [
                { "t": "list_item", "children": [{ "t": "text", "text": "Bullet" }] }
            ]
        }),
        json!({
            "t": "definition_list",
            "items": [
                { "t": "_def_title", "children": [{ "t": "text", "text": "Term" }] },
                { "t": "_def_body", "children": [{ "t": "text", "text": "Definition" }] }
            ]
        }),
        json!({
            "t": "directive",
            "name": "note",
            "id": "d1",
            "classes": ["box"],
            "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "hello" }] }]
        }),
        json!({
            "t": "math_block",
            "src": "a + b = c"
        }),
        json!({
            "t": "html_block",
            "html": "<!-- raw comment -->"
        }),
        json!({
            "t": "footnote_def",
            "label": "1",
            "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "note text" }] }]
        }),
        json!({ "t": "hr" }),
    ]);
    assert!(
        out.contains("````rust {#sn1 empty=\"\" linenos=true quoted=\"a \\\"b\\\"\" title=\"123\"}\nfn main() {}\n```\neof\n````"),
        "{out}"
    );
    assert!(out.contains("> [!NOTE]\n> Quote 1\n>\n> Quote 2"), "{out}");
    assert!(out.contains("|:---|:---:|---:|---|"), "{out}");
    assert!(out.contains("| 1\\|2 |"), "{out}");
    assert!(out.contains("5. [x] Fifth\n6. [ ] Sixth"), "{out}");
    assert!(out.contains("- Bullet"), "{out}");
    assert!(out.contains("Term\n: Definition"), "{out}");
    assert!(out.contains(":::note {#d1 .box}\nhello\n:::"), "{out}");
    assert!(out.contains("$$\na + b = c\n$$"), "{out}");
    assert!(out.contains("<!-- raw comment -->"), "{out}");
    assert!(out.contains("[^1]: note text"), "{out}");
    assert!(out.contains("---"), "{out}");
}

#[test]
fn markdown_roundtrip_escaping_and_nested_tight_lists() {
    let out = render_md(vec![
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
                { "t": "text", "text": "*not em* &#35; [not link] <not-tag>" }
            ]
        }),
        json!({ "t": "paragraph", "children": [{ "t": "text", "text": "# Not heading" }] }),
        json!({ "t": "paragraph", "children": [{ "t": "text", "text": "1. Not ordered" }] }),
        json!({ "t": "paragraph", "children": [{ "t": "text", "text": ": Not def" }] }),
        json!({
            "t": "paragraph",
            "children": [
                { "t": "link", "href": "/my url (v2)", "title": "A \"q\" T", "children": [{ "t": "text", "text": "L" }] }
            ]
        }),
    ]);

    assert!(out.contains("- a\n  - b"), "{out}");
    assert!(out.contains("\\*not em\\*"), "{out}");
    assert!(out.contains("\\&#35;"), "{out}");
    assert!(out.contains("\\[not link\\] \\<not-tag>"), "{out}");
    assert!(out.contains("\\# Not heading"), "{out}");
    assert!(out.contains("1\\. Not ordered"), "{out}");
    assert!(out.contains("\\: Not def"), "{out}");
    assert!(
        out.contains("[L](</my url (v2)> \"A \\\"q\\\" T\")"),
        "{out}"
    );
}
