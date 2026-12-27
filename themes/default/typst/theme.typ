// MarkPlus default theme: basic element styling (Typst target).
// Reads fonts from `mp-theme`, which the page template defines from the
// theme variables before this preamble.

#set heading(numbering: "1.")

#set par(leading: 0.75em, justify: true)

#show heading.where(level: 1): it => [
  #v(0.5em)
  #text(font: mp-theme.at("heading_font", default: "Liberation Sans"), size: 18pt, weight: "bold")[#it.body]
  #v(0.3em)
  #line(length: 100%, stroke: 0.5pt + gray)
  #v(0.3em)
]
#show heading.where(level: 2): it => [
  #v(0.4em)
  #text(font: mp-theme.at("heading_font", default: "Liberation Sans"), size: 14pt, weight: "bold")[#it.body]
  #v(0.2em)
]
#show heading.where(level: 3): it => [
  #v(0.3em)
  #text(font: mp-theme.at("heading_font", default: "Liberation Sans"), size: 12pt, weight: "bold")[#it.body]
  #v(0.1em)
]

#show raw.where(block: false): it => box(
  fill: luma(245),
  radius: 3pt,
  inset: (x: 4pt, y: 2pt),
)[#text(font: mp-theme.at("mono_font", default: "Liberation Mono"), size: 9pt)[#it]]

#show raw.where(block: true): it => block(
  fill: luma(245),
  radius: 4pt,
  inset: 8pt,
  width: 100%,
)[#text(font: mp-theme.at("mono_font", default: "Liberation Mono"), size: 9pt)[#it]]
