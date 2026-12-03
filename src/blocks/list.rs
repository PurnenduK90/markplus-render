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

use crate::blocks::{RenderBlock, is_block_type};

pub struct ListRenderer;

impl RenderBlock for ListRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let ordered = node
            .get("ordered")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let items = node
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if ordered {
            let start = node.get("start").and_then(Value::as_u64).unwrap_or(1);
            if start != 1 {
                writeln!(out, "<ol start=\"{start}\">").unwrap();
            } else {
                out.push_str("<ol>\n");
            }
        } else {
            out.push_str("<ul>\n");
        }

        for item in items {
            out.push_str("<li>");
            let children = item
                .get("children")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for child in children {
                let t = child.get("t").and_then(Value::as_str).unwrap_or("");
                if is_block_type(t) {
                    crate::blocks::render_html_node(child, out);
                } else {
                    crate::blocks::inline::render_html_inline(std::slice::from_ref(child), out);
                }
            }
            out.push_str("</li>\n");
        }

        if ordered {
            out.push_str("</ol>\n");
        } else {
            out.push_str("</ul>\n");
        }
    }

    fn render_typst(node: &Value, out: &mut String) {
        let ordered = node
            .get("ordered")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let start = node.get("start").and_then(Value::as_u64).unwrap_or(1);
        let items = node
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        for (i, item) in items.iter().enumerate() {
            let marker = if ordered {
                if i == 0 && start != 1 {
                    format!("{start}. ")
                } else {
                    "+ ".to_string()
                }
            } else {
                "- ".to_string()
            };
            out.push_str(&marker);

            let mut inner = String::new();
            let children = item
                .get("children")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for child in children {
                let t = child.get("t").and_then(Value::as_str).unwrap_or("");
                if is_block_type(t) {
                    if !inner.is_empty() && !inner.ends_with('\n') {
                        inner.push('\n');
                    }
                    crate::blocks::render_typst_node(child, &mut inner);
                } else {
                    crate::blocks::inline::render_typst_inline(
                        std::slice::from_ref(child),
                        &mut inner,
                    );
                }
            }

            let indent = " ".repeat(marker.len());
            let mut first = true;
            for line in inner.trim_end().lines() {
                if !first {
                    if !line.is_empty() {
                        out.push_str(&indent);
                        out.push_str(line);
                    }
                    out.push('\n');
                } else {
                    out.push_str(line);
                    out.push('\n');
                    first = false;
                }
            }
            if first {
                out.push('\n');
            }
        }
        out.push('\n');
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let ordered = node
            .get("ordered")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let start = node.get("start").and_then(Value::as_u64).unwrap_or(1) as usize;
        let items = node
            .get("items")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        for (i, item) in items.iter().enumerate() {
            let prefix = if ordered {
                format!("{}. ", start + i)
            } else {
                "- ".to_string()
            };
            out.push_str(&prefix);

            let mut inner = String::new();
            if let Some(children) = item.get("children").and_then(Value::as_array) {
                for child in children {
                    let t = child.get("t").and_then(Value::as_str).unwrap_or("");
                    if is_block_type(t) {
                        if !inner.is_empty() && !inner.ends_with('\n') {
                            inner.push('\n');
                        }
                        crate::blocks::render_markdown_node(child, &mut inner);
                    } else {
                        crate::blocks::inline::render_markdown_inline(
                            std::slice::from_ref(child),
                            &mut inner,
                        );
                    }
                }
            }

            let mut first = true;
            for line in inner.trim_end().lines() {
                if !first {
                    if !line.is_empty() {
                        out.push_str(&" ".repeat(prefix.len()));
                        out.push_str(line);
                    }
                    out.push('\n');
                } else {
                    out.push_str(line);
                    out.push('\n');
                    first = false;
                }
            }
            if first {
                out.push('\n');
            }
        }
        out.push('\n');
    }
}
