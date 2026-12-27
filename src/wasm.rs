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

//! `wasm-bindgen` exports for `markplus_render`.
//!
//! Enabled when compiled with `--features wasm`.
//!
//! ## JavaScript usage
//!
//! ```js
//! import init, { MarkplusRenderWasm } from "./markplus_render.js";
//!
//! await init();
//!
//! const renderer = new MarkplusRenderWasm();
//!
//! // Optional: a JS plugin for `:::callout` directives. Each callback gets the
//! // AST node (a plain JS object) and its children already rendered for that
//! // target (plugins nested inside still dispatch), and returns a string.
//! renderer.register_js_plugin(
//!   "directive", "callout",
//!   (node, children) => `<aside class="callout">${children}</aside>\n`,
//!   (node, children) => `#block(stroke: 1pt)[${children}]\n\n`, // optional Typst
//! );
//!
//! const html_body = renderer.render_html(astJson);
//! const typ_body  = renderer.render_typst(astJson);
//! ```
//!
//! Each `MarkplusRenderWasm` has its own plugin registry. A plugin registered
//! without a Typst callback falls back to the built-in Typst renderer.

use serde::Serialize;
use serde_json::Value;
use std::cell::RefCell;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

use crate::asset::SiteAsset;
use crate::plugin::{NodeKind, PluginRegistry, RenderCx, RenderPlugin, node_children};
use crate::target::Target;

/// Main wasm entry point for `markplus_render`.
#[wasm_bindgen]
pub struct MarkplusRenderWasm {
    plugins: PluginRegistry,
}

#[wasm_bindgen]
impl MarkplusRenderWasm {
    /// Construct the WASM renderer (with no plugins).
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<MarkplusRenderWasm, JsValue> {
        console_error_panic_hook::set_once();
        Ok(MarkplusRenderWasm {
            plugins: PluginRegistry::new(),
        })
    }

    /// Register a JS render plugin on this renderer.
    ///
    /// - `kind`: `"directive"`, `"fenced"` or `"widget"`; `name`: the node name.
    /// - `html_fn(node, children) -> string` renders HTML.
    /// - `typst_fn(node, children) -> string` renders Typst; when omitted the
    ///   built-in Typst renderer is used for this node.
    ///
    /// `node` is the AST node as a plain JS object; `children` is its
    /// `children` rendered for the same target (blocks for directives,
    /// inlines for widgets, `""` for fenced code). A plugin registered with
    /// the same kind and name replaces the previous one.
    pub fn register_js_plugin(
        &mut self,
        kind: &str,
        name: &str,
        html_fn: js_sys::Function,
        typst_fn: Option<js_sys::Function>,
    ) -> Result<(), JsValue> {
        let kind = NodeKind::parse(kind).ok_or_else(|| {
            JsValue::from_str(&format!(
                "unknown plugin kind {kind:?} (use \"directive\", \"fenced\" or \"widget\")"
            ))
        })?;
        self.plugins.register(Arc::new(JsPlugin {
            name: name.to_string(),
            kind,
            html_fn,
            typst_fn,
        }));
        Ok(())
    }

    /// Render HTML body from an AST `v2.0` block JSON array.
    pub fn render_html(&self, ast_json: JsValue) -> Result<String, JsValue> {
        let ast: Vec<Value> = serde_wasm_bindgen::from_value(ast_json)?;
        self.render(&ast, Target::Html)
    }

    /// Render Typst body from an AST `v2.0` block JSON array.
    pub fn render_typst(&self, ast_json: JsValue) -> Result<String, JsValue> {
        let ast: Vec<Value> = serde_wasm_bindgen::from_value(ast_json)?;
        self.render(&ast, Target::Typst)
    }

    /// Render HTML body from a full AST `v2.0` [`SiteAsset`] object (validates `schema.major == 2`).
    pub fn render_asset_html(&self, asset_json: JsValue) -> Result<String, JsValue> {
        let asset = parse_asset(asset_json)?;
        self.render(&asset.ast, Target::Html)
    }

    /// Render Typst body from a full AST `v2.0` [`SiteAsset`] object (validates `schema.major == 2`).
    pub fn render_asset_typst(&self, asset_json: JsValue) -> Result<String, JsValue> {
        let asset = parse_asset(asset_json)?;
        self.render(&asset.ast, Target::Typst)
    }
}

impl MarkplusRenderWasm {
    /// Render through this renderer's registry; the first JS plugin error
    /// (a throw or a non-string return) fails the whole render.
    fn render(&self, ast: &[Value], target: Target) -> Result<String, JsValue> {
        JS_PLUGIN_ERROR.with(|e| e.borrow_mut().take());
        let rendered = crate::render::render_ast(&self.plugins, ast, target);
        match JS_PLUGIN_ERROR.with(|e| e.borrow_mut().take()) {
            Some(err) => Err(err),
            None => Ok(rendered.body),
        }
    }
}

fn parse_asset(asset_json: JsValue) -> Result<SiteAsset, JsValue> {
    let val: Value = serde_wasm_bindgen::from_value(asset_json)?;
    SiteAsset::from_json_value(val).map_err(|e| JsValue::from_str(&e.to_string()))
}

thread_local! {
    /// First error raised by a JS plugin during the current render.
    static JS_PLUGIN_ERROR: RefCell<Option<JsValue>> = const { RefCell::new(None) };
}

fn record_js_error(err: JsValue) {
    JS_PLUGIN_ERROR.with(|e| {
        e.borrow_mut().get_or_insert(err);
    });
}

/// A [`RenderPlugin`] backed by JS callbacks.
struct JsPlugin {
    name: String,
    kind: NodeKind,
    html_fn: js_sys::Function,
    typst_fn: Option<js_sys::Function>,
}

// SAFETY: JS values can only be used on the thread that created them. The
// `wasm` build targets single-threaded wasm32 (no shared-memory atomics), so
// a `JsPlugin` never crosses threads; `RenderPlugin` only requires
// `Send + Sync` so native engines can be shared across threads.
unsafe impl Send for JsPlugin {}
unsafe impl Sync for JsPlugin {}

impl JsPlugin {
    fn callback(&self, target: Target) -> Option<&js_sys::Function> {
        match target {
            Target::Html => Some(&self.html_fn),
            Target::Typst => self.typst_fn.as_ref(),
        }
    }
}

impl RenderPlugin for JsPlugin {
    fn name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> NodeKind {
        self.kind
    }

    fn supports(&self, target: Target) -> bool {
        self.callback(target).is_some()
    }

    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        let Some(callback) = self.callback(cx.target()) else {
            return;
        };
        let children = match self.kind {
            NodeKind::Directive => cx.render_blocks_to_string(node_children(node)),
            NodeKind::Widget => cx.render_inlines_to_string(node_children(node)),
            NodeKind::Fenced => String::new(),
        };
        let node_js = match node.serialize(&serde_wasm_bindgen::Serializer::json_compatible()) {
            Ok(v) => v,
            Err(e) => return record_js_error(e.into()),
        };
        match callback.call2(&JsValue::NULL, &node_js, &JsValue::from_str(&children)) {
            Ok(ret) => match ret.as_string() {
                Some(s) => cx.push_str(&s),
                None => record_js_error(JsValue::from_str(&format!(
                    "JS plugin {}:{} must return a string",
                    self.kind, self.name
                ))),
            },
            Err(e) => record_js_error(e),
        }
    }
}
