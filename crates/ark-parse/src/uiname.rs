//! Plain-language names for UI elements: "Send message button", "Search box",
//! "Notification item". Deterministic: it only reads what the element itself says (its text,
//! aria-label, title, placeholder, icon component, handler, id, class names, enclosing
//! component), never guesses from outside the file.

/// Everything the parser saw on one element.
#[derive(Debug, Default, Clone)]
pub struct Hints {
    pub tag: String,
    pub text: Option<String>,
    pub aria: Option<String>,
    pub title: Option<String>,
    pub placeholder: Option<String>,
    pub alt: Option<String>,
    pub input_type: Option<String>,
    pub role: Option<String>,
    pub id: Option<String>,
    pub name_attr: Option<String>,
    pub test_id: Option<String>,
    pub class: Option<String>,
    /// Icon-like child components, e.g. `SendIcon`, `Search`.
    pub icons: Vec<String>,
    pub handler: Option<String>,
    pub event: Option<String>,
    pub action: Option<String>,
    pub href: Option<String>,
    /// Enclosing component function name.
    pub component: Option<String>,
}

/// Split `handleSendMessage`, `send-message`, `send_message` into lowercase words.
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let boundary = c.is_uppercase()
            && !cur.is_empty()
            && (chars[i - 1].is_lowercase()
                || chars[i - 1].is_ascii_digit()
                || chars.get(i + 1).is_some_and(|n| n.is_lowercase()));
        if boundary {
            out.push(std::mem::take(&mut cur));
        }
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

const NOISE_PREFIX: &[&str] = &[
    "handle", "on", "do", "toggle_", "set", "use", "ctx", "this", "props", "self", "click", "press",
];

/// `handleSendMessage` -> `send message`; `props.onClose` -> `close`.
fn handler_phrase(h: &str) -> Option<String> {
    let last = h.rsplit('.').next().unwrap_or(h);
    let mut w = words(last);
    while w.len() > 1 && NOISE_PREFIX.contains(&w[0].as_str()) {
        w.remove(0);
    }
    // A lone generic verb says nothing ("handleClick", "onClick", "submit").
    if w.is_empty()
        || (w.len() == 1
            && matches!(
                w[0].as_str(),
                "click" | "change" | "press" | "handler" | "fn" | "callback"
            ))
    {
        return None;
    }
    Some(w.join(" "))
}

/// Utility-class soup (Tailwind, Bootstrap grid) carries no meaning; keep BEM-ish names.
fn class_phrase(c: &str) -> Option<String> {
    const UTIL: &[&str] = &[
        "flex",
        "grid",
        "block",
        "inline",
        "hidden",
        "relative",
        "absolute",
        "fixed",
        "sticky",
        "rounded",
        "border",
        "shadow",
        "container",
        "wrapper",
        "inner",
        "outer",
        "row",
        "col",
        "btn",
        "button",
        "primary",
        "secondary",
        "active",
        "disabled",
        "selected",
        "open",
        "small",
        "large",
        "sm",
        "md",
        "lg",
        "xl",
        "full",
        "auto",
        "transition",
        "cursor",
        "pointer",
        "truncate",
        "underline",
        "uppercase",
        "bold",
        "italic",
        "group",
        "peer",
        "text",
        "bg",
        "ring",
        "outline",
        "gap",
        "space",
        "items",
        "justify",
        "self",
        "px",
        "py",
        "pt",
        "pb",
        "pl",
        "pr",
        "mx",
        "my",
        "mt",
        "mb",
        "ml",
        "mr",
        "w",
        "h",
        "min",
        "max",
        "z",
        "top",
        "left",
        "right",
        "bottom",
        "opacity",
        "font",
        "leading",
        "tracking",
        "overflow",
        "ak",
    ];
    for tok in c.split_whitespace() {
        if tok.contains(['$', '{', ':', '[', '/']) || tok.starts_with('-') {
            continue;
        }
        let w = words(tok);
        if w.is_empty() || w.iter().any(|x| x.chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        let kept: Vec<&String> = w.iter().filter(|x| !UTIL.contains(&x.as_str())).collect();
        if kept.is_empty() || kept.iter().map(|x| x.len()).sum::<usize>() < 3 {
            continue;
        }
        return Some(
            kept.iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    None
}

fn icon_phrase(i: &str) -> Option<String> {
    let mut w = words(i.rsplit('.').next().unwrap_or(i));
    w.retain(|x| {
        !matches!(
            x.as_str(),
            "icon"
                | "svg"
                | "outline"
                | "solid"
                | "fill"
                | "filled"
                | "lucide"
                | "fa"
                | "md"
                | "io"
                | "bs"
                | "ai"
        )
    });
    // `Fa` style prefixes are dropped above; generic names are useless.
    if w.is_empty() {
        return None;
    }
    Some(w.join(" "))
}

fn clean_text(t: &str) -> Option<String> {
    let t = t.trim();
    if t.is_empty() || t.len() > 40 || t.contains(['{', '}', '$', '<', '>']) {
        return None;
    }
    if !t.chars().any(|c| c.is_alphabetic()) {
        // Pure symbols: "×", "+", "→".
        return match t {
            "×" | "✕" | "x" | "X" | "✖" => Some("close".into()),
            "+" => Some("add".into()),
            "−" | "-" => Some("remove".into()),
            "→" | "›" | ">" => Some("next".into()),
            "←" | "‹" | "<" => Some("back".into()),
            "☰" | "≡" => Some("menu".into()),
            "⋮" | "…" | "⋯" => Some("more".into()),
            _ => None,
        };
    }
    Some(t.to_string())
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// What kind of thing it is, in words a person uses.
fn noun(h: &Hints, subject: &str) -> &'static str {
    let s = subject.to_lowercase();
    let sw: Vec<&str> = s.split_whitespace().collect();
    match h.tag.as_str() {
        "input" | "Input" => match h.input_type.as_deref().unwrap_or("text") {
            "checkbox" => "checkbox",
            "radio" => "option",
            "range" => "slider",
            "file" => "file picker",
            "submit" | "button" | "reset" => "button",
            "password" | "email" | "number" | "tel" | "url" | "date" | "text" | "search" => {
                if h.input_type.as_deref() == Some("search")
                    || sw
                        .iter()
                        .any(|w| matches!(*w, "search" | "find" | "query" | "filter"))
                {
                    "box"
                } else {
                    "field"
                }
            }
            _ => "field",
        },
        "textarea" | "Textarea" | "TextArea" => "text area",
        "select" | "Select" => "dropdown",
        "form" => "form",
        "a" | "Link" | "NavLink" => "link",
        "img" | "Image" => "image",
        "button" | "Button" => "button",
        "summary" => "toggle",
        "li" | "tr" | "article" | "section" => "item",
        _ if h.role.is_none() && h.event.as_deref() == Some("onClick") => "button",
        _ => match h.role.as_deref() {
            Some("button") => "button",
            Some("link") => "link",
            Some("tab") => "tab",
            Some("menuitem") => "menu item",
            Some("checkbox") => "checkbox",
            Some("switch") => "switch",
            Some("textbox" | "searchbox") => "field",
            Some("combobox") => "dropdown",
            Some("slider") => "slider",
            _ => "clickable area",
        },
    }
}

/// Subject without its own noun already in it, so "Send button" stays "Send button".
fn ends_with_noun(subject: &str, noun: &str) -> bool {
    let s = subject.to_lowercase();
    s.ends_with(noun)
        || (matches!(noun, "button" | "clickable area")
            && [
                "item", "card", "row", "tile", "cell", "tab", "link", "menu", "toggle",
            ]
            .iter()
            .any(|w| s.ends_with(w)))
        || (noun == "box"
            && (s.ends_with("search") || s.ends_with("input") || s.ends_with("field")))
        || (noun == "field" && (s.ends_with("input") || s.ends_with("field") || s.ends_with("box")))
}

fn component_subject(c: &str) -> Option<String> {
    let mut w = words(c);
    if w.is_empty() {
        return None;
    }
    // `NotificationItem` is already a thing: "Notification item".
    if matches!(
        w.last().map(String::as_str),
        Some("item" | "card" | "row" | "tile" | "cell")
    ) {
        return Some(w.join(" "));
    }
    w.truncate(4);
    Some(w.join(" "))
}

/// A readable name, or `None` when the element says nothing about itself (the caller then
/// keeps the raw `<tag>`).
pub fn name(h: &Hints) -> Option<String> {
    let mut icons = h.icons.iter().filter_map(|i| icon_phrase(i));
    let from_text = h.text.as_deref().and_then(clean_text);
    let aria = h.aria.as_deref().and_then(clean_text);
    let title = h.title.as_deref().and_then(clean_text);
    let placeholder = h.placeholder.as_deref().and_then(clean_text);
    let alt = h.alt.as_deref().and_then(clean_text);
    let subject = from_text
        .or(aria)
        .or(title)
        .or(placeholder)
        .or(alt)
        .or_else(|| icons.next())
        .or_else(|| h.handler.as_deref().and_then(handler_phrase))
        .or_else(|| {
            h.test_id
                .as_deref()
                .or(h.id.as_deref())
                .or(h.name_attr.as_deref())
                .and_then(|s| {
                    let w = words(s);
                    (!w.is_empty()).then(|| w.join(" "))
                })
        })
        .or_else(|| h.class.as_deref().and_then(class_phrase))
        .or_else(|| {
            h.action.as_deref().and_then(|a| {
                let (k, v) = a.split_once(':')?;
                match k {
                    "navigate" => {
                        let seg = v.trim_matches(['"', '\'', '`', '/']).rsplit('/').next()?;
                        let w = words(seg);
                        (!w.is_empty() && !seg.contains(['$', '{']))
                            .then(|| format!("go to {}", w.join(" ")))
                    }
                    "state" => handler_phrase(v),
                    "prop" => handler_phrase(v),
                    _ => None,
                }
            })
        })
        .or_else(|| h.component.as_deref().and_then(component_subject))?;
    let n = noun(h, &subject);
    let s = subject.trim();
    // `Search` + input -> "Search box"; `Email` + input -> "Email field".
    if ends_with_noun(s, n) {
        return Some(cap(s));
    }
    Some(format!("{} {n}", cap(s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(tag: &str) -> Hints {
        Hints {
            tag: tag.into(),
            ..Hints::default()
        }
    }

    #[test]
    fn splits_words() {
        assert_eq!(words("handleSendMessage"), ["handle", "send", "message"]);
        assert_eq!(words("send-message_now"), ["send", "message", "now"]);
        assert_eq!(words("XMLParser"), ["xml", "parser"]);
    }

    #[test]
    fn names_from_text_and_handler() {
        let mut b = h("button");
        b.text = Some("Send".into());
        assert_eq!(name(&b).as_deref(), Some("Send button"));
        let mut b = h("button");
        b.handler = Some("handleSendMessage".into());
        assert_eq!(name(&b).as_deref(), Some("Send message button"));
        let mut b = h("button");
        b.handler = Some("props.onClose".into());
        assert_eq!(name(&b).as_deref(), Some("Close button"));
    }

    #[test]
    fn names_inputs() {
        let mut i = h("input");
        i.placeholder = Some("Search notes…".into());
        assert_eq!(name(&i).as_deref(), Some("Search notes… box"));
        let mut i = h("input");
        i.name_attr = Some("email".into());
        i.input_type = Some("email".into());
        assert_eq!(name(&i).as_deref(), Some("Email field"));
        let mut i = h("input");
        i.test_id = Some("search-input".into());
        assert_eq!(name(&i).as_deref(), Some("Search input"));
    }

    #[test]
    fn names_divs_from_icons_class_component() {
        let mut d = h("div");
        d.icons = vec!["TrashIcon".into()];
        d.event = Some("onClick".into());
        assert_eq!(name(&d).as_deref(), Some("Trash button"));
        let mut d = h("div");
        d.class = Some("flex px-4 notification-item".into());
        d.event = Some("onClick".into());
        assert_eq!(name(&d).as_deref(), Some("Notification item"));
        let mut d = h("div");
        d.component = Some("NotificationItem".into());
        assert_eq!(name(&d).as_deref(), Some("Notification item"));
        let mut d = h("div");
        d.event = Some("onClick".into());
        assert_eq!(name(&d), None);
    }

    #[test]
    fn symbol_text_and_nav() {
        let mut b = h("button");
        b.text = Some("×".into());
        assert_eq!(name(&b).as_deref(), Some("Close button"));
        let mut a = h("a");
        a.action = Some("navigate:/settings/profile".into());
        assert_eq!(name(&a).as_deref(), Some("Go to profile link"));
    }
}
