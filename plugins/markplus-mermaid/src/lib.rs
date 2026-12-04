use markplus_render::Target;
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin};
use serde_json::Value;

pub struct MermaidPlugin;

impl RenderPlugin for MermaidPlugin {
    fn name(&self) -> &str {
        "mermaid"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Fenced
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let raw = node.get("raw").and_then(|v| v.as_str()).unwrap_or("");
        match cx.target() {
            Target::Html => {
                // If pre-processed SVG is available
                if let Some(svg_html) = node.get("svg_html").and_then(|v| v.as_str()) {
                    cx.push_str(
                        "<div class=\"mermaid-diagram\" style=\"text-align: center; margin: 1.5em 0;\">\n",
                    );
                    cx.push_str(svg_html);
                    cx.push_str("\n</div>\n");
                } else {
                    // Wasm/Client-side fallback: emit generic HTML hook for mermaid.js
                    // html-escape could be used if we brought it in, but for now we just wrap.
                    cx.push_str("<pre class=\"mermaid\">");
                    cx.push_str(raw);
                    cx.push_str("</pre>\n");
                }
            }
            Target::Typst => {
                if let Some(svg_typst) = node.get("svg_typst").and_then(|v| v.as_str()) {
                    cx.push_str(&format!(
                        "#align(center)[#image.decode(\"{}\")]\n\n",
                        svg_typst
                    ));
                } else {
                    cx.push_str(&format!("```mermaid\n{}\n```\n\n", raw));
                }
            }
        }
    }
}
