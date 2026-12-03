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
//! const html_body = renderer.render_html(astJson);
//! const typ_body  = renderer.render_typst(astJson);
//! const md_body   = renderer.render_markdown(astJson);
//! ```

use serde_json::Value;
use wasm_bindgen::prelude::*;

use crate::asset::SiteAsset;

/// Main wasm entry point for `markplus_render`.
#[wasm_bindgen]
pub struct MarkplusRenderWasm;

#[wasm_bindgen]
impl MarkplusRenderWasm {
    /// Construct the WASM renderer.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<MarkplusRenderWasm, JsValue> {
        #[cfg(feature = "wasm")]
        console_error_panic_hook::set_once();
        Ok(MarkplusRenderWasm)
    }

    /// Render HTML body from an AST `v2.0` block JSON array.
    pub fn render_html(&self, ast_json: JsValue) -> Result<String, JsValue> {
        let ast: Vec<Value> = serde_wasm_bindgen::from_value(ast_json)?;
        let mut out = String::new();
        crate::blocks::render_html_document(&ast, &mut out);
        Ok(out)
    }

    /// Render Typst body from an AST `v2.0` block JSON array.
    pub fn render_typst(&self, ast_json: JsValue) -> Result<String, JsValue> {
        let ast: Vec<Value> = serde_wasm_bindgen::from_value(ast_json)?;
        let mut out = String::new();
        crate::blocks::render_typst_document(&ast, &mut out);
        Ok(out)
    }

    /// Render Markdown from an AST `v2.0` block JSON array.
    pub fn render_markdown(&self, ast_json: JsValue) -> Result<String, JsValue> {
        let ast: Vec<Value> = serde_wasm_bindgen::from_value(ast_json)?;
        let mut out = String::new();
        crate::blocks::render_markdown_document(&ast, &mut out);
        Ok(out)
    }

    /// Render HTML body from a full AST `v2.0` [`SiteAsset`] object (validates `schema.major == 2`).
    pub fn render_asset_html(&self, asset_json: JsValue) -> Result<String, JsValue> {
        let val: Value = serde_wasm_bindgen::from_value(asset_json)?;
        let asset =
            SiteAsset::from_json_value(val).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let mut out = String::new();
        crate::blocks::render_html_document(&asset.ast, &mut out);
        Ok(out)
    }

    /// Render Typst body from a full AST `v2.0` [`SiteAsset`] object (validates `schema.major == 2`).
    pub fn render_asset_typst(&self, asset_json: JsValue) -> Result<String, JsValue> {
        let val: Value = serde_wasm_bindgen::from_value(asset_json)?;
        let asset =
            SiteAsset::from_json_value(val).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let mut out = String::new();
        crate::blocks::render_typst_document(&asset.ast, &mut out);
        Ok(out)
    }

    /// Render Markdown from a full AST `v2.0` [`SiteAsset`] object (validates `schema.major == 2`).
    pub fn render_asset_markdown(&self, asset_json: JsValue) -> Result<String, JsValue> {
        let val: Value = serde_wasm_bindgen::from_value(asset_json)?;
        let asset =
            SiteAsset::from_json_value(val).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let mut out = String::new();
        crate::blocks::render_markdown_document(&asset.ast, &mut out);
        Ok(out)
    }
}
