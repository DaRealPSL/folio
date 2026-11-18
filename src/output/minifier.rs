//! Conservative minifiers for the embedded assets. They only remove what is
//! certain to be insignificant; correctness beats the last few bytes.

/// Strip comments and collapse whitespace in CSS, leaving strings untouched.
pub fn minify_css(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    let mut pending_space = false;

    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = '\0';
                for c in chars.by_ref() {
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
            }
            '"' | '\'' => {
                flush_space(&mut out, &mut pending_space, c);
                out.push(c);
                while let Some(s) = chars.next() {
                    out.push(s);
                    if s == '\\' {
                        if let Some(escaped) = chars.next() {
                            out.push(escaped);
                        }
                    } else if s == c {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => pending_space = true,
            c => {
                flush_space(&mut out, &mut pending_space, c);
                out.push(c);
            }
        }
    }
    out
}

/// Emit a pending space unless it sits next to punctuation that never needs one.
fn flush_space(out: &mut String, pending: &mut bool, next: char) {
    if !std::mem::take(pending) {
        return;
    }
    let after_punct = matches!(out.chars().last(), None | Some('{' | '}' | ';' | ','));
    let before_punct = matches!(next, '{' | '}' | ';' | ',');
    if !after_punct && !before_punct {
        out.push(' ');
    }
}

/// Drop blank lines, indentation and full-line `//` comments from JavaScript.
///
/// Scripts containing template literals are returned unchanged, since their
/// line structure may be significant.
pub fn minify_js(js: &str) -> String {
    if js.contains('`') {
        return js.to_string();
    }
    let mut out = String::with_capacity(js.len());
    for line in js.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_whitespace_and_comments() {
        let css = "/* c */\na ,\n b > c {\n  color : red ;\n  margin: calc(1px + 2px) ;\n}\n";
        assert_eq!(minify_css(css), "a,b > c{color : red;margin: calc(1px + 2px);}");
    }

    #[test]
    fn css_strings_are_preserved() {
        let css = "a::before { content: \"  /* x */  ; \" ; }";
        assert_eq!(minify_css(css), "a::before{content: \"  /* x */  ; \";}");
    }

    #[test]
    fn js_lines() {
        assert_eq!(minify_js("  // note\n  var a = 1;\n\n  go(a); // keep\n"), "var a = 1;\ngo(a); // keep\n");
        assert_eq!(minify_js("  var t = `a\n  b`;"), "  var t = `a\n  b`;");
    }
}
