//! Small SQL text helpers shared by the table and database-object readers: comment
//! stripping, `DELIMITER` handling, balanced-paren slicing and statement splitting.

/// Replace comments with spaces (newlines stay) so line numbers keep matching the file.
pub fn strip_comments(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            '\'' | '"' | '`' => {
                out.push(c);
                i += 1;
                while i < b.len() {
                    out.push(b[i]);
                    if b[i] == c {
                        if i + 1 < b.len() && b[i + 1] == c {
                            out.push(b[i + 1]);
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    i += 1;
                }
            }
            '-' if b.get(i + 1) == Some(&'-') => {
                while i < b.len() && b[i] != '\n' {
                    out.push(' ');
                    i += 1;
                }
            }
            '#' if i == 0 || b[i - 1] == '\n' => {
                while i < b.len() && b[i] != '\n' {
                    out.push(' ');
                    i += 1;
                }
            }
            '/' if b.get(i + 1) == Some(&'*') => {
                out.push_str("  ");
                i += 2;
                while i < b.len() && !(b[i] == '*' && b.get(i + 1) == Some(&'/')) {
                    out.push(if b[i] == '\n' { '\n' } else { ' ' });
                    i += 1;
                }
                if i < b.len() {
                    out.push_str("  ");
                    i += 2;
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// MySQL dumps wrap bodies in `DELIMITER $$ ... $$ DELIMITER ;`. Turn the custom delimiter
/// into `;` and blank the `DELIMITER` lines (line count is kept).
pub fn normalize_delimiters(src: &str) -> String {
    let mut delim = ";".to_owned();
    let mut out = String::with_capacity(src.len());
    for line in src.lines() {
        let t = line.trim();
        if t.len() > 10
            && t.get(..9)
                .is_some_and(|h| h.eq_ignore_ascii_case("delimiter"))
        {
            delim = t[9..].trim().to_owned();
            out.push('\n');
            continue;
        }
        if delim != ";" && !delim.is_empty() {
            out.push_str(&line.replace(&delim, ";"));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// Text between the first `(` at or after `from` and its matching `)`; returns
/// `(body, index_after_close)`.
pub fn balanced(s: &str, from: usize) -> Option<(&str, usize)> {
    let open = s[from..].find('(')? + from;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for (i, c) in s[open..].char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&s[open + 1..open + i], open + i + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// Split on commas that sit outside parentheses and quotes.
pub fn split_top(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for c in s.chars() {
        if let Some(q) = quote {
            cur.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// `public."Orders"` -> `Orders`.
pub fn bare_name(raw: &str) -> String {
    raw.trim()
        .rsplit('.')
        .next()
        .unwrap_or(raw)
        .trim_matches(['`', '"', '[', ']', ' '])
        .to_owned()
}

/// Split a script into statements: `;` ends one unless it sits inside quotes, a
/// `$$ ... $$` body, or a `BEGIN ... END` block of a trigger, procedure or function.
/// Returns `(first_line, text)` pairs (1-based lines).
pub fn statements(src: &str) -> Vec<(u32, String)> {
    let b: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut line = 1u32;
    let mut start_line = 1u32;
    let mut i = 0;
    let mut depth = 0i32;
    let mut word = String::new();
    let mut prev_word = String::new();
    let flush_word = |word: &mut String, prev: &mut String, depth: &mut i32, routine: bool| {
        if word.is_empty() {
            return;
        }
        let w = word.to_ascii_lowercase();
        if routine {
            match w.as_str() {
                "case" if prev == "end" => {}
                "begin" | "case" => *depth += 1,
                "end" => *depth -= 1,
                // `END IF`, `END LOOP` close blocks that were never counted as openers.
                "if" | "loop" | "while" | "repeat" | "for" if prev == "end" => *depth += 1,
                _ => {}
            }
        }
        *prev = w;
        word.clear();
    };
    let is_routine = |s: &str| {
        let l = s.trim_start().to_ascii_lowercase();
        l.starts_with("create")
            && (l.contains(" trigger ") || l.contains(" procedure ") || l.contains(" function "))
    };
    while i < b.len() {
        let c = b[i];
        if c == '\n' {
            line += 1;
        }
        if cur.trim().is_empty() && !c.is_whitespace() {
            start_line = line;
        }
        match c {
            '\'' | '"' | '`' => {
                flush_word(&mut word, &mut prev_word, &mut depth, false);
                cur.push(c);
                i += 1;
                while i < b.len() {
                    if b[i] == '\n' {
                        line += 1;
                    }
                    cur.push(b[i]);
                    if b[i] == c {
                        if b.get(i + 1) == Some(&c) {
                            cur.push(c);
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            '$' => {
                // `$$` or `$tag$` opens a dollar-quoted body.
                let mut j = i + 1;
                while j < b.len() && (b[j].is_alphanumeric() || b[j] == '_') {
                    j += 1;
                }
                if b.get(j) == Some(&'$') {
                    let tag: String = b[i..=j].iter().collect();
                    flush_word(&mut word, &mut prev_word, &mut depth, false);
                    cur.push_str(&tag);
                    let mut k = j + 1;
                    let tl: Vec<char> = tag.chars().collect();
                    while k < b.len() {
                        if b[k] == '\n' {
                            line += 1;
                        }
                        if b[k..].starts_with(&tl) {
                            cur.push_str(&tag);
                            k += tl.len();
                            break;
                        }
                        cur.push(b[k]);
                        k += 1;
                    }
                    i = k;
                    continue;
                }
                cur.push(c);
            }
            ';' => {
                flush_word(&mut word, &mut prev_word, &mut depth, is_routine(&cur));
                if depth <= 0 {
                    if !cur.trim().is_empty() {
                        out.push((start_line, cur.trim().to_owned()));
                    }
                    cur.clear();
                    depth = 0;
                    prev_word.clear();
                } else {
                    cur.push(c);
                }
            }
            _ if c.is_alphanumeric() || c == '_' => {
                word.push(c);
                cur.push(c);
            }
            _ => {
                flush_word(&mut word, &mut prev_word, &mut depth, is_routine(&cur));
                cur.push(c);
            }
        }
        i += 1;
    }
    flush_word(&mut word, &mut prev_word, &mut depth, is_routine(&cur));
    if !cur.trim().is_empty() {
        out.push((start_line, cur.trim().to_owned()));
    }
    out
}

#[cfg(test)]
mod delimiter_tests {
    use super::normalize_delimiters;

    #[test]
    fn non_ascii_near_delimiter_prefix_does_not_panic() {
        let out =
            normalize_delimiters("-- VP → all 8\n\t→bdé,ß c😀.fbd\nDELIMITER $$\nselect 1 $$\n");
        assert!(out.contains("select 1 ;"));
    }
}
