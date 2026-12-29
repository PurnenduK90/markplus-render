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

//! Page rendering: a rendered body placed in a page template.
//!
//! Every page template receives:
//!
//! | Variable | Content |
//! |---|---|
//! | `meta` | the document's front matter (or none) |
//! | `toc` | `[{level, text, slug}]` headings |
//! | `body` | the rendered body (mark it `\| safe`) |
//! | `plugin_data` | document-level data from expand plugins |
//! | `theme` | merged theme variables (see [`crate::theme`]) |
//! | `assets` | `{css, js, preamble}`: theme assets first, then plugin assets |

use serde_json::json;

use crate::asset::SiteAsset;
use crate::engine::RenderEngine;
use crate::error::RenderError;
use crate::target::{Assets, Target};
use crate::theme::{DEFAULT_THEME, merge_variables, page_assets};

impl RenderEngine {
    /// Render `asset` for `target` with the page template of theme
    /// `theme_name` (resolved along its `extends` chain).
    pub fn render_with_theme(
        &self,
        asset: &SiteAsset,
        target: Target,
        theme_name: &str,
    ) -> Result<String, RenderError> {
        let theme = self.themes.resolve(theme_name, target)?;
        self.render_in_template(
            asset,
            target,
            &theme.assets,
            &theme.variables,
            &theme.page_template(),
        )
    }

    /// [`render_with_theme`](Self::render_with_theme) for [`Target::Html`].
    pub fn render_html_with_theme(
        &self,
        asset: &SiteAsset,
        theme_name: &str,
    ) -> Result<String, RenderError> {
        self.render_with_theme(asset, Target::Html, theme_name)
    }

    /// [`render_with_theme`](Self::render_with_theme) for [`Target::Typst`].
    pub fn render_typst_with_theme(
        &self,
        asset: &SiteAsset,
        theme_name: &str,
    ) -> Result<String, RenderError> {
        self.render_with_theme(asset, Target::Typst, theme_name)
    }

    /// Render `asset` for `target` into the named page template (loaded with
    /// `with_templates` / `build_with_templates`, or a theme template such as
    /// `@default/html/page.html.jinja`).
    ///
    /// The `theme` variables and theme assets are the engine's `default`
    /// theme's, so the bundled `templates/default/article.*` keep their
    /// styling; plugin assets follow.
    pub fn render_page(
        &self,
        asset: &SiteAsset,
        target: Target,
        template_name: &str,
    ) -> Result<String, RenderError> {
        let (assets, variables) = match self.themes.resolve(DEFAULT_THEME, target) {
            Ok(theme) => (theme.assets, theme.variables),
            Err(_) => Default::default(),
        };
        self.render_in_template(asset, target, &assets, &variables, template_name)
    }

    fn render_in_template(
        &self,
        asset: &SiteAsset,
        target: Target,
        theme_assets: &Assets,
        theme_variables: &serde_json::Map<String, serde_json::Value>,
        template_name: &str,
    ) -> Result<String, RenderError> {
        let rendered = self.render_body(asset, target)?;

        let ctx = json!({
            "meta": asset.meta,
            "toc": crate::context::build_toc(&asset.ast),
            "body": rendered.body,
            "plugin_data": asset.plugin_data,
            "theme": merge_variables(theme_variables, asset.meta.as_ref(), &self.theme_vars),
            "assets": page_assets(theme_assets, &rendered.assets),
        });

        let tmpl = self
            .env
            .get_template(template_name)
            .map_err(|e| RenderError::TemplateRender(e.to_string()))?;

        tmpl.render(ctx)
            .map_err(|e| RenderError::TemplateRender(e.to_string()))
    }

    pub fn render_html(
        &self,
        asset: &SiteAsset,
        template_name: &str,
    ) -> Result<String, RenderError> {
        self.render_page(asset, Target::Html, template_name)
    }

    pub fn render_typst_string(
        &self,
        asset: &SiteAsset,
        template_name: &str,
    ) -> Result<String, RenderError> {
        self.render_page(asset, Target::Typst, template_name)
    }

    /// Render into `dest`, choosing the output by extension (`.html`, `.typ`,
    /// `.pdf` with the `pdf` feature) and using the page template
    /// `template_name`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_to_file(
        &self,
        asset: &SiteAsset,
        template_name: &str,
        dest: &std::path::Path,
    ) -> Result<(), RenderError> {
        self.write_output(dest, |target| {
            self.render_page(asset, target, template_name)
        })
    }

    /// Like [`render_to_file`](Self::render_to_file), with theme `theme_name`.
    /// For `.pdf`, the theme's fonts are used (see `render_pdf_with_theme`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_to_file_with_theme(
        &self,
        asset: &SiteAsset,
        theme_name: &str,
        dest: &std::path::Path,
    ) -> Result<(), RenderError> {
        #[cfg(feature = "pdf")]
        if dest.extension().and_then(|e| e.to_str()) == Some("pdf") {
            let pdf = self.render_pdf_with_theme(asset, theme_name)?;
            return std::fs::write(dest, pdf).map_err(RenderError::from);
        }
        self.write_output(dest, |target| {
            self.render_with_theme(asset, target, theme_name)
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write_output(
        &self,
        dest: &std::path::Path,
        render: impl Fn(Target) -> Result<String, RenderError>,
    ) -> Result<(), RenderError> {
        let ext = dest.extension().and_then(|e| e.to_str()).unwrap_or("");
        let bytes = match ext {
            "html" => render(Target::Html)?.into_bytes(),
            "typ" => render(Target::Typst)?.into_bytes(),
            "pdf" => {
                #[cfg(feature = "pdf")]
                {
                    self.compile_pdf(&render(Target::Typst)?)?
                }
                #[cfg(not(feature = "pdf"))]
                {
                    let _ = render;
                    return Err(RenderError::TypstCompile(
                        "PDF output requires the `pdf` Cargo feature".into(),
                    ));
                }
            }
            other => {
                return Err(RenderError::Io(format!(
                    "unsupported output extension: {:?} (use .html, .typ, or .pdf)",
                    other
                )));
            }
        };
        std::fs::write(dest, bytes).map_err(RenderError::from)
    }
}
