//! A small XML tree: every element, attribute, comment and processing
//! instruction is kept, so writing a file back loses nothing.

use crate::Error;
use quick_xml::escape::{escape, resolve_predefined_entity};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

/// Deeper than any real MusicXML; stops stack overflows on hostile files.
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    El(Element),
    Text(String),
    Comment(String),
    Pi(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn new(name: &str) -> Element {
        Element {
            name: name.to_string(),
            ..Element::default()
        }
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children
            .iter()
            .filter_map(|n| if let Node::El(e) = n { Some(e) } else { None })
    }

    pub fn all(&self, name: &str) -> impl Iterator<Item = &Element> {
        self.elements().filter(move |e| e.name == name)
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.all(name).next()
    }

    pub fn has(&self, name: &str) -> bool {
        self.child(name).is_some()
    }

    pub fn elements_mut(&mut self) -> impl Iterator<Item = &mut Element> {
        self.children
            .iter_mut()
            .filter_map(|n| if let Node::El(e) = n { Some(e) } else { None })
    }

    pub fn child_mut(&mut self, name: &str) -> Option<&mut Element> {
        self.elements_mut().find(|e| e.name == name)
    }

    /// Remove every direct child called one of `names`.
    pub fn remove(&mut self, names: &[&str]) {
        self.children
            .retain(|n| !matches!(n, Node::El(e) if names.contains(&e.name.as_str())));
    }

    pub fn set_text(&mut self, text: &str) {
        // No empty text node: it would not survive writing and reading back.
        self.children = Vec::new();
        if !text.is_empty() {
            self.children.push(Node::Text(text.to_string()));
        }
    }

    /// The element's own text.
    pub fn text(&self) -> String {
        self.children
            .iter()
            .filter_map(|n| {
                if let Node::Text(t) = n {
                    Some(t.as_str())
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn child_text(&self, name: &str) -> Option<String> {
        self.child(name).map(|e| e.text().trim().to_string())
    }
}

/// A name we can write back: no empty names or stray symbols the reader let through.
fn name(n: &str) -> Result<String, Error> {
    let bad_start = n.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.');
    if n.is_empty()
        || bad_start
        || n.contains(|c: char| c.is_whitespace() || "<>&\"'=/!?".contains(c))
    {
        return Err(Error::Xml(format!("bad name {n:?}")));
    }
    Ok(n.to_string())
}

fn start(e: &BytesStart<'_>) -> Result<Element, Error> {
    let mut el = Element::new(&name(e.name().as_ref())?);
    for a in e.attributes() {
        let a = a.map_err(|x| Error::Xml(x.to_string()))?;
        let value = a
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|x| Error::Xml(x.to_string()))?;
        el.attrs.push((name(a.key.as_ref())?, value.into_owned()));
    }
    Ok(el)
}

/// Add text to the open element, joining pieces split by `&amp;` and the like.
fn push_text(stack: &mut [Element], s: &str) {
    if let Some(top) = stack.last_mut() {
        if let Some(Node::Text(t)) = top.children.last_mut() {
            t.push_str(s);
        } else {
            top.children.push(Node::Text(s.to_string()));
        }
    }
}

/// Read a document; gives its root element.
pub(crate) fn parse(text: &str) -> Result<Element, Error> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let err = |e: quick_xml::Error| Error::Xml(e.to_string());
    let mut stack: Vec<Element> = Vec::new();
    let mut root = None;
    loop {
        let ev = reader.read_event().map_err(err)?;
        if root.is_some()
            && !matches!(
                ev,
                Event::Eof | Event::Comment(_) | Event::PI(_) | Event::Text(_)
            )
        {
            return Err(Error::Xml("content after the end".into()));
        }
        let finished = match ev {
            Event::Start(e) => {
                if stack.len() >= MAX_DEPTH {
                    return Err(Error::Xml("nested too deeply".into()));
                }
                stack.push(start(&e)?);
                None
            }
            Event::Empty(e) => Some(start(&e)?),
            Event::End(_) => stack.pop(),
            Event::Text(t) => {
                push_text(&mut stack, &t.xml10_content());
                None
            }
            Event::CData(c) => {
                push_text(&mut stack, &c);
                None
            }
            Event::GeneralRef(r) => {
                let s = match r.resolve_char_ref().map_err(err)? {
                    Some(c) => c.to_string(),
                    None => resolve_predefined_entity(&r)
                        .ok_or_else(|| Error::Xml(format!("unknown entity &{};", &*r)))?
                        .to_string(),
                };
                push_text(&mut stack, &s);
                None
            }
            Event::Comment(c) => {
                if let Some(top) = stack.last_mut() {
                    top.children.push(Node::Comment(c.to_string()));
                }
                None
            }
            Event::PI(p) => {
                if let Some(top) = stack.last_mut() {
                    top.children.push(Node::Pi(p.to_string()));
                }
                None
            }
            Event::Decl(_) | Event::DocType(_) => None,
            Event::Eof => break,
        };
        if let Some(el) = finished {
            match stack.last_mut() {
                Some(parent) => parent.children.push(Node::El(el)),
                None => root = Some(el),
            }
        }
    }
    if !stack.is_empty() {
        return Err(Error::Xml("file ends inside an element".into()));
    }
    let mut root = root.ok_or_else(|| Error::Xml("empty file".into()))?;
    drop_layout_space(&mut root);
    Ok(root)
}

/// MusicXML has no mixed text and elements: spaces between elements are only layout.
fn drop_layout_space(el: &mut Element) {
    if el.children.iter().any(|n| !matches!(n, Node::Text(_))) {
        el.children
            .retain(|n| !matches!(n, Node::Text(t) if t.trim().is_empty()));
    }
    for n in &mut el.children {
        if let Node::El(c) = n {
            drop_layout_space(c);
        }
    }
}

/// Write a document with the given DOCTYPE line, two-space indented.
pub(crate) fn write(root: &Element, doctype: &str) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(doctype);
    out.push('\n');
    write_el(root, 0, &mut out);
    out
}

fn write_el(el: &Element, depth: usize, out: &mut String) {
    out.push_str(&"  ".repeat(depth));
    open_tag(el, out);
    if el.children.is_empty() {
        out.push_str("/>\n");
        return;
    }
    out.push('>');
    // Text next to elements (not real MusicXML) is written as it was, without added spaces.
    if el.children.iter().any(|n| matches!(n, Node::Text(_))) {
        for n in &el.children {
            write_compact(n, out);
        }
    } else {
        out.push('\n');
        for n in &el.children {
            match n {
                Node::El(c) => write_el(c, depth + 1, out),
                other => {
                    out.push_str(&"  ".repeat(depth + 1));
                    write_compact(other, out);
                    out.push('\n');
                }
            }
        }
        out.push_str(&"  ".repeat(depth));
    }
    out.push_str(&format!("</{}>\n", el.name));
}

fn open_tag(el: &Element, out: &mut String) {
    out.push('<');
    out.push_str(&el.name);
    for (k, v) in &el.attrs {
        out.push_str(&format!(" {k}=\"{}\"", escape(v.as_str())));
    }
}

fn write_compact(n: &Node, out: &mut String) {
    match n {
        Node::Text(t) => out.push_str(&escape(t.as_str())),
        Node::Comment(c) => out.push_str(&format!("<!--{c}-->")),
        Node::Pi(p) => out.push_str(&format!("<?{p}?>")),
        Node::El(e) => {
            open_tag(e, out);
            if e.children.is_empty() {
                out.push_str("/>");
            } else {
                out.push('>');
                for c in &e.children {
                    write_compact(c, out);
                }
                out.push_str(&format!("</{}>", e.name));
            }
        }
    }
}
