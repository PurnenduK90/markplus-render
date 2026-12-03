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

use crate::blocks::{RenderBlock, inline};

pub struct TableRenderer;

fn col_align(aligns: &[Value], idx: usize) -> &str {
    aligns.get(idx).and_then(Value::as_str).unwrap_or("none")
}

fn html_align_attr(align: &str) -> &'static str {
    match align {
        "left" => " style=\"text-align: left\"",
        "center" => " style=\"text-align: center\"",
        "right" => " style=\"text-align: right\"",
        _ => "",
    }
}

fn typst_align_token(align: &str) -> &'static str {
    match align {
        "left" => "left",
        "center" => "center",
        "right" => "right",
        _ => "auto",
    }
}

fn md_align_divider(align: &str) -> &'static str {
    match align {
        "left" => ":---|",
        "center" => ":---:|",
        "right" => "---:|",
        _ => "---|",
    }
}

impl RenderBlock for TableRenderer {
    fn render_html(node: &Value, out: &mut String) {
        out.push_str("<table>\n");

        let aligns = node
            .get("align")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let headers = node
            .get("headers")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if !headers.is_empty() {
            out.push_str("<thead><tr>\n");
            for (idx, cell) in headers.iter().enumerate() {
                let a = html_align_attr(col_align(aligns, idx));
                write!(out, "<th{a}>").unwrap();
                let children = cell
                    .get("children")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                inline::render_html_inline(children, out);
                out.push_str("</th>\n");
            }
            out.push_str("</tr></thead>\n");
        }

        out.push_str("<tbody>\n");
        let rows = node
            .get("rows")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for row in rows {
            out.push_str("<tr>\n");
            let cells = row.as_array().map(Vec::as_slice).unwrap_or(&[]);
            for (idx, cell) in cells.iter().enumerate() {
                let a = html_align_attr(col_align(aligns, idx));
                write!(out, "<td{a}>").unwrap();
                let children = cell
                    .get("children")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                inline::render_html_inline(children, out);
                out.push_str("</td>\n");
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</tbody>\n");
        out.push_str("</table>\n");
    }

    fn render_typst(node: &Value, out: &mut String) {
        let aligns = node
            .get("align")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let headers = node
            .get("headers")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let rows = node
            .get("rows")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        let row_cols = rows
            .iter()
            .filter_map(Value::as_array)
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        let cols = std::cmp::max(1, std::cmp::max(headers.len(), row_cols));

        writeln!(out, "#table(").unwrap();
        writeln!(out, "  columns: {cols},").unwrap();
        if !aligns.is_empty() {
            let align_tokens: Vec<&str> = (0..cols)
                .map(|idx| typst_align_token(col_align(aligns, idx)))
                .collect();
            writeln!(out, "  align: ({}),", align_tokens.join(", ")).unwrap();
        }

        if !headers.is_empty() {
            out.push_str("  table.header(\n");
            for cell in headers {
                let children = cell
                    .get("children")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let mut cell_buf = String::new();
                inline::render_typst_inline(children, &mut cell_buf);
                if cell_buf.is_empty() {
                    out.push_str("    [],\n");
                } else {
                    writeln!(out, "    [#strong[{cell_buf}]],").unwrap();
                }
            }
            out.push_str("  ),\n");
        }

        for row in rows {
            let cells = row.as_array().map(Vec::as_slice).unwrap_or(&[]);
            for cell in cells {
                out.push_str("  [");
                let children = cell
                    .get("children")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                inline::render_typst_inline(children, out);
                out.push_str("],\n");
            }
        }
        out.push_str(")\n\n");
    }

    fn render_markdown(node: &Value, out: &mut String) {
        let aligns = node
            .get("align")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let headers = node
            .get("headers")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if !headers.is_empty() {
            out.push_str("| ");
            for cell in headers {
                let children = cell
                    .get("children")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let mut inner = String::new();
                inline::render_markdown_inline(children, &mut inner);
                out.push_str(&inner.replace('\n', " ").replace('|', "\\|"));
                out.push_str(" | ");
            }
            out.push('\n');

            out.push('|');
            for idx in 0..headers.len() {
                out.push_str(md_align_divider(col_align(aligns, idx)));
            }
            out.push('\n');
        }

        let rows = node
            .get("rows")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for row in rows {
            out.push_str("| ");
            let cells = row.as_array().map(Vec::as_slice).unwrap_or(&[]);
            for cell in cells {
                let children = cell
                    .get("children")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let mut inner = String::new();
                inline::render_markdown_inline(children, &mut inner);
                out.push_str(&inner.replace('\n', " ").replace('|', "\\|"));
                out.push_str(" | ");
            }
            out.push('\n');
        }
        out.push('\n');
    }
}
