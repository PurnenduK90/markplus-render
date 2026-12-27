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

//! Body rendering: AST blocks to an HTML or Typst fragment, plus the assets
//! the rendered nodes asked for. Page templates live in `page.rs`.

use serde_json::Value;

use crate::asset::SiteAsset;
use crate::engine::RenderEngine;
use crate::error::RenderError;
use crate::plugin::{PluginRegistry, RenderState};
use crate::target::{RenderedBody, Target};

impl RenderEngine {
    /// Render the body of `asset` for `target`, without a page template.
    ///
    /// Plugin nodes dispatch to this engine's [`PluginRegistry`]; the returned
    /// [`RenderedBody::assets`] holds the assets of the plugins the document
    /// actually used (each once, in first-use order).
    pub fn render_body(
        &self,
        asset: &SiteAsset,
        target: Target,
    ) -> Result<RenderedBody, RenderError> {
        asset.validate_schema()?;
        Ok(render_ast(&self.plugins, &asset.ast, target))
    }

    /// Render only the HTML body fragment for a `SiteAsset` without applying a page template.
    pub fn render_html_body(&self, asset: &SiteAsset) -> Result<String, RenderError> {
        self.render_body(asset, Target::Html).map(|r| r.body)
    }

    /// Render only the Typst body markup for a `SiteAsset` without applying a document template.
    pub fn render_typst_body(&self, asset: &SiteAsset) -> Result<String, RenderError> {
        self.render_body(asset, Target::Typst).map(|r| r.body)
    }
}

/// Render an AST block array for `target` with `plugins`, collecting the
/// assets of the plugins used.
pub(crate) fn render_ast(plugins: &PluginRegistry, ast: &[Value], target: Target) -> RenderedBody {
    let mut st = RenderState::new(plugins.clone(), target);
    let mut body = String::new();
    crate::blocks::render_document(ast, &mut st, &mut body);
    RenderedBody {
        body,
        assets: st.into_assets(),
    }
}
