//! Editor formatting helpers. The editor text is plain text with a tiny markup
//! (`# `, `## `, `- `, `1. ` line prefixes, `**bold**`, `[text](https://url)`).
//! Selection offsets are UTF-16 code units, as browsers report them.

fn to_chars(s: &str, u16pos: usize) -> usize {
    let mut n = 0;
    for (i, c) in s.chars().enumerate() {
        if n >= u16pos {
            return i;
        }
        n += c.len_utf16();
    }
    s.chars().count()
}

fn to_u16(chars: &[char], pos: usize) -> usize {
    chars.iter().take(pos).map(|c| c.len_utf16()).sum()
}

fn strip_prefix_of(line: &str) -> &str {
    if let Some(r) = line.strip_prefix("## ") {
        return r;
    }
    if let Some(r) = line.strip_prefix("# ") {
        return r;
    }
    if let Some(r) = line.strip_prefix("- ") {
        return r;
    }
    if let Some((n, r)) = line.split_once(". ") {
        if !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) {
            return r;
        }
    }
    line
}

/// Apply one formatting action. `kind`: `bold`, `heading`, `ul`, `ol`, `link`.
/// Returns the new text and the new selection (UTF-16 offsets).
#[must_use]
pub fn apply(text: &str, start16: usize, end16: usize, kind: &str) -> (String, usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let a = to_chars(text, start16.min(end16)).min(chars.len());
    let b = to_chars(text, start16.max(end16)).min(chars.len());
    match kind {
        "bold" | "link" => {
            let sel: String = chars[a..b].iter().collect();
            let (pre, post) = if kind == "bold" {
                ("**".to_owned(), "**".to_owned())
            } else {
                ("[".to_owned(), "](https://)".to_owned())
            };
            let out: String = chars[..a].iter().collect::<String>()
                + &pre
                + &sel
                + &post
                + &chars[b..].iter().collect::<String>();
            if kind == "bold" && sel.starts_with("**") && sel.ends_with("**") && sel.len() >= 4 {
                let inner = &sel[2..sel.len() - 2];
                let o: String = chars[..a].iter().collect::<String>()
                    + inner
                    + &chars[b..].iter().collect::<String>();
                let s16 = to_u16(&chars, a);
                return (o, s16, s16 + inner.encode_utf16().count());
            }
            let s16 = to_u16(&chars, a) + pre.encode_utf16().count();
            (out, s16, s16 + sel.encode_utf16().count())
        }
        _ => {
            let ls = chars[..a]
                .iter()
                .rposition(|&c| c == '\n')
                .map_or(0, |i| i + 1);
            let le = chars[b..]
                .iter()
                .position(|&c| c == '\n')
                .map_or(chars.len(), |i| b + i);
            let block: String = chars[ls..le].iter().collect();
            let lines: Vec<&str> = block.split('\n').collect();
            let same = |l: &str| match kind {
                "ul" => l.starts_with("- "),
                "ol" => strip_prefix_of(l) != l && !l.starts_with('-') && !l.starts_with('#'),
                _ => false,
            };
            let all_on = kind != "heading" && lines.iter().all(|l| same(l));
            let mut n = 0;
            let new: Vec<String> = lines
                .iter()
                .map(|l| {
                    let base = strip_prefix_of(l);
                    if kind == "heading" {
                        if l.starts_with("## ") {
                            base.to_owned()
                        } else if l.starts_with("# ") {
                            format!("## {base}")
                        } else {
                            format!("# {base}")
                        }
                    } else if all_on {
                        base.to_owned()
                    } else if kind == "ul" {
                        format!("- {base}")
                    } else {
                        n += 1;
                        format!("{n}. {base}")
                    }
                })
                .collect();
            let joined = new.join("\n");
            let out: String = chars[..ls].iter().collect::<String>()
                + &joined
                + &chars[le..].iter().collect::<String>();
            let s16 = to_u16(&chars, ls);
            (out, s16, s16 + joined.encode_utf16().count())
        }
    }
}

/// Which formats are active at the selection (for pressed buttons).
#[must_use]
pub fn active(text: &str, start16: usize, kind: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let a = to_chars(text, start16).min(chars.len());
    let ls = chars[..a]
        .iter()
        .rposition(|&c| c == '\n')
        .map_or(0, |i| i + 1);
    let le = chars[a..]
        .iter()
        .position(|&c| c == '\n')
        .map_or(chars.len(), |i| a + i);
    let line: String = chars[ls..le].iter().collect();
    match kind {
        "heading" => line.starts_with("# ") || line.starts_with("## "),
        "ul" => line.starts_with("- "),
        "ol" => strip_prefix_of(&line) != line && !line.starts_with('-') && !line.starts_with('#'),
        "bold" => {
            let before: String = chars[ls..a].iter().collect();
            before.matches("**").count() % 2 == 1
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bold_wraps_and_unwraps() {
        let (t, s, e) = apply("hello world", 0, 5, "bold");
        assert_eq!((t.as_str(), s, e), ("**hello** world", 2, 7));
        let (t2, _, _) = apply(&t, 0, 9, "bold");
        assert_eq!(t2, "hello world");
    }
    #[test]
    fn lists_toggle_and_number() {
        let (t, _, _) = apply("a\nb", 0, 3, "ul");
        assert_eq!(t, "- a\n- b");
        let (t, _, _) = apply(&t, 0, 7, "ul");
        assert_eq!(t, "a\nb");
        let (t, _, _) = apply("a\nb", 0, 3, "ol");
        assert_eq!(t, "1. a\n2. b");
    }
    #[test]
    fn heading_cycles() {
        let (t, _, _) = apply("Title", 2, 2, "heading");
        assert_eq!(t, "# Title");
        let (t, _, _) = apply(&t, 2, 2, "heading");
        assert_eq!(t, "## Title");
        let (t, _, _) = apply(&t, 2, 2, "heading");
        assert_eq!(t, "Title");
        assert!(active("# x", 1, "heading"));
    }
    #[test]
    fn link_and_utf16() {
        let (t, s, e) = apply("سلام دنیا", 0, 4, "link");
        assert_eq!(t, "[سلام](https://) دنیا");
        assert_eq!((s, e), (1, 5));
        let (t, _, _) = apply("😀 x", 3, 4, "bold");
        assert_eq!(t, "😀 **x**");
    }
}
