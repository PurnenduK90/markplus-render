# markplus_render usage guide

`markplus_render` turns a MarkPlus AST (`v2.0`, produced by `markplus_core`)
into HTML, Typst source, or PDF. This guide covers using the engine. Related
docs:

- [README](../README.md): overview, theme layout, plugin API, safety model;
- [template-context.md](template-context.md): what page templates receive;
- [themes.md](themes.md): the built-in themes and their variables;
- [creating-a-theme.md](https://github.com/PurnenduK90/markplus-themes/blob/main/docs/creating-a-theme.md);
- [creating-a-plugin.md](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/creating-a-plugin.md).

If you don't need control over each step, the `markplus` crate's `Pipeline`
does parsing, plugins, themes and rendering in one call.

## How rendering works

```mermaid
flowchart TD
  ast["SiteAsset (AST)"] -->|"body renderers + your RenderPlugins<br/>(per target: HTML or Typst)"| body["body string + plugin assets"]
  body -->|"theme page template (MiniJinja)<br/>meta, toc, body, theme, assets"| html["HTML page"]
  body -->|"theme page template (MiniJinja)"| typ["Typst source"]
  typ -->|"pdf feature"| pdf["PDF bytes"]
```

## 1. Build an engine

```rust
use markplus_render::{RenderEngine, SiteAsset};

let engine = RenderEngine::builder().build_with_templates(Default::default())?;
```

The minimal `default` theme is always there. Common builder options:

| Builder method | Does |
|---|---|
| `with_themes_dir(dir)` | Load every `<dir>/<name>/theme.toml` theme (native) |
| `with_theme_bundle(bundle)` | Register a theme built in memory (also WASM) |
| `with_theme_variable(key, value)` | Override a theme variable for every render |
| `with_plugin(arc)` / `with_plugins(iter)` | Register render plugins (per engine; no global registry) |
| `with_templates(dir)` | Directory for the template-name API (default `templates/`) |
| `with_font_bytes(bytes)` | Extra font for PDF |
| `with_remote_packages(true)` | Allow Typst `@preview` packages (off by default) |
| `build()` / `build_with_templates(map)` | Build; `build` also loads `with_templates`' directory |

With the built-in themes, and the everyday plugins from the `markplus` crate:

```rust
let builder = markplus_render::themes::register_default_themes(RenderEngine::builder());
let engine = markplus::plugins::register_default_render_plugins(builder)
    .build_with_templates(Default::default())?;
```

## 2. Load an AST

```rust
let asset = SiteAsset::from_json_str(&json)?;     // or from_json_value(value)
```

The JSON is what `markplus_core` produces (`mpc core notes.md`). The schema
major version must be 2.

## 3. Render

| Call | Returns |
|---|---|
| `engine.render_html_with_theme(&asset, "paper")` | Full HTML page |
| `engine.render_typst_with_theme(&asset, "simple")` | Full Typst source |
| `engine.render_with_theme(&asset, Target::Html, name)` | Either, by target |
| `engine.render_body(&asset, Target::Html)` | Just the body and plugin assets (`RenderedBody`), no page |
| `engine.render_to_file_with_theme(&asset, name, path)` | Writes the page; target from the extension |
| `engine.render_html(&asset, "blog/post.html.jinja")` | A named template from `with_templates` |

## 4. PDF (`pdf` feature, native)

```rust
use markplus_render::PdfOptions;

let pdf = engine.render_pdf_with_theme(&asset, "simple")?;

// With images from a directory, and the warnings:
let options = PdfOptions::default()
    .with_image_root("project/")        // images may come from anywhere under here
    .with_image_base("project/book/");  // relative paths start here
let (pdf, warnings) = engine.render_pdf_with_options(&asset, "simple", &options)?;
```

From Typst source you made yourself: `compile_pdf(src)`,
`compile_pdf_with_warnings(src)`, `compile_pdf_with_options(src, &options)`,
`compile_pdf_with_fonts(src, &fonts)`.

- **Fonts:** the engine's fonts first, then the theme's `typst/fonts/`, then
  system fonts. `register_default_themes` adds embedded fonts
  (feature `pdf-fonts`), so PDFs don't depend on the host.
- **Images:** only image files under the image root are read; anything else
  (missing, remote, outside the root) becomes a placeholder plus a warning.
  Without `PdfOptions`, every image is a placeholder.

## 5. Adjust the AST before rendering

`PostProcessPipeline` runs `PostProcessor`s over the asset, e.g.
`ImagePathRewriter` to rewrite image paths for a deployment. Changes
that need data, checks or other files belong in an `ExpandPlugin` of the
`markplus` crate instead.

## 6. WebAssembly

```bash
wasm-pack build --target web --release --no-default-features --features wasm
```

```js
import init, { MarkplusRenderWasm } from "./pkg/markplus_render.js";
await init();

const renderer = new MarkplusRenderWasm();
renderer.register_js_plugin("widget", "kbd", (node, children) => `<kbd>${children}</kbd>`);

const asset = JSON.parse(get_document_json(markdown));   // from markplus_core's wasm package
const bodyHtml = renderer.render_asset_html(asset);
const bodyTypst = renderer.render_asset_typst(asset);
```

| Method | Does |
|---|---|
| `new MarkplusRenderWasm()` | A renderer with no plugins |
| `register_js_plugin(kind, name, htmlFn, typstFn?)` | Add a JS plugin (`"directive"`, `"widget"` or `"fenced"`); `htmlFn(node, children)` returns a string |
| `render_asset_html(asset)` / `render_asset_typst(asset)` | Body for a full `SiteAsset` |
| `render_html(blocks)` / `render_typst(blocks)` | Body for a bare AST block array |

The WASM build renders bodies only: no themes, page templates or PDF. Put
the body into your own page.

## 7. Feature flags

| Feature | Default | Adds |
|---|---|---|
| `pdf` | yes | Typst-to-PDF compilation (native only) |
| `wasm` | no | `MarkplusRenderWasm` (use with `--no-default-features`) |

```toml
markplus_render = "0.2"                                                  # native, with PDF
markplus_render = { version = "0.2", default-features = false }          # HTML + Typst only
markplus_render = { version = "0.2", default-features = false, features = ["wasm"] }
```

## 8. Errors

Every call returns `Result<_, RenderError>`:

| Variant | Means |
|---|---|
| `TemplateRender` | A template failed to load or render (the message names the theme and file) |
| `TypstCompile` | Typst source did not compile to PDF |
| `Io` | Reading or writing a file failed |
| `InvalidContext` | Bad input: AST JSON, `theme.toml`, an unknown theme, a theme lacking the target |
