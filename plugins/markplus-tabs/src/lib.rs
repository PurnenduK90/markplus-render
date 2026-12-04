use markplus_render::Target;
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use serde_json::Value;

pub struct TabsPlugin;

impl RenderPlugin for TabsPlugin {
    fn name(&self) -> &str {
        "tabs"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        // Usually tabs will have a specific "tab" child directive, but we just recurse.
        match cx.target() {
            Target::Html => {
                cx.push_str("<div class=\"directive tabs\">\n");
                cx.render_blocks(node_children(node));
                cx.push_str("</div>\n");
            }
            Target::Typst => {
                cx.push_str("#block(fill: luma(250), width: 100%, inset: 8pt)[\n");
                cx.push_str("  *Tabs*\n");
                cx.render_blocks(node_children(node));
                cx.push_str("]\n\n");
            }
        }
    }
}
