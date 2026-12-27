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

use crate::plugin::{PluginRegistry, RenderState};
use crate::target::Target;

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
mod latex;
pub mod list;
pub mod math;
mod mathml;
pub mod paragraph;
pub mod table;
mod typst_math;

/// A built-in renderer for one block node type, one method per target.
///
/// `st` carries the engine's plugins and the assets collected so far, so
/// nested nodes (plugin nodes among them) dispatch through the same registry.
pub(crate) trait RenderBlock {
    fn render_html(node: &Value, st: &mut RenderState, out: &mut String);
    fn render_typst(node: &Value, st: &mut RenderState, out: &mut String);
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

/// Render a full AST `v2.0` block array to HTML with document-scoped unique
/// heading and footnote IDs, using only the built-in renderers (no plugins).
///
/// Use [`RenderEngine::render_body`](crate::RenderEngine::render_body) to
/// render with an engine's plugins and collect their assets.
pub fn render_html_document(ast: &[Value], out: &mut String) {
    let mut st = RenderState::new(PluginRegistry::default(), Target::Html);
    render_document(ast, &mut st, out);
}

/// Render a full AST `v2.0` block array to Typst with inline `#footnote[...]`
/// and label resolution, using only the built-in renderers (no plugins).
pub fn render_typst_document(ast: &[Value], out: &mut String) {
    let mut st = RenderState::new(PluginRegistry::default(), Target::Typst);
    render_document(ast, &mut st, out);
}

/// Render a full document for `st`'s target inside a fresh document scope
/// (unique HTML heading/footnote IDs, Typst footnotes and labels).
pub(crate) fn render_document(ast: &[Value], st: &mut RenderState, out: &mut String) {
    match st.target() {
        Target::Html => footnote::with_html_document_scope(ast, || {
            for node in ast {
                render_html_node(node, st, out);
            }
        }),
        Target::Typst => footnote::with_typst_footnotes(ast, || {
            for node in ast {
                render_typst_node(node, st, out);
            }
        }),
    }
}

/// Render block nodes for `st`'s target, inside the current document scope.
pub(crate) fn render_nodes(nodes: &[Value], st: &mut RenderState, out: &mut String) {
    for node in nodes {
        match st.target() {
            Target::Html => render_html_node(node, st, out),
            Target::Typst => render_typst_node(node, st, out),
        }
    }
}

/// Render inline nodes for `st`'s target, inside the current document scope.
pub(crate) fn render_inline_nodes(nodes: &[Value], st: &mut RenderState, out: &mut String) {
    match st.target() {
        Target::Html => inline::render_html_inline(nodes, st, out),
        Target::Typst => inline::render_typst_inline(nodes, st, out),
    }
}

/// Dispatches an AST node to the appropriate HTML block renderer.
pub(crate) fn render_html_node(node: &Value, st: &mut RenderState, out: &mut String) {
    let t = node.get("t").and_then(|v| v.as_str()).unwrap_or("");
    match t {
        "heading" => heading::HeadingRenderer::render_html(node, st, out),
        "paragraph" => paragraph::ParagraphRenderer::render_html(node, st, out),
        "fenced" => fenced::FencedRenderer::render_html(node, st, out),
        "math_block" => math::MathBlockRenderer::render_html(node, st, out),
        "blockquote" => blockquote::BlockquoteRenderer::render_html(node, st, out),
        "list" => list::ListRenderer::render_html(node, st, out),
        "table" => table::TableRenderer::render_html(node, st, out),
        "definition_list" => definition_list::DefinitionListRenderer::render_html(node, st, out),
        "hr" => hr::HrRenderer::render_html(node, st, out),
        "html_block" | "raw_html" => html::HtmlBlockRenderer::render_html(node, st, out),
        "footnote_def" => footnote::FootnoteDefRenderer::render_html(node, st, out),
        "directive" => directive::DirectiveRenderer::render_html(node, st, out),
        _ => {}
    }
}

/// Dispatches an AST node to the appropriate Typst block renderer.
pub(crate) fn render_typst_node(node: &Value, st: &mut RenderState, out: &mut String) {
    let t = node.get("t").and_then(|v| v.as_str()).unwrap_or("");
    match t {
        "heading" => heading::HeadingRenderer::render_typst(node, st, out),
        "paragraph" => paragraph::ParagraphRenderer::render_typst(node, st, out),
        "fenced" => fenced::FencedRenderer::render_typst(node, st, out),
        "math_block" => math::MathBlockRenderer::render_typst(node, st, out),
        "blockquote" => blockquote::BlockquoteRenderer::render_typst(node, st, out),
        "list" => list::ListRenderer::render_typst(node, st, out),
        "table" => table::TableRenderer::render_typst(node, st, out),
        "definition_list" => definition_list::DefinitionListRenderer::render_typst(node, st, out),
        "hr" => hr::HrRenderer::render_typst(node, st, out),
        "html_block" | "raw_html" => html::HtmlBlockRenderer::render_typst(node, st, out),
        "footnote_def" => footnote::FootnoteDefRenderer::render_typst(node, st, out),
        "directive" => directive::DirectiveRenderer::render_typst(node, st, out),
        _ => {}
    }
}
