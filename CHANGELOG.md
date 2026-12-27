# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-27

Templates and the Rust API changed. Tera templates written for 0.1.0 need to be rewritten.

### Added
- **Themes**: a folder or `ThemeBundle` with templates, CSS, JavaScript, Typst rules, fonts and variables; a theme can extend another one. `render_html_with_theme`, `render_typst_with_theme`, `render_pdf_with_theme` and `render_with_theme` use them.
- **Built-in themes**: `paper` and `docs` for HTML, `simple` and `report` for PDF (`themes::register_default_themes`), and the minimal `default`.
- **Render plugins**: `RenderPlugin` renders your own directives, widgets and fences, for HTML and Typst, with their CSS, JavaScript and Typst rules. Plugins belong to one engine. In WebAssembly, `register_js_plugin` adds one written in JavaScript.
- **Math**: LaTeX is typeset in HTML as MathML, without scripts, and in PDF, by the same parser. A formula that cannot be converted is shown as its source.
- **PDF images**: `PdfOptions` sets the folder that images are read from. A missing, remote or refused image becomes a placeholder and a warning; `compile_pdf_with_warnings` and the `*_with_options` functions return the warnings.
- **PDF fonts**: the `pdf-fonts` feature (default) embeds the fonts of the built-in themes, about 9 MB, so PDFs need no installed fonts. `with_font_bytes` adds your own.
- `render_html_body`, `render_typst_body` and `render_body` render without a page template.
- `PostProcessor` and `PostProcessPipeline` change the AST before rendering; `ImagePathRewriter` is one.
- Guides: `docs/usage.md`, `docs/themes.md` and `docs/template-context.md`.

### Changed
- Reads AST schema v2.0. `SiteAsset` is this crate's own type, read with `SiteAsset::from_json_str`; the crate no longer depends on `markplus_core`.
- Templates use MiniJinja (`*.html.jinja`, `*.typ.jinja`) instead of Tera (`*.tera`). `body` is the finished HTML or Typst, not a list of nodes to loop over.
- `RenderError::TeraRender` is now `TemplateRender`.
- PDF output is behind the `pdf` feature, which is on by default.
- Typst packages are not downloaded unless `with_remote_packages(true)` is set.
- Minimum supported Rust version declared: 1.89.

### Security
- HTML in a document is shown as text. Links with unsafe schemes such as `javascript:`, and attributes such as `onclick` and `style`, are removed.
- Document text and math cannot run Typst code.
- PDF images are read only from the image folder; `..` and symbolic links cannot leave it.

### Removed
- PDF output in WebAssembly (`WasmWorld`, `compile_pdf`, `compile_pdf_from_asset`). WebAssembly writes HTML and Typst source.
- Templates in the WebAssembly constructor: `new MarkplusRenderWasm()` takes no arguments, and `render_html` and `render_typst` return the body without a page.

## [0.1.0] - 2026-06-07

First release: HTML, Typst source and PDF from a `SiteAsset`, with Tera templates.
