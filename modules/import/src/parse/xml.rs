//! A small in-memory XML tree (elements, attributes, text), enough for WXR and generic exports.

use quick_xml::{
    escape::resolve_predefined_entity,
    events::{BytesStart, Event},
    reader::Reader,
};

#[derive(Debug, Clone, Default)]
pub struct Node {
    /// Qualified name as written (`wp:post_id`, `content:encoded`).
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
    /// Text and CDATA directly inside the element.
    pub text: String,
}

impl Node {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// Name without the namespace prefix.
    pub fn local(&self) -> &str {
        self.name.rsplit(':').next().unwrap_or(&self.name)
    }

    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Text of a child element, empty if missing.
    pub fn text_of(&self, name: &str) -> &str {
        self.child(name).map_or("", |c| c.text.as_str())
    }

    /// All the descendants named `local` (prefix ignored), in document order.
    pub fn find_all<'a>(&'a self, local: &str, out: &mut Vec<&'a Node>) {
        for c in &self.children {
            if c.local() == local {
                out.push(c);
            } else {
                c.find_all(local, out);
            }
        }
    }
}

fn start(e: &BytesStart<'_>) -> Result<Node, String> {
    let name = e.name().as_ref().to_string();
    let mut attrs = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|err| err.to_string())?;
        let key = a.key.as_ref().to_string();
        let value = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map_err(|err| err.to_string())?.into_owned();
        attrs.push((key, value));
    }
    Ok(Node { name, attrs, ..Node::default() })
}

/// The document element. Errors carry the reader message and position, never the content.
pub fn parse(text: &str) -> Result<Node, String> {
    let mut reader = Reader::from_str(text);
    // a document root wrapping everything
    let mut stack: Vec<Node> = vec![Node::default()];
    loop {
        let event = reader.read_event().map_err(|e| format!("{e} (byte {})", reader.error_position()))?;
        match event {
            Event::Start(e) => stack.push(start(&e)?),
            Event::Empty(e) => {
                let node = start(&e)?;
                stack.last_mut().ok_or("struttura non valida")?.children.push(node);
            }
            Event::End(_) => {
                let node = stack.pop().ok_or("struttura non valida")?;
                stack.last_mut().ok_or("struttura non valida")?.children.push(node);
            }
            Event::Text(t) => stack.last_mut().ok_or("struttura non valida")?.text.push_str(&t.xml10_content()),
            Event::CData(c) => stack.last_mut().ok_or("struttura non valida")?.text.push_str(&c.into_inner()),
            Event::GeneralRef(r) => {
                let resolved = match r.resolve_char_ref().map_err(|e| e.to_string())? {
                    Some(ch) => ch.to_string(),
                    None => resolve_predefined_entity(&r).map_or_else(|| format!("&{};", &*r), str::to_string),
                };
                stack.last_mut().ok_or("struttura non valida")?.text.push_str(&resolved);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err("elementi non chiusi".into());
    }
    let mut doc = stack.pop().unwrap_or_default();
    doc.children.retain(|c| !c.name.is_empty());
    doc.children.into_iter().next().ok_or_else(|| "documento vuoto".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_elements_attributes_text_cdata_and_entities() {
        let root = parse(
            r#"<?xml version="1.0"?><rss xmlns:wp="x"><item a="1 &amp; 2"><wp:id>7</wp:id><b><![CDATA[<p>hi</p>]]></b><c>a &lt; b &#233;</c><e/></item></rss>"#,
        )
        .unwrap();
        assert_eq!(root.name, "rss");
        let item = root.child("item").unwrap();
        assert_eq!(item.attr("a"), Some("1 & 2"));
        assert_eq!(item.text_of("wp:id"), "7");
        assert_eq!(item.child("wp:id").unwrap().local(), "id");
        assert_eq!(item.text_of("b"), "<p>hi</p>");
        assert_eq!(item.text_of("c"), "a < b é");
        assert!(item.child("e").is_some());
        assert!(parse("<a><b></a>").is_err());
    }
}
