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

pub struct HtmlBlockRenderer;

impl RenderBlock for HtmlBlockRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let html = node.get("html").and_then(Value::as_str).unwrap_or("");
        out.push_str(html);
        if !html.is_empty() && !html.ends_with('\n') {
            out.push('\n');
        }
    }

    fn render_typst(_node: &Value, _out: &mut String) {
        // Raw HTML blocks are omitted from Typst PDF output so raw tags/comments never break compilation.
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let html = node.get("html").and_then(Value::as_str).unwrap_or("");
        out.push_str(html);
        if !html.ends_with('\n') {
            out.push('\n');
        }
        if !html.ends_with("\n\n") {
            out.push('\n');
        }
    }
}
