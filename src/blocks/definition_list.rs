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

use crate::blocks::{RenderBlock, inline, is_block_type};

pub struct DefinitionListRenderer;

impl RenderBlock for DefinitionListRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let items = node
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        out.push_str("<dl>\n");
        for item in items {
            let t = item.get("t").and_then(Value::as_str).unwrap_or("");
            let children = item
                .get("children")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            match t {
                "_def_title" => {
                    out.push_str("<dt>");
                    inline::render_html_inline(children, out);
                    out.push_str("</dt>\n");
                }
                "_def_body" => {
                    out.push_str("<dd>");
                    for child in children {
                        let ct = child.get("t").and_then(Value::as_str).unwrap_or("");
                        if is_block_type(ct) {
                            crate::blocks::render_html_node(child, out);
                        } else {
                            inline::render_html_inline(std::slice::from_ref(child), out);
                        }
                    }
                    out.push_str("</dd>\n");
                }
                _ => {}
            }
        }
        out.push_str("</dl>\n");
    }

    fn render_typst(node: &Value, out: &mut String) {
        let items = node
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if items.is_empty() {
            return;
        }

        out.push_str("#terms(\n");
        let mut i = 0;
        while i < items.len() {
            let t = items[i].get("t").and_then(Value::as_str).unwrap_or("");
            if t == "_def_title" {
                let term_children = items[i]
                    .get("children")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let mut term_buf = String::new();
                inline::render_typst_inline(term_children, &mut term_buf);

                // Collect one or more consecutive `_def_body` entries for this term
                let mut bodies: Vec<String> = Vec::new();
                let mut j = i + 1;
                while j < items.len()
                    && items[j].get("t").and_then(Value::as_str) == Some("_def_body")
                {
                    let body_children = items[j]
                        .get("children")
                        .and_then(Value::as_array)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    let mut body_buf = String::new();
                    for child in body_children {
                        let ct = child.get("t").and_then(Value::as_str).unwrap_or("");
                        if is_block_type(ct) {
                            if !body_buf.is_empty() && !body_buf.ends_with('\n') {
                                body_buf.push('\n');
                            }
                            crate::blocks::render_typst_node(child, &mut body_buf);
                        } else {
                            inline::render_typst_inline(std::slice::from_ref(child), &mut body_buf);
                        }
                    }
                    bodies.push(body_buf.trim_end().to_string());
                    j += 1;
                }

                let combined = bodies.join("\n\n");
                out.push_str(&format!("  terms.item([{}], [{}]),\n", term_buf, combined));
                i = j;
            } else {
                // Orphan `_def_body` without preceding `_def_title`
                let body_children = items[i]
                    .get("children")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let mut body_buf = String::new();
                for child in body_children {
                    let ct = child.get("t").and_then(Value::as_str).unwrap_or("");
                    if is_block_type(ct) {
                        if !body_buf.is_empty() && !body_buf.ends_with('\n') {
                            body_buf.push('\n');
                        }
                        crate::blocks::render_typst_node(child, &mut body_buf);
                    } else {
                        inline::render_typst_inline(std::slice::from_ref(child), &mut body_buf);
                    }
                }
                out.push_str(&format!("  terms.item([], [{}]),\n", body_buf.trim_end()));
                i += 1;
            }
        }
        out.push_str(")\n\n");
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let items = node
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        for item in items {
            let t = item.get("t").and_then(Value::as_str).unwrap_or("");
            let children = item
                .get("children")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            match t {
                "_def_title" => {
                    inline::render_markdown_inline(children, out);
                    out.push('\n');
                }
                "_def_body" => {
                    let mut inner = String::new();
                    for child in children {
                        let ct = child.get("t").and_then(Value::as_str).unwrap_or("");
                        if is_block_type(ct) {
                            if !inner.is_empty() && !inner.ends_with('\n') {
                                inner.push('\n');
                            }
                            crate::blocks::render_markdown_node(child, &mut inner);
                        } else {
                            inline::render_markdown_inline(std::slice::from_ref(child), &mut inner);
                        }
                    }
                    let trimmed = inner.trim_end();
                    out.push_str(": ");
                    let mut first = true;
                    for line in trimmed.lines() {
                        if !first && !line.is_empty() {
                            out.push_str("  ");
                        }
                        out.push_str(line);
                        out.push('\n');
                        first = false;
                    }
                    if first {
                        out.push('\n');
                    }
                }
                _ => {}
            }
        }
        out.push('\n');
    }
}
