# markplus_render

HTML, Typst, and PDF renderer for the [MarkPlus](https://github.com/PurnenduK90/markplus-core) ecosystem.

Consumes a standalone AST `v2.0` [`SiteAsset`](https://github.com/PurnenduK90/markplus-render/blob/main/src/asset.rs) (wire format defined by `markplus-ast.v2.0.schema.json`) with **no dependency on `markplus_core`**, and emits:

| Target | How |
|---|---|
| **HTML** | AST `v2.0` → MiniJinja `*.html.jinja` template (or body fragment) → `.html` string |
| **Typst source** | AST `v2.0` → MiniJinja `*.typ.jinja` template (or body markup) → `.typ` string |
| **PDF (native)** | Typst source → `typst-as-lib` (`pdf` feature) → `%PDF-` bytes |

**Guides:** [usage](https://github.com/PurnenduK90/markplus-render/blob/main/docs/usage.md) · [template context](https://github.com/PurnenduK90/markplus-render/blob/main/docs/template-context.md) · [built-in themes](https://github.com/PurnenduK90/markplus-render/blob/main/docs/themes.md) · [creating a theme](https://github.com/PurnenduK90/markplus-themes/blob/main/docs/creating-a-theme.md) · [creating a plugin](https://github.com/PurnenduK90/markplus-oss/blob/main/docs/creating-a-plugin.md)

## Quick start

```rust
use markplus_render::{RenderEngine, SiteAsset};

let asset = SiteAsset::from_json_str(ast_json)?;
let engine = RenderEngine::builder().build()?; // built-in `default` theme + templates/ dir

let html      = engine.render_html(&asset, "default/article.html.jinja")?;
let typst_src = engine.render_typst_string(&asset, "default/article.typ.jinja")?;
#[cfg(feature = "pdf")]
let (pdf_bytes, warnings) = engine.compile_pdf_with_warnings(&typst_src)?;
```

## Feature flags

| Feature | Default | Description |
|---|---|---|
| `pdf` | ✓ | Enables Typst-to-PDF compilation via `typst` / `typst-as-lib` (native only) |
| `pdf-fonts` | ✓ | Embeds the open-source fonts the built-in PDF themes name (about 9 MB), so PDFs need no host fonts |
| `wasm` | off | Adds `wasm-bindgen` exports cleanly without Typst/font/FS overhead (`--no-default-features --features wasm`) |

## Themes & PDF

A **theme** supplies the page template and the styling of the basic elements,
with one set per target: CSS/JS for HTML, `#set`/`#show` rules (a Typst
preamble) and fonts for Typst/PDF. Plugins render their own nodes on top and
add their assets **after** the theme's (deduplicated).

The themes `paper`, `docs` (HTML), `simple` and `report` (PDF) are
[built in](https://github.com/PurnenduK90/markplus-render/blob/main/docs/themes.md), so an engine works with no
templates or themes directory. `register_default_themes` adds them; without it
an engine has only the minimal `default` theme:

```rust
use markplus_render::themes::register_default_themes;

let engine = register_default_themes(RenderEngine::builder())
    .with_themes_dir("themes")              // native: <dir>/<name>/theme.toml ...
    .with_theme_bundle(my_bundle)           // or register in memory (also WASM)
    .with_theme_variable("accent", "#c00")  // engine-wide override
    .build()?;

let html = engine.render_html_with_theme(&asset, "paper")?;
let typ  = engine.render_typst_with_theme(&asset, "simple")?;
let page = engine.render_with_theme(&asset, Target::Html, "paper")?;
#[cfg(feature = "pdf")]
let pdf  = engine.render_pdf_with_theme(&asset, "report")?;   // theme fonts included
```

### Theme directory layout

```text
<themes_dir>/<name>/
├── theme.toml               name, description, version, extends, [variables]
├── html/
│   ├── page.html.jinja      page template
│   ├── **/*.jinja           partials (include them by relative name)
│   ├── **/*.css             -> assets.css, sorted by path
│   └── **/*.js              -> assets.js,  sorted by path
└── typst/
    ├── page.typ.jinja       page template
    ├── **/*.jinja           partials
    ├── **/*.typ             -> assets.preamble, sorted by path
    └── fonts/*.{ttf,otf,ttc,otc}
```

```toml
name = "paper"              # defaults to the directory name
description = "A clean article theme"
version = "1.0.0"
extends = "default"         # optional: inherit pages, partials, assets, fonts

[variables]
accent = "#1565c0"
```

See [`themes/default/`](https://github.com/PurnenduK90/markplus-render/tree/main/themes/default) for a complete example. Theme
templates are namespaced as `@<theme>/<target>/<path>` (e.g.
`@default/html/page.html.jinja`), so two themes never collide; inside a theme,
relative names resolve within the same theme set. With `extends`, a child's
file replaces the parent's file of the same path, variables merge (child wins),
and assets/fonts are the parent's followed by the child's.

### Template context

| Variable | Content |
|---|---|
| `meta`, `toc`, `body`, `plugin_data` | front matter, headings, rendered body (`\| safe`), data from expand plugins |
| `theme` | merged variables: theme `[variables]` → document `theme:` table → `with_theme_variable` (later wins) |
| `assets` | `css`, `js`, `preamble`: theme assets first, then plugin assets |

The default theme exposes its variables as CSS custom properties (`--mp-<name>`)
and as the Typst dictionary `mp-theme`, which its CSS and preamble read.

A document can set any variable through its `theme:` table, so treat them as
untrusted. Write them into `<style>` as
`--mp-{{ key | css_ident }}: {{ theme[key] | css_value }};`. `css_ident` keeps
only `a-z0-9-`; `css_value` turns any value that could leave its declaration
(`< > { } ; \ @`, control characters, `url(`, `expression(`, comments) into
`initial`, so `var(--mp-x, fallback)` uses its fallback. In Typst, use
`safe_typst_str` inside a string literal.

### Template-name API (backward compatible)

`render_html(asset, name)`, `render_typst_string(asset, name)` and
`render_to_file(asset, name, dest)` render a named template loaded with
`with_templates(dir)` (default `templates/`) or `build_with_templates(map)`,
using the `default` theme's variables and assets. The bundled
`templates/default/article.{html,typ}.jinja` are the default theme's pages.

### PDF fonts

With the `pdf` feature (native only), Typst is compiled in-process. Fonts are
looked up in this order: engine fonts (`with_font_bytes(Vec<u8>)`), then the
theme's `typst/fonts/` (or the `fonts` passed to
`compile_pdf_with_fonts(src, &fonts)`), then system fonts, then the embedded
ones (`pdf-fonts` feature). `compile_pdf` / `compile_pdf_with_warnings` have no
theme, so they skip the second step. Without `pdf-fonts`, math needs a math
font on the system or in the engine.
Remote Typst packages stay disabled unless `with_remote_packages(true)`.

Images in PDFs are read from an image directory, usually the document's:

```rust
use markplus_render::PdfOptions;

let options = PdfOptions::default().with_image_root("docs/");
let (pdf, warnings) = engine.render_pdf_with_options(&asset, "simple", &options)?;
// or engine.compile_pdf_with_options(&typst_src, &options)

// Project root, document in a subfolder: `fig.png` is `book/fig.png`,
// `../shared/p.png` is `shared/p.png`.
let options = PdfOptions::default()
    .with_image_root("project/")
    .with_image_base("project/book/");
```

Only image files (`png`, `jpg`/`jpeg`, `gif`, `webp`, `svg`) under the root
are read; paths are canonicalised, so `..` and symlinks cannot leave it. A
base outside the root is ignored (paths resolve from the root).
Without a root, or for a missing, remote or refused image, a 1×1
placeholder is used and a `missing image replaced with placeholder: …`
warning returned. `render_pdf_with_theme` and `compile_pdf` have no image
root.

## Plugins

A render plugin renders its own AST nodes on top of the built-in renderers. Plugins are registered **per engine**: two engines never share plugins, and there is no global registry.

| `NodeKind` | AST node | Matched by |
|---|---|---|
| `Directive` | block `directive` (`:::name`) | `name` |
| `Fenced` | block `fenced` code | `name` (the info-string language) |
| `Widget` | inline `widget` (`:name[...]`) | `name` |

A plugin provides one render set per `Target` (`Html`, `Typst`). `supports(target)` says which targets it renders; for any other target the built-in renderer handles the node. `assets(target)` lists the page resources it needs (HTML `css` / `js`, Typst `preamble`); they are added to `RenderedBody::assets`, and so to the page template's `assets`, once per plugin actually used in the document.

```rust
use std::sync::Arc;
use markplus_render::{Assets, NodeKind, RenderCx, RenderEngine, RenderPlugin, Target};
use markplus_render::plugin::node_children;
use serde_json::Value;

struct Note;

impl RenderPlugin for Note {
    fn name(&self) -> &str { "note" }
    fn kind(&self) -> NodeKind { NodeKind::Directive }
    fn supports(&self, target: Target) -> bool { target == Target::Html } // Typst: built-in
    fn render(&self, node: &Value, cx: &mut RenderCx<'_>) {
        cx.push_str("<aside class=\"note\">\n");
        cx.render_blocks(node_children(node)); // nested plugins, heading IDs, footnotes still work
        cx.push_str("</aside>\n");
    }
    fn assets(&self, _target: Target) -> Assets {
        let mut a = Assets::default();
        a.push_css(".note { border-left: 3px solid teal; }");
        a
    }
}

let engine = RenderEngine::builder()
    .with_plugin(Arc::new(Note))      // or .with_plugins([...])
    .build()?;
let page = engine.render_html(&asset, "default/article.html.jinja")?; // `assets.css` holds the note CSS
```

`RenderCx` is what a plugin renders into: `target()`, `push_str` / `out()` / `write!`, `assets_mut()` for node-dependent assets, and `render_blocks` / `render_inlines` (or the `*_to_string` variants) to render child nodes through the same engine.

**WASM:** each `MarkplusRenderWasm` holds its own registry. `register_js_plugin(kind, name, htmlFn, typstFn?)` adds a JS plugin; each callback receives `(node, children)` (the node as a plain object, its children already rendered for that target) and returns a string. Without `typstFn` the built-in Typst renderer is used. A callback that throws or returns a non-string fails the render call.

**Trust:** plugin output is inserted verbatim; escaping untrusted node content is the plugin's job.

## Safety & Trust Model

- **URL sanitization & percent-encoding:** All `link` (`href`) and `image` (`src`) destinations are filtered against unsafe schemes (`javascript:`, `vbscript:`, unsafe `data:`) and percent-encoded cleanly for HTML attributes (`data:image/{png,jpeg,jpg,gif,webp}` is allowed only on `<img>`).
- **Attribute allowlisting:** Standard HTML nodes (`heading`, `link`, `image`) restrict unprefixed keys in `attrs` to an explicit safe allowlist (`data-*`, `aria-*`, `lang`, `dir`, `role`, `hidden`, `tabindex`, `title`, plus `target`/`rel`/`hreflang`/`type`/`download`/`referrerpolicy` on `<a>` and `width`/`height`/`loading`/`decoding`/`fetchpriority`/`referrerpolicy` on `<img>`). Event handlers (`on*`), `style`, `srcdoc`, and unapproved keys are stripped. Extension elements (`directive`, `widget`, `fenced`) emit author attributes under the `data-*` namespace.
- **No raw HTML:** HTML written in a document (`raw_html` / `html_block`) is escaped and shown as text, never emitted as markup, so a document cannot add scripts or elements to the page. Comments are dropped. Typst output omits all of it. Elements beyond Markdown come from render plugins.
- **Math:** HTML and PDF read LaTeX with the same parser. Formulas are limited in length and nesting and may not define macros; one that cannot be converted is shown as its escaped source. The generated MathML is checked against a list of allowed elements, attributes and sizes.
- **Typst & PDF compilation hardening:**
  - Remote `@preview` / `@local` Typst package fetching is **disabled by default** (`RenderEngineBuilder::with_remote_packages(false)`).
  - Typst math is written from the parsed formula, with all punctuation escaped and all text in strings, so untrusted math cannot break out of `$ ... $` or execute Typst code.
  - PDF images are read only from `PdfOptions::image_root` (image extensions only, canonicalised, never outside the root); missing, remote or refused images compile with in-memory placeholders and are reported as warnings (`compile_pdf_with_warnings`, `*_with_options`).

## HTML & Typst Rendering Conventions

These deliberate output choices distinguish `markplus_render` from vanilla CommonMark HTML output:

- **Automatic unique heading IDs:** Headings without an explicit `id` derive a slug (`my-heading`), deduplicated identically across the table of contents (`build_toc`) and rendered `<hN id="...">` elements (`foo`, `foo-1`, `foo-2`, ...).
- **Footnotes:** HTML renders footnotes in place where defined, displays the original label (`[label]`), and allocates collision-free `fn-*` / `fnref-*` IDs. Typst resolves referenced footnotes inline via `#footnote[...]` and omits unreferenced definitions.
- **GFM alerts & task lists:** Alerts emit `<blockquote class="<kind>">` without an auto-injected title element; task-list checkboxes emit `class="task-list-item-checkbox"`.
- **Math:** HTML renders inline/block math as MathML inside `<span class="math-inline" data-math="...">` / `<p class="math-block" data-math="...">`, where `data-math` holds the LaTeX source. The few styles it needs are added to `assets.css`. A formula that cannot be converted is shown as its source with the `$` / `$$` delimiters. MathML uses the reader's math font (Cambria Math on Windows, STIX Two Math on macOS); some Linux systems have none installed.
- **Task lists:** an item that starts with a checkbox is `<li class="task-list-item">`, so a theme can hide its bullet.

## License

Apache-2.0
