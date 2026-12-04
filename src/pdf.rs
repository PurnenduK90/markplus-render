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

//! In-process PDF compilation of Typst source (native, `pdf` feature).
//!
//! Fonts, in order of precedence: the engine's fonts
//! (`RenderEngineBuilder::with_font_bytes`), then fonts passed for this
//! compilation (a theme's `typst/fonts/`, or `compile_pdf_with_fonts`), then
//! system fonts as a fallback. Remote Typst packages stay disabled unless
//! `with_remote_packages(true)`.

use typst::foundations::Bytes;
use typst::text::Font;

use crate::asset::SiteAsset;
use crate::engine::RenderEngine;
use crate::error::RenderError;

/// Parse every face in a font file (TTF/OTF, or a TTC/OTC collection).
pub(crate) fn parse_fonts(bytes: &[u8]) -> Result<Vec<Font>, RenderError> {
    let fonts: Vec<Font> = Font::iter(Bytes::new(bytes.to_vec())).collect();
    if fonts.is_empty() {
        return Err(RenderError::TypstCompile(
            "invalid font data: no font faces found".into(),
        ));
    }
    Ok(fonts)
}

impl RenderEngine {
    /// Compile Typst source to PDF bytes with the engine's and system fonts.
    pub fn compile_pdf(&self, typst_src: &str) -> Result<Vec<u8>, RenderError> {
        self.compile_pdf_with_warnings(typst_src)
            .map(|(pdf, _warnings)| pdf)
    }

    /// [`compile_pdf`](Self::compile_pdf), also returning Typst and
    /// placeholder-image warnings.
    pub fn compile_pdf_with_warnings(
        &self,
        typst_src: &str,
    ) -> Result<(Vec<u8>, Vec<String>), RenderError> {
        self.compile_with(typst_src, &[])
    }

    /// Compile Typst source to PDF bytes with extra `fonts` (TTF/OTF/TTC/OTC
    /// bytes), used after the engine's fonts and before system fonts.
    pub fn compile_pdf_with_fonts(
        &self,
        typst_src: &str,
        fonts: &[Vec<u8>],
    ) -> Result<Vec<u8>, RenderError> {
        let mut parsed = Vec::new();
        for bytes in fonts {
            parsed.extend(parse_fonts(bytes)?);
        }
        self.compile_with(typst_src, &parsed).map(|(pdf, _)| pdf)
    }

    /// Render `asset` with theme `theme_name`'s Typst page and compile it to
    /// PDF with the theme's fonts.
    pub fn render_pdf_with_theme(
        &self,
        asset: &SiteAsset,
        theme_name: &str,
    ) -> Result<Vec<u8>, RenderError> {
        let src = self.render_typst_with_theme(asset, theme_name)?;
        let fonts = self
            .theme_fonts
            .get(theme_name)
            .map(Vec::as_slice)
            .unwrap_or_default();
        self.compile_with(&src, fonts).map(|(pdf, _)| pdf)
    }

    fn compile_with(
        &self,
        typst_src: &str,
        extra_fonts: &[Font],
    ) -> Result<(Vec<u8>, Vec<String>), RenderError> {
        use std::sync::{Arc, Mutex};
        use typst::diag::Warned;
        use typst::layout::PagedDocument;
        use typst_as_lib::TypstEngine;

        let fallback_warnings = Arc::new(Mutex::new(Vec::new()));
        let fonts = self
            .fonts
            .iter()
            .chain(extra_fonts)
            .chain(pdf_support::cached_system_fonts())
            .cloned();
        let mut builder = TypstEngine::builder()
            .with_static_source_file_resolver([("main.typ", typst_src.to_string())])
            .add_file_resolver(pdf_support::MissingImageFallbackResolver {
                warnings: Arc::clone(&fallback_warnings),
            })
            .fonts(fonts);

        if self.allow_remote_packages {
            builder = builder.with_package_file_resolver();
        }

        let engine = builder.build();
        let warned: Warned<Result<PagedDocument, _>> = engine.compile("main.typ");

        let mut warnings: Vec<String> = fallback_warnings
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        warnings.extend(warned.warnings.iter().map(|w| w.message.to_string()));

        let document: PagedDocument = warned
            .output
            .map_err(|e| RenderError::TypstCompile(format!("{:?}", e)))?;

        if document.pages.is_empty() {
            return Err(RenderError::TypstCompile("document has no pages".into()));
        }

        let options = typst_pdf::PdfOptions::default();
        let pdf = typst_pdf::pdf(&document, &options)
            .map_err(|e| RenderError::TypstCompile(format!("{:?}", e)))?;
        Ok((pdf, warnings))
    }
}

mod pdf_support {
    use std::borrow::Cow;
    use std::sync::{Arc, Mutex, OnceLock};
    use typst::diag::{FileError, FileResult};
    use typst::foundations::Bytes;
    use typst::syntax::{FileId, Source};
    use typst::text::Font;
    use typst_as_lib::file_resolver::FileResolver;
    use typst_kit::fonts::FontSearcher;

    const PLACEHOLDER_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    const PLACEHOLDER_GIF: &[u8] = &[
        0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xFF, 0xFF, 0xFF, 0x21, 0xF9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2C, 0x00, 0x00,
        0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00, 0x3B,
    ];

    const PLACEHOLDER_JPEG: &[u8] = &[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x01, 0x00,
        0x48, 0x00, 0x48, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x03, 0x02, 0x02, 0x03, 0x02,
        0x02, 0x03, 0x03, 0x03, 0x03, 0x04, 0x03, 0x03, 0x04, 0x05, 0x08, 0x05, 0x05, 0x04, 0x04,
        0x05, 0x0A, 0x07, 0x07, 0x06, 0x08, 0x0C, 0x0A, 0x0C, 0x0C, 0x0B, 0x0A, 0x0B, 0x0B, 0x0D,
        0x0E, 0x12, 0x10, 0x0D, 0x0E, 0x11, 0x0E, 0x0B, 0x0B, 0x10, 0x16, 0x10, 0x11, 0x13, 0x14,
        0x15, 0x15, 0x15, 0x0C, 0x0F, 0x17, 0x18, 0x16, 0x14, 0x18, 0x12, 0x14, 0x15, 0x14, 0xFF,
        0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00, 0xFF, 0xC4, 0x00,
        0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x09, 0xFF, 0xC4, 0x00, 0x14, 0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xDA, 0x00, 0x08,
        0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0xD2, 0xCF, 0x20, 0xFF, 0xD9,
    ];

    const PLACEHOLDER_WEBP: &[u8] = &[
        0x52, 0x49, 0x46, 0x46, 0x1A, 0x00, 0x00, 0x00, 0x57, 0x45, 0x42, 0x50, 0x56, 0x50, 0x38,
        0x4C, 0x0D, 0x00, 0x00, 0x00, 0x2F, 0x00, 0x00, 0x00, 0x10, 0x07, 0x10, 0x11, 0x11, 0x88,
        0x88, 0xFE, 0x07, 0x00,
    ];

    const PLACEHOLDER_SVG: &[u8] =
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#;

    pub(crate) fn cached_system_fonts() -> &'static [Font] {
        static FONTS: OnceLock<Vec<Font>> = OnceLock::new();
        FONTS.get_or_init(|| {
            FontSearcher::new()
                .include_system_fonts(true)
                .search()
                .fonts
                .into_iter()
                .filter_map(|slot| slot.get())
                .collect()
        })
    }

    pub(crate) struct MissingImageFallbackResolver {
        pub(crate) warnings: Arc<Mutex<Vec<String>>>,
    }

    impl FileResolver for MissingImageFallbackResolver {
        fn resolve_binary(&self, id: FileId) -> FileResult<Cow<'_, Bytes>> {
            if id.package().is_some() {
                return Err(FileError::NotFound(
                    id.vpath().as_rootless_path().to_path_buf(),
                ));
            }
            let path = id.vpath().as_rootless_path();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let data = match ext.as_str() {
                "jpg" | "jpeg" => PLACEHOLDER_JPEG,
                "gif" => PLACEHOLDER_GIF,
                "webp" => PLACEHOLDER_WEBP,
                "svg" => PLACEHOLDER_SVG,
                "pdf" => {
                    return Err(FileError::NotFound(path.to_path_buf()));
                }
                _ => PLACEHOLDER_PNG,
            };
            if let Ok(mut guard) = self.warnings.lock() {
                guard.push(format!(
                    "missing image replaced with placeholder: {}",
                    path.display()
                ));
            }
            Ok(Cow::Owned(Bytes::new(data)))
        }

        fn resolve_source(&self, id: FileId) -> FileResult<Cow<'_, Source>> {
            Err(FileError::NotFound(
                id.vpath().as_rootless_path().to_path_buf(),
            ))
        }
    }
}
