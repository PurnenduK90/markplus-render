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

//! Render plugins: renderers for a plugin's own AST nodes, registered per engine.
//!
//! A [`RenderPlugin`] handles one node kind ([`NodeKind`]) with one name:
//!
//! | Kind | AST node | Matched by |
//! |---|---|---|
//! | [`NodeKind::Directive`] | block `directive` | `name` |
//! | [`NodeKind::Fenced`] | block `fenced` | `name` (the info-string language) |
//! | [`NodeKind::Widget`] | inline `widget` | `name` |
//!
//! It provides one render set per [`Target`]: [`RenderPlugin::supports`]
//! says which targets it renders, [`RenderPlugin::render`] renders the node
//! for [`RenderCx::target`]. For a target it does not support, the built-in
//! renderer for that node is used. [`RenderPlugin::assets`] lists the page
//! resources it needs per target (HTML `css`/`js`, Typst `preamble`); they
//! are added to [`RenderedBody::assets`](crate::RenderedBody) once per plugin
//! actually used in the document.
//!
//! Plugins live in a [`PluginRegistry`] owned by one engine, so two engines
//! never see each other's plugins:
//!
//! ```
//! use std::sync::Arc;
//! use markplus_render::plugin::{NodeKind, RenderCx, RenderPlugin};
//! use markplus_render::{Assets, RenderEngine, SiteAsset, Target};
//! use serde_json::{Value, json};
//!
//! struct Note;
//!
//! impl RenderPlugin for Note {
//!     fn name(&self) -> &str { "note" }
//!     fn kind(&self) -> NodeKind { NodeKind::Directive }
//!     fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
//!         let children = markplus_render::plugin::node_children(node);
//!         match cx.target() {
//!             Target::Html => {
//!                 cx.push_str("<aside class=\"note\">\n");
//!                 cx.render_blocks(children); // nested plugin nodes still dispatch
//!                 cx.push_str("</aside>\n");
//!             }
//!             Target::Typst => {
//!                 cx.push_str("#note[\n");
//!                 cx.render_blocks(children);
//!                 cx.push_str("]\n\n");
//!             }
//!         }
//!     }
//!     fn assets(&self, target: Target) -> Assets {
//!         let mut a = Assets::default();
//!         match target {
//!             Target::Html => a.push_css(".note { border-left: 3px solid teal; }"),
//!             Target::Typst => a.push_preamble("#let note(body) = block(inset: 8pt, body)"),
//!         }
//!         a
//!     }
//! }
//!
//! let engine = RenderEngine::builder()
//!     .with_plugin(Arc::new(Note))
//!     .build_with_templates(Default::default())
//!     .unwrap();
//! let asset = SiteAsset::new(None, vec![json!({
//!     "t": "directive", "name": "note",
//!     "children": [{ "t": "paragraph", "children": [{ "t": "text", "text": "Hi" }] }]
//! })]);
//! let out = engine.render_body(&asset, Target::Html).unwrap();
//! assert_eq!(out.body, "<aside class=\"note\">\n<p>Hi</p>\n</aside>\n");
//! assert_eq!(out.assets.css.len(), 1);
//! ```

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use crate::engine::{RenderEngine, RenderEngineBuilder};
use crate::target::{Assets, Target};

/// The kind of AST node a [`RenderPlugin`] handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// Block `directive` node (`:::name`), matched by `name`.
    Directive,
    /// Block `fenced` code node, matched by `name` (the info-string language).
    Fenced,
    /// Inline `widget` node (`:name[...]`), matched by `name`.
    Widget,
}

impl NodeKind {
    /// All kinds, in a fixed order.
    pub const ALL: [NodeKind; 3] = [NodeKind::Directive, NodeKind::Fenced, NodeKind::Widget];

    /// Lower-case name (`"directive"`, `"fenced"`, `"widget"`); also the AST node type.
    pub fn as_str(self) -> &'static str {
        match self {
            NodeKind::Directive => "directive",
            NodeKind::Fenced => "fenced",
            NodeKind::Widget => "widget",
        }
    }

    /// Parse a name produced by [`NodeKind::as_str`].
    pub fn parse(s: &str) -> Option<NodeKind> {
        NodeKind::ALL.into_iter().find(|k| k.as_str() == s)
    }

    fn index(self) -> usize {
        self as usize
    }
}

impl fmt::Display for NodeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A renderer for one plugin node kind and name, one render set per [`Target`].
pub trait RenderPlugin: Send + Sync {
    /// The node name this plugin handles (`"tabs"`, `"mermaid"`, ...).
    fn name(&self) -> &str;

    /// The node kind this plugin handles.
    fn kind(&self) -> NodeKind;

    /// Whether this plugin renders `target`. For other targets the built-in
    /// renderer is used and the plugin's assets are not added. Default: all.
    fn supports(&self, target: Target) -> bool {
        let _ = target;
        true
    }

    /// Render `node` for [`RenderCx::target`], writing into `cx`.
    ///
    /// Only called for targets this plugin [`supports`](Self::supports).
    /// Render child nodes with [`RenderCx::render_blocks`] /
    /// [`RenderCx::render_inlines`] so nested plugin nodes dispatch and
    /// document-scoped IDs and footnotes keep working.
    fn render(&self, node: &Value, cx: &mut RenderCx<'_>);

    /// Page resources this plugin needs for `target` (HTML `css`/`js`,
    /// Typst `preamble`). Added once per document that uses the plugin.
    fn assets(&self, target: Target) -> Assets {
        let _ = target;
        Assets::default()
    }
}

/// `node["children"]` as a slice (empty when absent).
pub fn node_children(node: &Value) -> &[Value] {
    node.get("children")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

type PluginMap = HashMap<String, Arc<dyn RenderPlugin>>;

/// Plugins registered on one engine, keyed by ([`NodeKind`], name).
///
/// Cloning is cheap (copy on write); a clone registered into afterwards does
/// not affect the original.
#[derive(Clone, Default)]
pub struct PluginRegistry {
    by_kind: Arc<[PluginMap; 3]>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register `plugin` under its ([`kind`](RenderPlugin::kind),
    /// [`name`](RenderPlugin::name)). Returns the plugin it replaced, if any.
    pub fn register(&mut self, plugin: Arc<dyn RenderPlugin>) -> Option<Arc<dyn RenderPlugin>> {
        let kind = plugin.kind();
        let name = plugin.name().to_string();
        Arc::make_mut(&mut self.by_kind)[kind.index()].insert(name, plugin)
    }

    /// The plugin handling `kind` nodes named `name`, if registered.
    pub fn get(&self, kind: NodeKind, name: &str) -> Option<&Arc<dyn RenderPlugin>> {
        self.by_kind[kind.index()].get(name)
    }

    pub fn contains(&self, kind: NodeKind, name: &str) -> bool {
        self.get(kind, name).is_some()
    }

    pub fn len(&self) -> usize {
        self.by_kind.iter().map(HashMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// All registered plugins, by kind then name.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn RenderPlugin>> {
        self.by_kind.iter().flat_map(|map| {
            let mut v: Vec<_> = map.iter().collect();
            v.sort_by(|a, b| a.0.cmp(b.0));
            v.into_iter().map(|(_, p)| p)
        })
    }
}

impl fmt::Debug for PluginRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.iter().map(|p| format!("{}:{}", p.kind(), p.name())))
            .finish()
    }
}

impl RenderEngineBuilder {
    /// Register a render plugin on the engine being built.
    pub fn with_plugin(mut self, plugin: Arc<dyn RenderPlugin>) -> Self {
        self.plugins.register(plugin);
        self
    }

    /// Register several render plugins on the engine being built.
    pub fn with_plugins<I>(mut self, plugins: I) -> Self
    where
        I: IntoIterator<Item = Arc<dyn RenderPlugin>>,
    {
        for plugin in plugins {
            self.plugins.register(plugin);
        }
        self
    }
}

impl RenderEngine {
    /// The plugins registered on this engine.
    pub fn plugins(&self) -> &PluginRegistry {
        &self.plugins
    }
}

// ---------------------------------------------------------------------------
// Render state and context
// ---------------------------------------------------------------------------

/// State threaded through one body render: the engine's plugins, the target,
/// and the assets of the plugins used so far.
pub(crate) struct RenderState {
    plugins: PluginRegistry,
    target: Target,
    assets: Assets,
    used: HashSet<(NodeKind, String)>,
}

impl RenderState {
    pub(crate) fn new(plugins: PluginRegistry, target: Target) -> Self {
        Self {
            plugins,
            target,
            assets: Assets::default(),
            used: HashSet::new(),
        }
    }

    pub(crate) fn target(&self) -> Target {
        self.target
    }

    /// Styles a built-in renderer needs, added to the page once.
    pub(crate) fn add_css(&mut self, css: &str) {
        let mut assets = Assets::default();
        assets.push_css(css);
        self.assets.extend(&assets);
    }

    pub(crate) fn into_assets(self) -> Assets {
        self.assets
    }

    /// Render `node` with the plugin for (`kind`, `name`) if one is
    /// registered and supports the target. Returns `false` (writing nothing)
    /// when the built-in renderer should handle the node.
    pub(crate) fn dispatch(
        &mut self,
        kind: NodeKind,
        name: &str,
        node: &Value,
        out: &mut String,
    ) -> bool {
        let Some(plugin) = self.plugins.get(kind, name).cloned() else {
            return false;
        };
        if !plugin.supports(self.target) {
            return false;
        }
        if self.used.insert((kind, name.to_string())) {
            let assets = plugin.assets(self.target);
            self.assets.extend(&assets);
        }
        plugin.render(node, &mut RenderCx { out, st: self });
        true
    }
}

/// What a [`RenderPlugin`] renders into: the output buffer, the target, the
/// asset collector, and callbacks that render child nodes through the same
/// engine (plugins, unique heading IDs, footnotes).
pub struct RenderCx<'a> {
    out: &'a mut String,
    st: &'a mut RenderState,
}

impl RenderCx<'_> {
    /// The target being rendered.
    pub fn target(&self) -> Target {
        self.st.target
    }

    /// The output buffer.
    pub fn out(&mut self) -> &mut String {
        self.out
    }

    /// Append `s` to the output.
    pub fn push_str(&mut self, s: &str) {
        self.out.push_str(s);
    }

    /// The page assets collected so far, for assets that depend on the node.
    /// Static per-plugin assets belong in [`RenderPlugin::assets`].
    pub fn assets_mut(&mut self) -> &mut Assets {
        &mut self.st.assets
    }

    /// Render block nodes (e.g. a directive's `children`) into the output.
    pub fn render_blocks(&mut self, blocks: &[Value]) {
        crate::blocks::render_nodes(blocks, self.st, self.out);
    }

    /// Render inline nodes (e.g. a widget's `children`) into the output.
    pub fn render_inlines(&mut self, inlines: &[Value]) {
        crate::blocks::render_inline_nodes(inlines, self.st, self.out);
    }

    /// Render block nodes into a new string instead of the output.
    pub fn render_blocks_to_string(&mut self, blocks: &[Value]) -> String {
        let mut buf = String::new();
        crate::blocks::render_nodes(blocks, self.st, &mut buf);
        buf
    }

    /// Render inline nodes into a new string instead of the output.
    pub fn render_inlines_to_string(&mut self, inlines: &[Value]) -> String {
        let mut buf = String::new();
        crate::blocks::render_inline_nodes(inlines, self.st, &mut buf);
        buf
    }
}

impl fmt::Write for RenderCx<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.out.push_str(s);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Named(&'static str, NodeKind);

    impl RenderPlugin for Named {
        fn name(&self) -> &str {
            self.0
        }
        fn kind(&self) -> NodeKind {
            self.1
        }
        fn render(&self, _node: &Value, cx: &mut RenderCx<'_>) {
            use std::fmt::Write;
            write!(cx, "[{}]", self.0).unwrap();
        }
    }

    #[test]
    fn node_kind_names_round_trip() {
        for k in NodeKind::ALL {
            assert_eq!(NodeKind::parse(k.as_str()), Some(k));
            assert_eq!(k.to_string(), k.as_str());
        }
        assert_eq!(NodeKind::parse("block"), None);
    }

    #[test]
    fn registry_keys_by_kind_and_name_and_clones_are_independent() {
        let mut reg = PluginRegistry::new();
        assert!(reg.is_empty());
        assert!(
            reg.register(Arc::new(Named("x", NodeKind::Widget)))
                .is_none()
        );
        assert!(
            reg.register(Arc::new(Named("x", NodeKind::Directive)))
                .is_none()
        );
        assert!(
            reg.register(Arc::new(Named("a", NodeKind::Directive)))
                .is_none()
        );
        assert!(
            reg.register(Arc::new(Named("x", NodeKind::Widget)))
                .is_some()
        );
        assert_eq!(reg.len(), 3);
        assert!(reg.contains(NodeKind::Widget, "x"));
        assert!(!reg.contains(NodeKind::Fenced, "x"));
        assert_eq!(
            format!("{reg:?}"),
            "[\"directive:a\", \"directive:x\", \"widget:x\"]"
        );

        let mut copy = reg.clone();
        copy.register(Arc::new(Named("y", NodeKind::Fenced)));
        assert_eq!(copy.len(), 4);
        assert_eq!(reg.len(), 3);
        assert!(!reg.contains(NodeKind::Fenced, "y"));
    }

    #[test]
    fn dispatch_writes_through_cx_and_records_target() {
        let mut reg = PluginRegistry::new();
        reg.register(Arc::new(Named("w", NodeKind::Widget)));
        let mut st = RenderState::new(reg, Target::Typst);
        let mut out = String::new();
        assert!(st.dispatch(NodeKind::Widget, "w", &json!({}), &mut out));
        assert!(!st.dispatch(NodeKind::Directive, "w", &json!({}), &mut out));
        assert_eq!(out, "[w]");
        assert_eq!(st.target(), Target::Typst);
        assert!(st.into_assets().is_empty());
        assert!(node_children(&json!({ "children": 1 })).is_empty());
    }
}
