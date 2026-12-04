use markplus_render::Target;
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin};
use serde_json::Value;

pub struct TooltipPlugin;

impl RenderPlugin for TooltipPlugin {
    fn name(&self) -> &str {
        "tooltip"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Widget
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let text = node.get("text").and_then(|v| v.as_str()).unwrap_or("");
        match cx.target() {
            Target::Html => {
                // A widget could store its tooltip string in `data` or `tooltip` field.
                // We'll check both.
                let tip = node
                    .get("data")
                    .or_else(|| node.get("tooltip"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");

                cx.push_str("<span class=\"widget tooltip\" title=\"");
                cx.push_str(tip);
                cx.push_str("\">");
                cx.push_str(text);
                cx.push_str("</span>");
            }
            Target::Typst => {
                // In Typst, tooltips aren't natively supported in PDFs (PDF tooltips are very limited),
                // but we can wrap it in a stylized box or footnote.
                cx.push_str(&format!(
                    "#box(fill: luma(240), inset: 2pt, radius: 2pt)[{}]",
                    text
                ));
            }
        }
    }
}
