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

use crate::blocks::{RenderBlock, inline};

pub struct ParagraphRenderer;

impl RenderBlock for ParagraphRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let children = node
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        out.push_str("<p>");
        inline::render_html_inline(children, out);
        out.push_str("</p>\n");
    }

    fn render_typst(node: &Value, out: &mut String) {
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            inline::render_typst_inline(children, out);
        }
        out.push_str("\n\n");
    }

    fn render_markdown(node: &Value, out: &mut String) {
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            inline::render_markdown_inline(children, out);
        }
        out.push_str("\n\n");
    }
}
