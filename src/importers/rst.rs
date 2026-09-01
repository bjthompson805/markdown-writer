//! Best-effort reStructuredText -> CommonMark converter.
//!
//! Covers the common subset used in real-world docs: section titles
//! (over/underline adornment), bullet and ordered lists, literal blocks
//! (`::`), a handful of common directives (code-block, note/warning),
//! and inline markup (strong, emphasis, literal, named hyperlinks).
//! Comments, hyperlink targets, and unrecognized directives are dropped.
//! Grid/simple tables are not parsed and pass through unchanged.

const ADORNMENT_CHARS: &str = "=-`:'\"~^_*+#<>.";

pub fn to_markdown(source: &str) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut heading_order: Vec<char> = Vec::new();
    let mut pending_literal = false;
    let mut last_ordered_indent: Option<usize> = None;
    let mut auto_counter: u32 = 0;

    while i < lines.len() {
        let line = lines[i];

        if pending_literal {
            if line.trim().is_empty() {
                i += 1;
                continue;
            }
            if indent_of(line) > 0 {
                let (block, next) = collect_indented_block(&lines, i);
                out.push_str("```\n");
                out.push_str(dedent(&block).trim_end());
                out.push_str("\n```\n\n");
                i = next;
                pending_literal = false;
                continue;
            }
            pending_literal = false;
        }

        if line.trim().is_empty() {
            // Echo a single blank line as a block separator, without piling
            // up redundant ones after emitters that already end in "\n\n".
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
            i += 1;
            continue;
        }

        // Overline + title + underline (three-line section heading).
        if i + 2 < lines.len()
            && is_adornment_line(line)
            && is_matching_underline(lines[i + 2], lines[i + 1])
        {
            emit_heading(&mut out, &mut heading_order, lines[i + 1], lines[i + 2]);
            i += 3;
            continue;
        }

        // Title + underline (two-line section heading).
        if i + 1 < lines.len() && is_matching_underline(lines[i + 1], line) {
            emit_heading(&mut out, &mut heading_order, line, lines[i + 1]);
            i += 2;
            continue;
        }

        // Directives and comments: ".. something".
        if let Some(rest) = line.trim_start().strip_prefix("..") {
            let rest = rest.strip_prefix(' ').unwrap_or(rest.trim());
            i = handle_directive(&lines, i, rest, &mut out);
            continue;
        }

        // Bullet list item.
        if let Some((indent, marker_len)) = bullet_marker(line) {
            let text = &line[indent + marker_len..];
            out.push_str(&" ".repeat(indent));
            out.push_str("- ");
            out.push_str(&transform_inline(text.trim_start()));
            out.push('\n');
            last_ordered_indent = None;
            i += 1;
            continue;
        }

        // Ordered list item (digits or auto-numbered '#').
        if let Some((indent, marker_len, explicit_num)) = ordered_marker(line) {
            let n = match explicit_num {
                Some(n) => n,
                None => {
                    if last_ordered_indent == Some(indent) {
                        auto_counter += 1
                    } else {
                        auto_counter = 1
                    }
                    auto_counter
                }
            };
            if explicit_num.is_some() {
                auto_counter = n;
            }
            last_ordered_indent = Some(indent);
            let text = &line[indent + marker_len..];
            out.push_str(&" ".repeat(indent));
            out.push_str(&format!("{n}. "));
            out.push_str(&transform_inline(text.trim_start()));
            out.push('\n');
            i += 1;
            continue;
        }
        last_ordered_indent = None;

        // Plain paragraph text; detect trailing '::' literal-block marker.
        let (text, starts_literal) = strip_literal_marker(line);
        if !text.trim().is_empty() {
            out.push_str(&transform_inline(text));
            out.push('\n');
        }
        if starts_literal {
            pending_literal = true;
        }
        i += 1;
    }

    out
}

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

fn is_adornment_line(line: &str) -> bool {
    let t = line.trim_end();
    if t.is_empty() {
        return false;
    }
    let first = t.chars().next().unwrap();
    ADORNMENT_CHARS.contains(first) && t.chars().all(|c| c == first)
}

/// `underline` is the candidate adornment line; `title` is the text above it.
fn is_matching_underline(underline: &str, title: &str) -> bool {
    let title_len = title.trim_end().chars().count();
    title_len > 0
        && is_adornment_line(underline)
        && underline.trim_end().chars().count() >= title_len
}

fn emit_heading(out: &mut String, heading_order: &mut Vec<char>, title: &str, underline: &str) {
    let ch = underline.trim_end().chars().next().unwrap();
    let level = match heading_order.iter().position(|&c| c == ch) {
        Some(pos) => pos + 1,
        None => {
            heading_order.push(ch);
            heading_order.len()
        }
    }
    .min(6);
    out.push_str(&"#".repeat(level));
    out.push(' ');
    out.push_str(&transform_inline(title.trim()));
    out.push_str("\n\n");
}

fn bullet_marker(line: &str) -> Option<(usize, usize)> {
    let indent = indent_of(line);
    let rest = &line[indent..];
    let mut chars = rest.chars();
    let marker = chars.next()?;
    if (marker == '-' || marker == '*' || marker == '+') && chars.next() == Some(' ') {
        Some((indent, 2))
    } else {
        None
    }
}

/// Returns (indent, marker_len, explicit number or None for '#' auto-numbering).
fn ordered_marker(line: &str) -> Option<(usize, usize, Option<u32>)> {
    let indent = indent_of(line);
    let rest = &line[indent..];

    if let Some(after) = rest.strip_prefix('#') {
        if after.starts_with(". ") || after.starts_with(") ") {
            return Some((indent, 2, None));
        }
        return None;
    }

    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let after = &rest[digits.len()..];
    if after.starts_with(". ") || after.starts_with(") ") {
        Some((indent, digits.len() + 2, digits.parse().ok()))
    } else {
        None
    }
}

/// Strips a trailing literal-block marker ('::') from a paragraph line,
/// returning the visible text and whether a literal block follows.
fn strip_literal_marker(line: &str) -> (&str, bool) {
    let trimmed = line.trim_end();
    if let Some(body) = trimmed.strip_suffix("::") {
        if body.is_empty() {
            return ("", true);
        }
        if body.ends_with(char::is_whitespace) {
            return (body.trim_end(), true);
        }
        // Glued to the preceding word: RST collapses "foo::" to "foo:".
        return (&trimmed[..trimmed.len() - 1], true);
    }
    (line, false)
}

fn collect_indented_block<'a>(lines: &[&'a str], start: usize) -> (Vec<&'a str>, usize) {
    let mut end = start;
    while end < lines.len() && (lines[end].trim().is_empty() || indent_of(lines[end]) > 0) {
        end += 1;
    }
    while end > start && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    (lines[start..end].to_vec(), end)
}

fn dedent(lines: &[&str]) -> String {
    let min_indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| indent_of(l))
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|l| {
            if l.len() >= min_indent {
                &l[min_indent..]
            } else {
                *l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Handles a ".. rest" directive/comment line, consuming its indented body
/// if any. Returns the index of the next unconsumed line.
fn handle_directive(lines: &[&str], i: usize, rest: &str, out: &mut String) -> usize {
    let header_indent = indent_of(lines[i]);

    // Hyperlink target / substitution definition / plain comment: drop the
    // line and any indented continuation, no body block to keep.
    if rest.starts_with('_') || rest.starts_with('|') || !rest.contains("::") {
        return skip_directive_body(lines, i, header_indent);
    }

    let (name, arg) = rest.split_once("::").unwrap();
    let name = name.trim();
    let arg = arg.trim();

    let mut body_start = i + 1;
    while body_start < lines.len() && lines[body_start].trim().is_empty() {
        body_start += 1;
    }
    let (body, next) = if body_start < lines.len() && indent_of(lines[body_start]) > header_indent {
        collect_indented_block(lines, body_start)
    } else {
        (Vec::new(), i + 1)
    };
    let dedented = dedent(&body);

    match name {
        "code-block" | "code" | "sourcecode" => {
            out.push_str("```");
            out.push_str(arg);
            out.push('\n');
            out.push_str(dedented.trim_end());
            out.push_str("\n```\n\n");
        }
        "note" | "warning" | "important" | "tip" | "hint" | "caution" => {
            let label = capitalize(name);
            for l in dedented.lines() {
                out.push_str("> ");
                out.push_str(l);
                out.push('\n');
            }
            if dedented.is_empty() {
                out.push_str("> ");
            }
            out.push('\n');
            let _ = label; // label kept for readability of the source, not rendered separately
        }
        _ => {
            // Unrecognized directive: drop the header, keep the body as
            // plain text on a best-effort basis rather than losing content.
            if !dedented.trim().is_empty() {
                out.push_str(&transform_inline(&dedented));
                out.push_str("\n\n");
            }
        }
    }

    next
}

fn skip_directive_body(lines: &[&str], i: usize, header_indent: usize) -> usize {
    let mut j = i + 1;
    while j < lines.len() && (lines[j].trim().is_empty() || indent_of(lines[j]) > header_indent) {
        j += 1;
    }
    j
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Converts inline RST markup to CommonMark. `**strong**` and `*emphasis*`
/// are already valid CommonMark and pass through untouched; this handles
/// the syntax that differs: ``literal`` and `` `text <url>`_ `` links.
fn transform_inline(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '`' && chars.get(i + 1) == Some(&'`') {
            if let Some(end) = find_str(&chars, i + 2, "``") {
                out.push('`');
                out.push_str(&chars[i + 2..end].iter().collect::<String>());
                out.push('`');
                i = end + 2;
                continue;
            }
        }

        if chars[i] == '`' {
            if let Some(end) = find_char(&chars, i + 1, '`') {
                let inner: String = chars[i + 1..end].iter().collect();
                let mut trail = end + 1;
                let mut is_link = false;
                if chars.get(trail) == Some(&'_') {
                    is_link = true;
                    trail += 1;
                    if chars.get(trail) == Some(&'_') {
                        trail += 1;
                    }
                }
                if is_link {
                    if let Some(lt) = inner.rfind('<') {
                        if inner.trim_end().ends_with('>') {
                            let text = inner[..lt].trim();
                            let url = inner[lt + 1..].trim().trim_end_matches('>');
                            out.push('[');
                            out.push_str(text);
                            out.push_str("](");
                            out.push_str(url);
                            out.push(')');
                            i = trail;
                            continue;
                        }
                    }
                }
            }
        }

        out.push(chars[i]);
        i += 1;
    }

    out
}

fn find_str(chars: &[char], from: usize, needle: &str) -> Option<usize> {
    let needle: Vec<char> = needle.chars().collect();
    (from..=chars.len().saturating_sub(needle.len()))
        .find(|&start| chars[start..start + needle.len()] == needle[..])
}

fn find_char(chars: &[char], from: usize, needle: char) -> Option<usize> {
    (from..chars.len()).find(|&idx| chars[idx] == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_levels_assigned_by_order_of_appearance() {
        let md = to_markdown("Title\n=====\n\nSub\n---\n\nAnother Top\n============\n");
        assert!(md.contains("# Title"));
        assert!(md.contains("## Sub"));
        assert!(md.contains("# Another Top"));
    }

    #[test]
    fn literal_block_becomes_fenced_code() {
        let md =
            to_markdown("Here is code::\n\n    fn main() {\n        println!(\"hi\");\n    }\n");
        assert!(md.contains("Here is code:"));
        assert!(md.contains("```\nfn main() {\n    println!(\"hi\");\n}\n```"));
    }

    #[test]
    fn ordered_and_bullet_lists() {
        let md = to_markdown("- item one\n- item two\n\n1. first\n2. second\n");
        assert!(md.contains("- item one"));
        assert!(md.contains("1. first"));
        assert!(md.contains("2. second"));
    }

    #[test]
    fn auto_numbered_list() {
        let md = to_markdown("#. first\n#. second\n#. third\n");
        assert!(md.contains("1. first"));
        assert!(md.contains("2. second"));
        assert!(md.contains("3. third"));
    }

    #[test]
    fn inline_literal_and_link() {
        let md =
            to_markdown("**bold** and *em* and ``code`` and `A link <https://example.com>`_\n");
        assert!(md.contains("**bold**"));
        assert!(md.contains("*em*"));
        assert!(md.contains("`code`"));
        assert!(md.contains("[A link](https://example.com)"));
    }

    #[test]
    fn code_block_directive() {
        let md = to_markdown(".. code-block:: rust\n\n    fn main() {}\n");
        assert!(md.contains("```rust\nfn main() {}\n```"));
    }

    #[test]
    fn target_and_comment_dropped() {
        let md = to_markdown(".. _label:\n\nVisible\n=======\n");
        assert!(!md.contains("_label"));
        assert!(md.contains("# Visible"));
    }

    #[test]
    fn paragraph_after_list_is_not_absorbed() {
        let md = to_markdown("#. one\n#. two\n\n**bold** text\n");
        assert!(
            md.contains("2. two\n\n**bold** text"),
            "expected a blank line between the last list item and the following paragraph, got: {md:?}"
        );
    }
}
