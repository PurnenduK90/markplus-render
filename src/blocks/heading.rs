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

use crate::blocks::attrs::{
    HtmlAttrTarget, collect_html_classes, format_markdown_attrs, push_html_attrs_for,
    push_html_class_list, push_html_id,
};
use crate::blocks::footnote::{alloc_html_heading_id, claim_typst_label};
use crate::blocks::{RenderBlock, inline};
use crate::context::heading_base_slug;

pub struct HeadingRenderer;

impl RenderBlock for HeadingRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let level = node
            .get("level")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, 6);
        let children = node
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        let id = alloc_html_heading_id(&heading_base_slug(node));
        let id_opt = (!id.is_empty()).then_some(id.as_str());
        let classes = collect_html_classes(&[], node);
        let attrs = node.get("attrs").and_then(Value::as_object);

        write!(out, "<h{level}").unwrap();
        push_html_id(out, id_opt);
        push_html_class_list(out, &classes);
        push_html_attrs_for(out, attrs, HtmlAttrTarget::Heading, &["id", "class"]);
        out.push('>');
        inline::render_html_inline(children, out);
        writeln!(out, "</h{level}>").unwrap();
    }

    fn render_typst(node: &Value, out: &mut String) {
        let level = node
            .get("level")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, 6);
        let prefix = "=".repeat(level as usize);
        out.push_str(&prefix);
        out.push(' ');
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            inline::render_typst_inline(children, out);
        }
        if let Some(id) = node
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| claim_typst_label(s))
        {
            write!(out, " <{id}>").unwrap();
        }
        out.push_str("\n\n");
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let level = node
            .get("level")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, 6);
        let prefix = "#".repeat(level as usize);
        out.push_str(&prefix);
        out.push(' ');
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            inline::render_markdown_inline(children, out);
        }
        let attr_block = format_markdown_attrs(None, node);
        if !attr_block.is_empty() {
            out.push(' ');
            out.push_str(&attr_block);
        }
        out.push_str("\n\n");
    }
}
