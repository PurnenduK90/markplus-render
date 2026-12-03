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
use crate::blocks::attrs::{
    collect_html_classes, format_markdown_attrs, push_html_attrs, push_html_class_list,
    push_html_id, sanitize_class_token,
};
use crate::blocks::footnote::claim_typst_label;
use crate::filters::{escape_html, escape_typst};

pub struct DirectiveRenderer;

impl RenderBlock for DirectiveRenderer {
    fn render_html(node: &Value, out: &mut String) {
        let name = node
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("unknown");

        if let Some(plugin) = crate::plugin::get_plugin(crate::plugin::PluginType::Directive, name)
        {
            plugin.render_html(node, out);
            return;
        }

        let dir_cls = format!("mp-directive-{}", sanitize_class_token(name));
        let classes = collect_html_classes(&["mp-directive", &dir_cls], node);
        let id = node.get("id").and_then(Value::as_str);
        let attrs = node.get("attrs").and_then(Value::as_object);

        out.push_str("<div");
        push_html_id(out, id);
        push_html_class_list(out, &classes);
        push_html_attrs(out, attrs, true, &["id", "class"]);
        out.push_str(">\n");

        let header = node
            .get("attrs")
            .and_then(|a| a.get("title"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| name.to_uppercase());
        writeln!(
            out,
            "<div class=\"mp-directive-header\">{}</div>",
            escape_html(&header)
        )
        .unwrap();
        out.push_str("<div class=\"mp-directive-body\">\n");

        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                crate::blocks::render_html_node(child, out);
            }
        }

        out.push_str("</div>\n</div>\n");
    }

    fn render_typst(node: &Value, out: &mut String) {
        let name = node
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("unknown");

        if let Some(plugin) = crate::plugin::get_plugin(crate::plugin::PluginType::Directive, name)
        {
            plugin.render_typst(node, out);
            return;
        }

        let header = node
            .get("attrs")
            .and_then(|a| a.get("title"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| name.to_uppercase());

        out.push_str("#block(fill: luma(245), width: 100%, inset: 8pt, radius: 4pt)[\n");
        writeln!(out, "  *{}*", escape_typst(&header)).unwrap();
        out.push_str("  #v(0.5em)\n");

        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                crate::blocks::render_typst_node(child, out);
            }
        }

        out.push(']');
        if let Some(id) = node
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| claim_typst_label(s))
        {
            write!(out, "<{id}>").unwrap();
        }
        out.push_str("\n\n");
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let name = node
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("unknown");

        if let Some(plugin) = crate::plugin::get_plugin(crate::plugin::PluginType::Directive, name)
        {
            plugin.render_markdown(node, out);
            return;
        }

        let attr_block = format_markdown_attrs(None, node);
        if attr_block.is_empty() {
            writeln!(out, ":::{name}").unwrap();
        } else {
            writeln!(out, ":::{name} {attr_block}").unwrap();
        }

        let mut inner = String::new();
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                crate::blocks::render_markdown_node(child, &mut inner);
            }
        }
        let trimmed = inner.trim_end();
        if !trimmed.is_empty() {
            out.push_str(trimmed);
            out.push('\n');
        }

        out.push_str(":::\n\n");
    }
}
