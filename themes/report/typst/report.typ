// MarkPlus `report` theme: additions on top of `simple`'s element styling
// (simple's theme.typ comes first in the preamble).

// Each level-1 heading starts a new page (variable `chapter_breaks`).
#show heading.where(level: 1): it => {
  if mp-bool("chapter_breaks", true) { pagebreak(weak: true) }
  it
}
#show heading.where(level: 1): set block(below: 1.2em)

// Contents: level-1 entries stand out.
#show outline.entry.where(level: 1): set block(above: 1.1em)
