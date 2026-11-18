---
title: Complex Fixture
description: Exercises every supported Markdown feature.
---

# Kitchen Sink

An opening paragraph with a [link](https://example.com), ~~strikethrough~~, an
autolink https://example.org and a footnote[^note].

## Tables

| Name | Purpose | Speed |
|:-----|:-------:|------:|
| Comrak | Parsing | Fast |
| Syntect | Highlighting | Fast |

## Lists

1. First
2. Second
   - Nested bullet
   - Another

### Tasks

- [x] Done
- [ ] Not done

## Quotes and Callouts

> Simplicity is prerequisite for reliability.

> [!NOTE]
> A note with `code` inside.

> [!WARNING]
> Be careful when a < b & c.

> [!TIP] Custom title
> Tips can be renamed.

## Code

```rust
/// Adds two numbers.
pub fn add(a: i32, b: i32) -> i32 {
    a + b // sum
}
```

```python
def greet(name: str) -> str:
    return f"Hello, {name}!"
```

```json
{ "name": "folio", "fast": true, "themes": 4 }
```

```toml
[package]
name = "folio"
```

```
plain text <not html>
```

```nosuchlanguage
still <escaped>
```

## Repeated

### Usage

First.

### Usage

Second, with the same heading text.

## Inline HTML

<details>
<summary>More</summary>

Hidden **content**.

</details>

---

Search target: xylophone zeppelin.

[^note]: The footnote text.
