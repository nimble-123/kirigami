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

/// An element of a parsed XML document; attributes are dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub children: Vec<Element>,
    /// The text content with entities resolved, not trimmed.
    pub text: String,
}

impl Element {
    /// The first child element with the name.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.name == name)
    }

    /// All child elements with the name.
    pub fn all<'e>(&'e self, name: &'e str) -> impl Iterator<Item = &'e Element> + 'e {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// The text of a child without element children (a string value).
    pub fn value(&self, name: &str) -> Option<&str> {
        self.child(name)
            .filter(|c| c.children.is_empty())
            .map(|c| c.text.as_str())
    }

    /// The element at a path of child names.
    pub fn at(&self, path: &[&str]) -> Option<&Element> {
        path.iter().try_fold(self, |e, n| e.child(n))
    }
}

/// Resolves the predefined and numeric character references.
fn decode(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else { break };
        let entity = &rest[1..end];
        let c = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Parses a document into its root element; the error says what is not
/// well-formed.
pub fn parse(text: &str) -> Result<Element, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut stack: Vec<Element> = vec![Element::default()];
    // where the open elements start, as line and column
    let mut opened: Vec<(usize, usize)> = Vec::new();
    let full = text;
    let mut rest = text;
    let mut roots = 0;
    while !rest.is_empty() {
        let Some(i) = rest.find('<') else {
            if !rest.trim().is_empty() && stack.len() == 1 {
                return Err("Text data outside of root node.".into());
            }
            stack
                .last_mut()
                .expect("document")
                .text
                .push_str(&decode(rest));
            break;
        };
        if i > 0 {
            let chunk = &rest[..i];
            if stack.len() == 1 && !chunk.trim().is_empty() {
                return Err("Text data outside of root node.".into());
            }
            stack
                .last_mut()
                .expect("document")
                .text
                .push_str(&decode(chunk));
        }
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<?") {
            let end = r.find("?>").ok_or("XML declaration is not closed.")?;
            rest = &r[end + 2..];
        } else if let Some(r) = rest.strip_prefix("<!--") {
            let end = r.find("-->").ok_or("Comment is not closed.")?;
            rest = &r[end + 3..];
        } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let end = r.find("]]>").ok_or("CDATA is not closed.")?;
            stack.last_mut().expect("document").text.push_str(&r[..end]);
            rest = &r[end + 3..];
        } else if let Some(r) = rest.strip_prefix("<!") {
            let end = r.find('>').ok_or("Declaration is not closed.")?;
            rest = &r[end + 1..];
        } else if let Some(r) = rest.strip_prefix("</") {
            let end = r.find('>').ok_or("Closing tag is not closed.")?;
            let name = r[..end].trim();
            if stack.len() == 1 {
                return Err(format!("Closing tag '{name}' has not been opened."));
            }
            let element = stack.pop().expect("open element");
            let (line, col) = opened.pop().unwrap_or((1, 1));
            if element.name != name {
                return Err(format!(
                    "Expected closing tag '{}' (opened in line {line}, col {col}) instead of closing tag '{name}'.",
                    element.name
                ));
            }
            stack.last_mut().expect("parent").children.push(element);
            rest = &r[end + 1..];
        } else {
            let r = &rest[1..];
            let end = tag_end(r).ok_or("Tag is not closed.")?;
            let tag = &r[..end];
            let closed = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let name: String = tag.chars().take_while(|c| !c.is_whitespace()).collect();
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || "_:-.".contains(c))
            {
                return Err(format!("Tag '{name}' is an invalid name."));
            }
            check_attributes(&tag[name.len()..])?;
            if stack.len() == 1 {
                roots += 1;
                if roots > 1 {
                    return Err("Multiple possible root nodes found.".into());
                }
            }
            let element = Element {
                name,
                ..Element::default()
            };
            if closed {
                stack.last_mut().expect("parent").children.push(element);
            } else {
                let before = &full[..full.len() - rest.len()];
                let line = before.matches('\n').count() + 1;
                let col = before.len() - before.rfind('\n').map_or(0, |i| i + 1) + 1;
                opened.push((line, col));
                stack.push(element);
            }
            rest = &r[end + 1..];
        }
    }
    if stack.len() > 1 {
        let open = stack.last().map(|e| e.name.clone()).unwrap_or_default();
        return Err(format!("Unclosed tag '{open}'."));
    }
    let mut document = stack.pop().expect("document");
    if document.children.len() != 1 {
        return Err("Start tag expected.".into());
    }
    Ok(document.children.remove(0))
}

/// The end of a start tag: the first `>` outside quotes.
fn tag_end(r: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in r.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

fn check_attributes(mut s: &str) -> Result<(), String> {
    loop {
        s = s.trim_start();
        if s.is_empty() {
            return Ok(());
        }
        let eq = s
            .find('=')
            .ok_or_else(|| format!("boolean attribute '{}' is not allowed.", s.trim()))?;
        let name = s[..eq].trim();
        let value = s[eq + 1..].trim_start();
        let q = value.chars().next().filter(|c| *c == '"' || *c == '\'');
        let Some(q) = q else {
            return Err(format!("Attribute '{name}' is without value."));
        };
        let close = value[1..]
            .find(q)
            .ok_or_else(|| format!("Attribute '{name}' is not closed."))?;
        s = &value[close + 2..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_abapgit_metadata() {
        let doc = parse(
            "\u{feff}<?xml version=\"1.0\"?>\n<abapGit version=\"v1.0.0\"><asx:abap><asx:values>\
             <A><B>x &amp; y</B><C/></A></asx:values></asx:abap></abapGit>",
        )
        .expect("well-formed");
        let a = doc.at(&["asx:abap", "asx:values", "A"]).expect("A");
        assert_eq!(a.value("B"), Some("x & y"));
        assert_eq!(a.value("C"), Some(""));
    }

    #[test]
    fn reports_mismatched_tags() {
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a></a><b/>").is_err());
        assert!(parse("<a>").is_err());
    }
}
