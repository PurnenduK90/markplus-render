//    Copyright [2026] [Purnendu Kumar]
//
//    Licensed under the Apache License, Version 2.0 (the "License");
//    you may not use this file except in compliance with the License.
//    You may obtain a copy of the License at
//
//        http://www.apache.org/licenses/LICENSE-2.0
//
//    Unless required by applicable law or agreed to in writing, software
//    distributed under the License is distributed on an "AS IS" BASIS,
//    WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//    See the License for the specific language governing permissions and
//    limitations under the License.

use serde_json::Value;

pub mod attrs;
pub mod blockquote;
pub mod definition_list;
pub mod directive;
pub mod fenced;
pub mod footnote;
pub mod heading;
pub mod hr;
pub mod html;
pub mod inline;
pub mod list;
pub mod math;
pub mod paragraph;
pub mod table;

pub trait RenderBlock {
    fn render_html(node: &Value, out: &mut String);
    fn render_typst(node: &Value, out: &mut String);
    fn render_markdown(node: &Value, out: &mut String);
}

/// Returns `true` if `t` identifies an AST `v2.0` block-level node type.
pub fn is_block_type(t: &str) -> bool {
    matches!(
        t,
        "heading"
            | "paragraph"
            | "fenced"
            | "math_block"
            | "blockquote"
            | "list"
            | "table"
            | "definition_list"
            | "hr"
            | "html_block"
            | "footnote_def"
            | "directive"
    )
}

/// Render a full AST `v2.0` block array to HTML with document-scoped unique heading and footnote IDs.
pub fn render_html_document(ast: &[Value], out: &mut String) {
    footnote::with_html_document_scope(ast, || {
        for node in ast {
            render_html_node(node, out);
        }
    });
}

/// Render a full AST `v2.0` block array to Typst with inline `#footnote[...]` and label resolution.
pub fn render_typst_document(ast: &[Value], out: &mut String) {
    footnote::with_typst_footnotes(ast, || {
        for node in ast {
            render_typst_node(node, out);
        }
    });
}

/// Render a full AST `v2.0` block array to Markdown.
pub fn render_markdown_document(ast: &[Value], out: &mut String) {
    for node in ast {
        render_markdown_node(node, out);
    }
}

/// Dispatches an AST node to the appropriate HTML block renderer.
pub fn render_html_node(node: &Value, out: &mut String) {
    let t = node.get("t").and_then(|v| v.as_str()).unwrap_or("");
    match t {
        "heading" => heading::HeadingRenderer::render_html(node, out),
        "paragraph" => paragraph::ParagraphRenderer::render_html(node, out),
        "fenced" => fenced::FencedRenderer::render_html(node, out),
        "math_block" => math::MathBlockRenderer::render_html(node, out),
        "blockquote" => blockquote::BlockquoteRenderer::render_html(node, out),
        "list" => list::ListRenderer::render_html(node, out),
        "table" => table::TableRenderer::render_html(node, out),
        "definition_list" => definition_list::DefinitionListRenderer::render_html(node, out),
        "hr" => hr::HrRenderer::render_html(node, out),
        "html_block" | "raw_html" => html::HtmlBlockRenderer::render_html(node, out),
        "footnote_def" => footnote::FootnoteDefRenderer::render_html(node, out),
        "directive" => directive::DirectiveRenderer::render_html(node, out),
        _ => {}
    }
}

/// Dispatches an AST node to the appropriate Typst block renderer.
pub fn render_typst_node(node: &Value, out: &mut String) {
    let t = node.get("t").and_then(|v| v.as_str()).unwrap_or("");
    match t {
        "heading" => heading::HeadingRenderer::render_typst(node, out),
        "paragraph" => paragraph::ParagraphRenderer::render_typst(node, out),
        "fenced" => fenced::FencedRenderer::render_typst(node, out),
        "math_block" => math::MathBlockRenderer::render_typst(node, out),
        "blockquote" => blockquote::BlockquoteRenderer::render_typst(node, out),
        "list" => list::ListRenderer::render_typst(node, out),
        "table" => table::TableRenderer::render_typst(node, out),
        "definition_list" => definition_list::DefinitionListRenderer::render_typst(node, out),
        "hr" => hr::HrRenderer::render_typst(node, out),
        "html_block" | "raw_html" => html::HtmlBlockRenderer::render_typst(node, out),
        "footnote_def" => footnote::FootnoteDefRenderer::render_typst(node, out),
        "directive" => directive::DirectiveRenderer::render_typst(node, out),
        _ => {}
    }
}

/// Dispatches an AST node to the appropriate Markdown block renderer.
pub fn render_markdown_node(node: &Value, out: &mut String) {
    let t = node.get("t").and_then(|v| v.as_str()).unwrap_or("");
    match t {
        "heading" => heading::HeadingRenderer::render_markdown(node, out),
        "paragraph" => paragraph::ParagraphRenderer::render_markdown(node, out),
        "fenced" => fenced::FencedRenderer::render_markdown(node, out),
        "math_block" => math::MathBlockRenderer::render_markdown(node, out),
        "blockquote" => blockquote::BlockquoteRenderer::render_markdown(node, out),
        "list" => list::ListRenderer::render_markdown(node, out),
        "table" => table::TableRenderer::render_markdown(node, out),
        "definition_list" => definition_list::DefinitionListRenderer::render_markdown(node, out),
        "hr" => hr::HrRenderer::render_markdown(node, out),
        "html_block" | "raw_html" => html::HtmlBlockRenderer::render_markdown(node, out),
        "footnote_def" => footnote::FootnoteDefRenderer::render_markdown(node, out),
        "directive" => directive::DirectiveRenderer::render_markdown(node, out),
        _ => {}
    }
}
