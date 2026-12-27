// MarkPlus `simple` theme: basic element styling (Typst target).
// Uses `mp-theme` and the helpers the page defines before this preamble
// (see partials/setup.typ.jinja). Only fonts embedded by markplus-themes are
// named, so no host fonts are needed.

#let mp-accent = mp-color("accent", rgb("#7a2a2a"))
#let mp-muted = mp-color("muted_color", rgb("#6b6b70"))
#let mp-code-bg = mp-color("code_background", rgb("#f4f2ee"))
#let mp-heading-fonts = mp-fonts("heading_font", mp-serif-fonts)
#let mp-mono-fonts = mp-fonts("mono_font", mp-mono-fallback)

// Headings
#set heading(numbering: mp-heading-numbering)
#show heading: set text(font: mp-heading-fonts, weight: "bold")
#show heading: set block(above: 1.6em, below: 0.85em)
#show heading.where(level: 1): set text(size: 1.45em, fill: mp-accent)
#show heading.where(level: 2): set text(size: 1.2em)
#show heading.where(level: 3): set text(size: 1.05em)
#show heading.where(level: 4): set text(size: 1em, style: "italic")

// Links and code
#show link: set text(fill: mp-accent)
#show raw: set text(font: mp-mono-fonts)
#show raw.where(block: false): box.with(fill: mp-code-bg, inset: (x: 3pt, y: 0pt), outset: (y: 3pt), radius: 2pt)
#show raw.where(block: true): block.with(fill: mp-code-bg, inset: 9pt, radius: 3pt, width: 100%)

// Quotes
#show quote.where(block: true): it => block(
  width: 100%,
  inset: (left: 1em, y: 0.35em),
  stroke: (left: 2pt + mp-muted.lighten(40%)),
)[#set text(fill: mp-muted, style: "italic")
#it.body]

// Task-list checkboxes (☐ ☑ ☒) are drawn, not typeset: none of the embedded
// fonts has these glyphs, and font fallback would otherwise reach for a host
// (often colour emoji) font.
#let mp-checkbox(checked) = box(
  width: 0.78em,
  height: 0.78em,
  baseline: 0.1em,
  radius: 1.5pt,
  stroke: 0.6pt + mp-muted,
  if checked {
    curve(
      stroke: (paint: mp-accent, thickness: 1.1pt, cap: "round", join: "round"),
      curve.move((0.16em, 0.4em)),
      curve.line((0.33em, 0.58em)),
      curve.line((0.62em, 0.18em)),
    )
  },
)
#show regex("[☐☑☒][\u{FE0E}\u{FE0F}]?"): it => mp-checkbox(not it.text.starts-with("☐"))

// Lists, tables, footnotes, contents
#set list(indent: 0.4em, body-indent: 0.5em)
#set enum(indent: 0.4em, body-indent: 0.5em)
#set table(
  inset: (x: 6pt, y: 5pt),
  stroke: (x, y) => if y == 0 { (bottom: 0.8pt + mp-accent) } else { (bottom: 0.4pt + luma(210)) },
)
#show table.cell.where(y: 0): set text(weight: "bold")
#show footnote.entry: set text(size: 0.85em)
#set outline(indent: auto)
#show outline.entry.where(level: 1): set text(weight: "bold")
