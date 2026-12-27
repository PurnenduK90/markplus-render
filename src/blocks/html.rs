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

use crate::blocks::RenderBlock;
use crate::filters::escape_html;
use crate::plugin::RenderState;

/// HTML written in a document, as visible text. MarkPlus does not support raw
/// HTML, so it is never emitted as markup. A comment gives an empty string.
pub(crate) fn raw_html_as_text(html: &str) -> String {
    let html = html.trim();
    let is_comment = html
        .strip_prefix("<!--")
        .and_then(|rest| rest.find("-->").map(|end| end + 3 == rest.len()))
        .unwrap_or(false);
    if is_comment {
        String::new()
    } else {
        escape_html(html)
    }
}

pub struct HtmlBlockRenderer;

impl RenderBlock for HtmlBlockRenderer {
    fn render_html(node: &Value, _st: &mut RenderState, out: &mut String) {
        let html = node.get("html").and_then(Value::as_str).unwrap_or("");
        let text = raw_html_as_text(html);
        if !text.is_empty() {
            out.push_str("<p>");
            out.push_str(&text);
            out.push_str("</p>\n");
        }
    }

    fn render_typst(_node: &Value, _st: &mut RenderState, _out: &mut String) {
        // Raw HTML blocks are omitted from Typst PDF output so raw tags/comments never break compilation.
    }
}
