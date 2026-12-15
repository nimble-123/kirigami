//! Just enough XML for abapGit metadata: elements by tag name, without
//! attributes or namespaces.

/// The content of the first element `<tag>…</tag>`, as written (not
/// trimmed, entities not resolved). `<tag/>` gives an empty string.
pub fn element<'t>(text: &'t str, tag: &str) -> Option<&'t str> {
    blocks(text, tag).into_iter().next()
}

/// The contents of all elements `<tag>…</tag>` in order; elements of the
/// same tag inside them are not separated.
pub fn blocks<'t>(text: &'t str, tag: &str) -> Vec<&'t str> {
    let open = format!("<{tag}>");
    let empty = format!("<{tag}/>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = 0;
    loop {
        let a = text[rest..].find(&open).map(|i| (i, false));
        let b = text[rest..].find(&empty).map(|i| (i, true));
        let next = match (a, b) {
            (Some(x), Some(y)) => Some(if x.0 <= y.0 { x } else { y }),
            (x, y) => x.or(y),
        };
        let Some((i, is_empty)) = next else { break };
        let at = rest + i;
        if is_empty {
            out.push(&text[at..at]);
            rest = at + empty.len();
            continue;
        }
        let start = at + open.len();
        let Some(end) = text[start..].find(&close) else {
            break;
        };
        out.push(&text[start..start + end]);
        rest = start + end + close.len();
    }
    out
}

/// Resolves the five predefined entities.
pub fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// A message of a message class (`T100` in the metadata of an `MSAG`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct T100Message {
    /// The number as written (`MSGNR`).
    pub number: String,
    /// The text, entities resolved.
    pub text: String,
    /// The message class the entry names (`ARBGB`).
    pub class: String,
}

/// The messages in the metadata of a message class, in order.
pub fn t100_messages(text: &str) -> Vec<T100Message> {
    if element(text, "T100A").is_none() {
        return Vec::new();
    }
    blocks(text, "T100")
        .into_iter()
        .filter(|b| b.contains("<MSGNR>"))
        .map(|b| T100Message {
            number: element(b, "MSGNR").unwrap_or("").to_string(),
            text: unescape(element(b, "TEXT").unwrap_or("")),
            class: element(b, "ARBGB").unwrap_or("").to_string(),
        })
        .collect()
}

/// The number of placeholders of a message text, as abaplint counts them:
/// the highest `&1`…`&4`, or the number of bare `&`, whichever is larger
/// (`&&` is a literal `&`).
pub fn placeholder_count(text: &str) -> usize {
    let (mut bare, mut numbered) = (0, 0);
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'&' {
            i += 1;
            continue;
        }
        match b.get(i + 1) {
            Some(b'&') => i += 2,
            Some(c @ b'1'..=b'4') => {
                numbered = numbered.max(usize::from(c - b'0'));
                i += 2;
            }
            _ => {
                bare += 1;
                i += 1;
            }
        }
    }
    bare.max(numbered)
}
