# markplus_render

HTML, Typst, Markdown, and PDF renderer for the [MarkPlus](https://github.com/PurnenduK90/markplus-core) ecosystem.

Consumes a standalone AST `v2.0` [`SiteAsset`](src/asset.rs) (wire format defined by `markplus-ast.v2.0.schema.json`) with **no dependency on `markplus_core`**, and emits:

| Target | How |
|---|---|
| **HTML** | AST `v2.0` → MiniJinja `*.html.jinja` template (or body fragment) → `.html` string |
| **Typst source** | AST `v2.0` → MiniJinja `*.typ.jinja` template (or body markup) → `.typ` string |
| **Markdown** | AST `v2.0` → MarkPlus Markdown `.md` string |
| **PDF (native)** | Typst source → `typst-as-lib` (`pdf` feature) → `%PDF-` bytes |

## Quick start

```rust
use markplus_render::{RenderEngine, SiteAsset};

let asset = SiteAsset::from_json_str(ast_json)?;
let engine = RenderEngine::builder().build()?; // loads templates/ dir

let html      = engine.render_html(&asset, "default/article.html.jinja")?;
let typst_src = engine.render_typst_string(&asset, "default/article.typ.jinja")?;
let markdown  = engine.render_markdown(&asset)?;
#[cfg(feature = "pdf")]
let (pdf_bytes, warnings) = engine.compile_pdf_with_warnings(&typst_src)?;
```

## Feature flags

| Feature | Default | Description |
|---|---|---|
| `pdf` | ✓ | Enables Typst-to-PDF compilation via `typst` / `typst-as-lib` (native only) |
| `wasm` | off | Adds `wasm-bindgen` exports cleanly without Typst/font/FS overhead (`--no-default-features --features wasm`) |

## Template directory

Default templates live in `templates/default/`:

```text
templates/
└── default/
    ├── article.html.jinja   ← HTML article
    └── article.typ.jinja    ← Typst article (→ PDF)
```

Override at runtime:

```rust
let engine = RenderEngine::builder()
    .with_templates(Path::new("/my/custom/templates"))
    .build()?;
```

## Safety & Trust Model

- **URL sanitization & percent-encoding:** All `link` (`href`) and `image` (`src`) destinations are filtered against unsafe schemes (`javascript:`, `vbscript:`, unsafe `data:`) and percent-encoded cleanly for HTML attributes (`data:image/{png,jpeg,jpg,gif,webp}` is allowed only on `<img>`).
- **Attribute allowlisting:** Standard HTML nodes (`heading`, `link`, `image`) restrict unprefixed keys in `attrs` to an explicit safe allowlist (`data-*`, `aria-*`, `lang`, `dir`, `role`, `hidden`, `tabindex`, `title`, plus `target`/`rel`/`hreflang`/`type`/`download`/`referrerpolicy` on `<a>` and `width`/`height`/`loading`/`decoding`/`fetchpriority`/`referrerpolicy` on `<img>`). Event handlers (`on*`), `style`, `srcdoc`, and unapproved keys are stripped. Extension elements (`directive`, `widget`, `fenced`) emit author attributes under the `data-*` namespace.
- **Raw HTML passthrough (`raw_html` / `html_block`):** When an AST carries raw HTML blocks or spans (from Compat-mode Markdown parsing), `markplus_render` passes them through to HTML verbatim (omitting them cleanly from Typst output). When rendering untrusted documents in HTML contexts, strip `raw_html`/`html_block` nodes from the AST or run an HTML sanitizer downstream.
- **Typst & PDF compilation hardening:**
  - Remote `@preview` / `@local` Typst package fetching is **disabled by default** (`RenderEngineBuilder::with_remote_packages(false)`).
  - Typst math expressions go through a bounded LaTeX-to-Typst translator with balanced-delimiter checks and `#raw(...)` fallback so untrusted math cannot break out of `$ ... $` or execute Typst code.
  - Missing local/remote images compile safely via in-memory placeholders and report warnings via `compile_pdf_with_warnings`.

## HTML & Typst Rendering Conventions

These deliberate output choices distinguish `markplus_render` from vanilla CommonMark HTML output:

- **Automatic unique heading IDs:** Headings without an explicit `id` derive a slug (`my-heading`), deduplicated identically across the table of contents (`build_toc`) and rendered `<hN id="...">` elements (`foo`, `foo-1`, `foo-2`, ...).
- **Footnotes:** HTML renders footnotes in place where defined, displays the original label (`[label]`), and allocates collision-free `fn-*` / `fnref-*` IDs. Typst resolves referenced footnotes inline via `#footnote[...]` and omits unreferenced definitions.
- **GFM alerts & task lists:** Alerts emit `<blockquote class="<kind>">` without an auto-injected title element; task-list checkboxes emit `class="task-list-item-checkbox"`.
- **Math:** HTML renders inline/block math as `<span class="math-inline" data-math="...">` / `<p class="math-block" data-math="...">` while keeping `$` / `$$` delimiters visible for downstream math libraries.

## License

Apache-2.0
