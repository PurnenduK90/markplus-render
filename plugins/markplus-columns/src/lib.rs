use markplus_render::Target;
use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin, node_children};
use serde_json::Value;

pub struct ColumnsPlugin;

impl RenderPlugin for ColumnsPlugin {
    fn name(&self) -> &str {
        "columns"
    }

    fn kind(&self) -> NodeKind {
        NodeKind::Directive
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let children = node_children(node);
        match cx.target() {
            Target::Html => {
                cx.push_str(
                    "<div class=\"directive columns\" style=\"display: flex; gap: 1rem;\">\n",
                );
                for child in children {
                    cx.push_str("<div class=\"col\" style=\"flex: 1;\">\n");
                    cx.render_blocks(std::slice::from_ref(child));
                    cx.push_str("</div>\n");
                }
                cx.push_str("</div>\n");
            }
            Target::Typst => {
                cx.push_str(&format!("#columns({})[\n", children.len().max(1)));
                for child in children {
                    cx.render_blocks(std::slice::from_ref(child));
                    cx.push_str("#colbreak()\n");
                }
                cx.push_str("]\n\n");
            }
        }
    }
}
