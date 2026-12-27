# Built-in themes

`markplus_render` embeds these themes, so they need no files at run time, also
in WASM builds:

| Theme | Target | Extends | Look |
|---|---|---|---|
| `paper` | HTML | – | Clean single-column article: serif body, title header, optional inline contents, print styles. No JavaScript. |
| `docs` | HTML | `paper` | Documentation: sticky sidebar contents with the current section highlighted, nested entries collapsible, a drawer on narrow screens. |
| `simple` | Typst/PDF | – | Clean single-column PDF: title block, page numbers, optional contents. |
| `report` | Typst/PDF | `simple` | Formal report: cover, contents, running headers and footers, numbered headings, each chapter on a new page. |
| `default` | both | – | Minimal; what an engine has before any other theme is registered. |

With `mpc`, choose one with `--theme` (HTML) or `--pdf-theme` (PDF).

## From Rust

```rust
use markplus_render::{RenderEngine, themes};

let engine = themes::register_default_themes(RenderEngine::builder())
    .with_theme_variable("accent", "#0b7a75")      // optional, for every render
    .build()?;

let html = engine.render_html_with_theme(&asset, "docs")?;
let pdf  = engine.render_pdf_with_theme(&asset, "report")?;   // feature `pdf`
```

- `register_default_themes` adds all four and, with `pdf` and `pdf-fonts`,
  their fonts for every theme of the engine.
- `themes::theme_chain("docs")` gives one theme and its parents, to register
  only those. `themes::with_fallback_fonts(bundle)` puts the fonts in one theme
  instead of the whole engine.
- `themes::themes_dir()` is the folder with their sources, to copy from.

## Your own themes

A theme is a folder that `--themes-dir` or `with_themes_dir` loads. It can
extend a built-in theme and change only what it needs. See
[creating a theme](https://github.com/PurnenduK90/markplus-themes/blob/main/docs/creating-a-theme.md)
and the [`markplus-themes`](https://github.com/PurnenduK90/markplus-themes) collection, which has
examples and a sample document to test with.

## Variables

Variables come from `theme.toml`, then the document's front-matter `theme:`
table, then `with_theme_variable` (later wins):

```yaml
---
title: Quarterly report
theme:
  accent: "#0b7a75"
  show_toc: false
---
```

### HTML (`paper`, `docs`)

Strings and numbers become CSS custom properties `--mp-<name>` (underscores →
dashes); `<` is stripped, so a value cannot close the `<style>` element.
Booleans are template switches only.

| Variable | `paper` | `docs` | Meaning |
|---|---|---|---|
| `lang` | `en` | (paper) | `<html lang>` |
| `max_width` | `42rem` | `48rem` | content measure |
| `font_size`, `line_height` | `1.0625rem`, `1.7` | `1rem`, `1.65` | body text |
| `body_font`, `heading_font` | Charter / Georgia serif stack | system-ui sans stack | CSS font lists |
| `mono_font` | ui-monospace stack | (paper) | code |
| `text_color`, `muted_color`, `background` | `#1d1d1f`, `#6b6b70`, `#fdfdfb` | `#1f2328`, `#59636e`, `#ffffff` | colours |
| `accent`, `rule_color`, `code_background` | `#9c2f2f`, `#e4e2dc`, `#f4f2ee` | `#0969da`, `#d1d9e0`, `#f6f8fa` | links, rules, code |
| `show_toc` | `false` | – | paper: inline contents above the body |
| `toc_title` | `Contents` | `On this page` | contents heading / sidebar label |
| `footer` | `""` | (paper) | footer line (plain text) |
| `sidebar_width`, `sidebar_background` | – | `17rem`, `#f6f8fa` | sidebar |
| `toc_depth` | – | `3` | deepest heading level in the sidebar |
| `collapse_depth` | – | `2` | entries deeper than this start collapsed (the current branch is always open) |
| `site_name` | – | `""` | sidebar title (default: document title) |

### Typst/PDF (`simple`, `report`)

Variables reach Typst as the `mp-theme` dictionary with their types kept, read
through helpers (`mp-str`, `mp-bool`, `mp-int`, `mp-length`, `mp-color`,
`mp-fonts`, `mp-lang`) that fall back to the default on an invalid value
(e.g. `margin: lots`) instead of failing the compile. Lengths take
`pt|mm|cm|in|em` (a bare number is points); colours are hex (`#rgb`,
`#rrggbb`, ...); font variables are comma-separated lists, always followed by
the embedded fonts.

| Variable | `simple` | `report` | Meaning |
|---|---|---|---|
| `lang` | `en` | (simple) | text language (2–3 letters) |
| `paper`, `margin` | `a4`, `2.4cm` | (simple), `2.5cm` | page (`paper` is a Typst paper name) |
| `page_numbers` | `true` | – | simple: page number in the footer |
| `font_size`, `leading`, `justify` | `11pt`, `0.68em`, `true` | (simple) | body text |
| `body_font`, `heading_font` | `Libertinus Serif` | `New Computer Modern` | fonts |
| `mono_font` | `DejaVu Sans Mono` | (simple) | code |
| `text_color`, `accent`, `muted_color`, `code_background` | `#1d1d1f`, `#7a2a2a`, `#6b6b70`, `#f4f2ee` | accent `#1f3a5f` | colours |
| `heading_numbering` | `""` (none) | `1.1` | Typst numbering pattern |
| `show_toc`, `toc_title`, `toc_depth` | `false`, `Contents`, `3` | `true`, `Contents`, `3` | contents |
| `cover`, `organization` | – | `true`, `""` | cover page (needs a `title`), line above the title |
| `running_header`, `footer_text` | – | `true`, `""` | header (title / current chapter), footer text left of the page number |
| `chapter_breaks` | – | `true` | each level-1 heading starts a new page |

The page templates also read the front matter: `title`, `subtitle`, `author`,
`date`, `description`, `tags`.

## Features

| Feature | Default | What it does |
|---|---|---|
| `pdf` | yes | Enables `markplus_render/pdf`: in-process Typst → PDF (native only). |
| `pdf-fonts` | yes | Adds `typst-assets` (`fonts`): `default_fallback_fonts()`; `register_default_themes` passes them to the engine when `pdf` is on. Pure data, also builds for wasm32. |

- Native default (`pdf` + `pdf-fonts`): PDFs need no host fonts.
- WASM / editor: `--no-default-features` (HTML themes and Typst sources;
  `cargo clippy --target wasm32-unknown-unknown --no-default-features`).
- `--no-default-features --features pdf`: PDF without the ~5 MB of embedded
  fonts; the PDF themes then fall back to system fonts (with Typst warnings
  if a named family is missing).

## Fonts and licences

`pdf-fonts` uses the fonts that ship in the `typst-assets` crate (0.14, the
same version as `markplus_render`'s Typst 0.14); no font files are committed
here. All are free to embed in documents:

| Family (Typst name) | Files | Licence |
|---|---|---|
| Libertinus Serif | Regular, Italic, Semibold, Semibold Italic, Bold, Bold Italic | SIL Open Font License 1.1 |
| New Computer Modern, New Computer Modern Math | NewCM10 Regular/Italic/Bold/Bold Italic, NewCMMath Regular/Book/Bold | GUST Font License |
| DejaVu Sans Mono | Regular, Oblique, Bold, Bold Oblique | Bitstream Vera licence (DejaVu changes public domain) |

The full licence texts are in the `NOTICE` file of the `typst-assets` crate.
If you redistribute the font files themselves (not just PDFs made with them),
include those notices.

The PDF themes name only these families. Glyphs none of them has (e.g. CJK,
emoji) still go through Typst's font fallback, which may use host fonts;
task-list checkboxes are drawn rather than typeset for that reason.

### Zero host fonts: how it is checked

`markplus_render` always appends system fonts after the engine and theme fonts
and has no switch to turn them off. The tests therefore prove the PDFs use the
embedded fonts only: they compile `simple` and `report` through
`register_default_themes`, through `with_fallback_fonts` bundles, and through
`compile_pdf_with_fonts`, then check that every `/BaseFont` and `/FontName` in
the PDF is one of `LibertinusSerif*`, `NewCM10*`, `NewCMMath*`,
`DejaVuSansMono*`, and that Typst reports no font warnings.
