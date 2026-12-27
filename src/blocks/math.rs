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

use crate::blocks::{RenderBlock, mathml, typst_math};
use crate::filters::{escape_html, escape_typst_string};
use crate::plugin::RenderState;

pub struct MathBlockRenderer;

impl RenderBlock for MathBlockRenderer {
    fn render_html(node: &Value, st: &mut RenderState, out: &mut String) {
        let src = node.get("src").and_then(Value::as_str).unwrap_or("");
        writeln!(
            out,
            "<p class=\"math-block\" data-math=\"{}\">{}</p>",
            escape_html(src),
            render_html_math(src, true, st)
        )
        .unwrap();
    }

    fn render_typst(node: &Value, _st: &mut RenderState, out: &mut String) {
        let src = node.get("src").and_then(Value::as_str).unwrap_or("");
        out.push_str(&render_typst_math(src, true));
        out.push_str("\n\n");
    }
}

/// Math as MathML, or as its source between `$` / `$$` if it cannot be
/// converted. Adds the MathML styles to the page's assets when used.
pub(crate) fn render_html_math(src: &str, display: bool, st: &mut RenderState) -> String {
    if let Some(mathml) = mathml::from_latex(src, display) {
        st.add_css(mathml::CSS);
        return mathml;
    }
    let delimiter = if display { "$$" } else { "$" };
    let text = html_escape::encode_text(src);
    format!("{delimiter}{text}{delimiter}")
}

/// Math in Typst syntax, or as its source in a `#raw(…)` if it cannot be
/// translated, so that no formula can inject Typst code or stop the PDF.
pub(crate) fn render_typst_math(src: &str, display: bool) -> String {
    if src.trim().is_empty() {
        return if display { "$  $" } else { "$ $" }.to_string();
    }
    if let Some(math) = typst_math::from_latex(src) {
        return if display {
            format!("$ {math} $")
        } else {
            format!("${math}$")
        };
    }
    let escaped = escape_typst_string(src);
    if display {
        format!("#block(inset: 4pt)[#raw(block: true, \"{escaped}\")]")
    } else {
        format!("#raw(\"{escaped}\")")
    }
}
