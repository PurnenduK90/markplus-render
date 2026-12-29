# Template context reference

Every page template (`page.html.jinja`, `page.typ.jinja`, or a named
template) receives the variables below. Templates use
[MiniJinja](https://docs.rs/minijinja), Jinja2 syntax. For a walkthrough of
building a theme, see
[creating-a-theme.md](https://github.com/PurnenduK90/markplus-themes/blob/main/docs/creating-a-theme.md).

## Variables

| Variable | Type | Contents |
|---|---|---|
| `meta` | object or none | The document's front matter, as written |
| `toc` | list | One entry per heading: `{level, text, slug}` |
| `body` | string | The document, already rendered for this target (HTML or Typst) |
| `theme` | object | Theme variables, after overrides |
| `assets` | object | `css`, `js`, `preamble`: lists of strings |
| `plugin_data` | object or none | Document-level data from expand plugins |

### `meta`

Whatever the front matter contains, so check before use:

```jinja
{% if meta and meta.title %}{{ meta.title }}{% endif %}
```

The built-in themes read `title`, `subtitle`, `author`, `date`,
`description`, `tags` and `theme` (see below); any other key is available
too. Values keep their YAML types: strings, numbers, booleans, lists, tables.

### `toc`

```json
[ { "level": 1, "text": "Introduction", "slug": "introduction" },
  { "level": 2, "text": "Setup", "slug": "setup" } ]
```

`slug` is the `id` the heading has in `body` (an explicit `{#id}` or a
generated, de-duplicated slug), so `<a href="#{{ entry.slug }}">` links to
it. `text` is plain text.

### `body`

The rendered document: HTML for HTML templates, Typst markup for Typst
templates. It contains everything, including plugin output and footnotes.
Insert it with `{{ body | safe }}`.

### `theme`

The theme's variables. Each key is taken from the first of these that sets
it:

1. the engine (`RenderEngineBuilder::with_theme_variable`, `mpc --var`);
2. the document's front matter `theme:` table;
3. the theme's `theme.toml` `[variables]`, including inherited ones.

```yaml
---
title: Report
theme:
  accent: "#0b7a75"
  show_toc: true
---
```

Documents can set any variable, so treat values as untrusted. Use
`css_ident` / `css_value` in `<style>`, and `safe_typst` / `safe_typst_str`
in Typst.

### `assets`

| Key | Target | Contents |
|---|---|---|
| `css` | HTML | Stylesheets: the theme's `*.css` files, then the CSS of plugins the document uses |
| `js` | HTML | Scripts, in the same order |
| `preamble` | Typst | The theme's `*.typ` files, then the Typst definitions of plugins the document uses |

Duplicates are removed. Plugin assets appear only when the document uses the
plugin. Always output them; plugins depend on them:

```jinja
{% for css in assets.css %}<style>{{ css | safe }}</style>{% endfor %}
{% for js in assets.js %}<script>{{ js | safe }}</script>{% endfor %}
```

```jinja
{% for p in assets.preamble %}
{{ p | safe }}
{% endfor %}
{{ body | safe }}
```

### `plugin_data`

Data that expand plugins (of the `markplus` crate) attached to the document, e.g. `plugin_data.toc` from the
`toc` plugin, or `plugin_data.word_count` from a plugin of your own.

## Escaping

| Template | `{{ … }}` | Author text needs |
|---|---|---|
| `*.html.jinja` | Escaped automatically | Nothing; use `\| safe` only for `body` and `assets` |
| `*.typ.jinja` | **Not** escaped | `safe_typst` in markup, `safe_typst_str` inside `"…"` |

## Filters

| Filter | Does |
|---|---|
| `safe_html` | HTML-escapes and marks the result safe |
| `safe_typst` | Escapes for Typst markup |
| `safe_typst_str` | Escapes for a Typst string literal |
| `css_ident` | Keeps `a-z0-9-` (`_` becomes `-`), for custom-property names |
| `css_value` | The value, or `initial` if it could leave its CSS declaration |
| `date_fmt` | `YYYY-MM-DD` to `December 12, 2026`; `date_fmt(format="%d/%m/%Y")` with `%Y %m %d %B` |
| `slugify` | `My Heading` to `my-heading` |

MiniJinja's built-in filters and tests (`default`, `length`, `join`,
`is string`, …) are available.

## Template names, `extends` and `include`

Theme templates are registered as `@<theme>/<target>/<path>`, for example
`@paper/html/partials/header.html.jinja`. Inside a theme, relative names
resolve within the same theme and target, and fall back to the parent theme:

```jinja
{% extends "base.html.jinja" %}
{% include "partials/footer.html.jinja" %}
{% extends "@paper/html/page.html.jinja" %}   {# another theme's file, by full name #}
```

Templates loaded with `with_templates(dir)` (the template-name API:
`render_html(asset, "blog/post.html.jinja")`) get the same variables, with
the `default` theme's `theme` variables and assets.
