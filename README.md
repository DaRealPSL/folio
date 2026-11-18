# Folio

**Fast Markdown publishing, beautifully rendered.**

Folio is a lightweight, high-performance Markdown-to-HTML generator written in Rust. It transforms Markdown files and entire documentation directories into polished, responsive, self-contained HTML websites.

The goal is simple: take plain Markdown and turn it into something worth reading.

## Features

* **Blazing fast** — Native Rust performance with an efficient rendering pipeline.
* **Beautiful by default** — Premium typography, carefully designed layouts and a sophisticated dark theme.
* **Self-contained output** — Generates a single HTML file with embedded CSS and JavaScript.
* **Markdown support** — Headings, tables, lists, blockquotes, task lists and more.
* **Syntax highlighting** — Beautifully highlighted code blocks with language detection.
* **Documentation support** — Transform entire directories of Markdown files into navigable websites.
* **Smart navigation** — Automatic table of contents, sidebar navigation and heading anchors.
* **Built-in search** — Search across generated documentation without requiring a backend.
* **Responsive design** — Optimized for desktop, tablet and mobile.
* **Zero runtime dependencies** — Generated websites work directly in a browser without a server or JavaScript framework.

## Getting Started

### Installation

Folio is not published to crates.io yet. Build it from source with a stable Rust toolchain (a C compiler is needed for the regex engine):

```bash
cargo install --path .
```

### Usage

Generate an HTML webpage from a Markdown file:

```bash
folio README.md
```

Specify an output file:

```bash
folio README.md -o website.html
```

Generate an entire documentation website:

```bash
folio build ./docs
```

Specify a theme:

```bash
folio README.md --theme midnight
```

Rebuild automatically whenever the sources change:

```bash
folio build ./docs --watch
```

Run `folio --help` for every option.

### Documentation sites

`folio build <dir>` turns a directory of Markdown files into one self-contained HTML file (`<dir>.html` by default). Pages are switched in the browser, so the site works straight from disk — no server needed.

- The directory layout becomes the sidebar. `index.md` or `README.md` is a directory's landing page.
- Numeric prefixes such as `01-install.md` set the order and are dropped from titles and URLs.
- Links between Markdown files (`[usage](../guide/usage.md#options)`) are rewritten to in-page routes.
- Local images are embedded as data URIs.
- Hidden files, `node_modules` and `target` are skipped.

A page can start with optional front matter:

```markdown
---
title: Using Folio
description: Shown in the page metadata.
order: 2
draft: false
---
```

`order` positions the page in the sidebar and `draft: true` leaves it out of the site.

### Configuration

Folio looks for a `folio.toml` next to the input (then in the working directory), or takes one with `--config`. Every key is optional, and command-line flags win over the file:

```toml
title = "My Project"
description = "Documentation for My Project"
theme = "midnight"            # built-in name, or a path to a theme directory
output = "dist/docs.html"     # relative to this file
accent = "#7aa2f7"            # override the theme's accent colour
footer = "© 2026 My Project"
lang = "en"
toc_depth = 3                 # deepest heading level in "On this page"
minify = true                 # minify the embedded CSS and JavaScript
search = true                 # embed the search index
embed_images = true           # inline local images as data URIs
exclude = ["drafts", "internal/notes.md"]
```

### Themes

| Theme | Description |
|---|---|
| `midnight` | Deep navy with warm gold accents (default) |
| `daylight` | Crisp, bright and neutral |
| `paper` | Warm paper tones with serif body text |
| `nord` | Cool arctic blues |

`folio themes` lists them. A custom theme is a directory containing a `theme.css` (and optionally a `theme.js`); it is layered on top of Folio's base styles, so it usually only needs to set the custom properties documented in [`themes/midnight/theme.css`](themes/midnight/theme.css):

```bash
folio README.md --theme ./my-theme
```

### Markdown

CommonMark plus the GitHub extensions: tables, task lists, strikethrough, autolinks, footnotes and callouts (`> [!NOTE]`, `> [!TIP]`, `> [!IMPORTANT]`, `> [!WARNING]`, `> [!CAUTION]`). Raw HTML is passed through. Code blocks are highlighted for roughly 200 languages; a block without a language is detected from its first line (for example a shebang).

## Example

**Input:**

````markdown
# Getting Started

Welcome to my documentation.

## Installation

Install the required dependencies.

```bash
cargo install example
```
````

**Output:**

A beautifully formatted, responsive HTML webpage with polished typography, syntax highlighting, navigation and more.

## Technology Stack

Folio is built with Rust and a carefully selected collection of libraries:

| Technology | Purpose |
|---|---|
| Rust | Core application |
| Comrak | Markdown parsing |
| Syntect | Syntax highlighting |
| MiniJinja | HTML templating |
| Clap | CLI argument parsing |
| Rayon | Parallel processing |

## Project Status

**Early development.**

Every item on the roadmap below is implemented and covered by tests. Folio is still young: features, interfaces and architecture are subject to change.

## Roadmap

- [x] Core CLI and Markdown parsing
- [x] HTML generation
- [x] Premium Midnight theme
- [x] Syntax highlighting
- [x] Single-file HTML output
- [x] Documentation directory support
- [x] Sidebar navigation and table of contents
- [x] Client-side search
- [x] Configuration files
- [x] Watch mode
- [x] Additional themes
- [x] Performance benchmarking

## Development

```bash
cargo test     # unit, rendering, output and CLI tests
cargo bench    # Criterion benchmarks (benches/rendering.rs)
```

Benchmarks on an Apple Silicon laptop, for orientation: the Markdown pipeline renders about 3.5 MiB/s of heavily highlighted Markdown per core, and a 200-page documentation site builds in about 130 ms.

## Philosophy

Folio is built around three principles:

1. **Speed** — Generating beautiful websites should not require a heavy framework.
2. **Simplicity** — Markdown should be all you need to create great-looking content.
3. **Design** — Generated websites should look intentional, polished and professional.

---

*Folio — From Markdown to something beautiful.*