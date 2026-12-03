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
use std::fmt::Write;

use crate::blocks::RenderBlock;
use crate::blocks::attrs::sanitize_class_token;
use crate::filters::escape_typst;

pub struct BlockquoteRenderer;

impl RenderBlock for BlockquoteRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let kind = node.get("kind").and_then(Value::as_str).unwrap_or("");
        let children = node
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if !kind.is_empty() {
            writeln!(out, "<blockquote class=\"{}\">", sanitize_class_token(kind)).unwrap();
        } else {
            out.push_str("<blockquote>\n");
        }

        for child in children {
            crate::blocks::render_html_node(child, out);
        }

        out.push_str("</blockquote>\n");
    }

    fn render_typst(node: &Value, out: &mut String) {
        let kind = node.get("kind").and_then(Value::as_str).unwrap_or("");
        let children = node
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if !kind.is_empty() {
            let stroke = match kind {
                "note" => "rgb(\"#2196f3\")",
                "tip" => "rgb(\"#4caf50\")",
                "important" => "rgb(\"#7e57c2\")",
                "warning" => "rgb(\"#ff9800\")",
                "caution" => "rgb(\"#f44336\")",
                _ => "luma(160)",
            };
            writeln!(
                out,
                "#block(fill: luma(248), stroke: (left: 3pt + {stroke}), width: 100%, inset: 8pt)["
            )
            .unwrap();
            writeln!(out, "  *{}*", escape_typst(&kind.to_uppercase())).unwrap();
            out.push_str("  #v(0.3em)\n");
            for child in children {
                crate::blocks::render_typst_node(child, out);
            }
            out.push_str("]\n\n");
        } else {
            out.push_str("#quote(block: true)[\n");
            for child in children {
                crate::blocks::render_typst_node(child, out);
            }
            out.push_str("]\n\n");
        }
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let kind = node.get("kind").and_then(Value::as_str).unwrap_or("");
        if !kind.is_empty() {
            writeln!(out, "> [!{}]", kind.to_uppercase()).unwrap();
        }

        let mut inner = String::new();
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                crate::blocks::render_markdown_node(child, &mut inner);
            }
        }
        let trimmed = inner.trim_end();
        if trimmed.is_empty() && kind.is_empty() {
            out.push_str(">\n\n");
            return;
        }
        for line in trimmed.lines() {
            if line.is_empty() {
                out.push_str(">\n");
            } else {
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push('\n');
    }
}
