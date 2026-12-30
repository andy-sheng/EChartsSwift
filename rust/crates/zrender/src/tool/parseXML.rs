// Ported from zrender/src/tool/parseXML.ts — keep in sync with upstream
//!
//! Upstream lets the `DOMParser` of the browser do the work. This is a small parser with as much of a DOM as `parseSVG`
//! reads. It replaces the entities that the DOCTYPE of a file declares, as Illustrator and Inkscape write them. It does not
//! check a document: what follows an error is left out. Namespaces stay a part of the names, like in `nodeName`.
//!
//! TODO: external entities and DTDs, default values of attributes (`<!ATTLIST`), and markup inside of an entity.

use std::borrow::Cow;

/// An element of the document. Upstream: `SVGElement`
#[derive(Debug, Default)]
pub struct XMLElement<'a> {
    /// With the prefix, and not in lower case
    pub nodeName: &'a str,
    pub attributes: Vec<(&'a str, Cow<'a, str>)>,
    pub childNodes: Vec<XMLNode<'a>>,
}

/// Comments, processing instructions and CDATA sections are not kept, because `parseSVG` ignores them. As in a DOM, they
/// end the text in front of them.
#[derive(Debug)]
pub enum XMLNode<'a> {
    /// `nodeType` 1
    Element(XMLElement<'a>),
    /// `nodeType` 3, with its `textContent`
    Text(Cow<'a, str>),
}

impl XMLElement<'_> {
    pub fn getAttribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(known, _)| *known == name).map(|(_, value)| &**value)
    }
}

/// For big svg string, this method might be time consuming.
///
/// None if the root is not an `svg`, for which upstream throws an error.
pub fn parseXML(svg: &str) -> Option<XMLElement<'_>> {
    let mut parser = Parser { text: svg, position: 0, entities: Vec::new() };
    // nodeName of <!DOCTYPE svg> is also 'svg'.
    parser.root().filter(|root| root.nodeName.eq_ignore_ascii_case("svg"))
}

/// Longer entities are not replaced, so that a few of them that contain each other can not fill the memory.
const MAX_ENTITY_LENGTH: usize = 0x10000;

fn isSpace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

struct Parser<'a> {
    text: &'a str,
    position: usize,
    entities: Vec<(&'a str, String)>,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.position..]
    }

    /// Goes behind the next `end`. None if there is none.
    fn skipBehind(&mut self, end: &str) -> Option<()> {
        self.position += self.rest().find(end)? + end.len();
        Some(())
    }

    fn skipSpace(&mut self) {
        self.position = self.text.len() - self.rest().trim_start_matches(isSpace).len();
    }

    /// Reads up to a character for which `isEnd` is true.
    fn until(&mut self, isEnd: impl Fn(char) -> bool) -> &'a str {
        let rest = self.rest();
        let found = &rest[..rest.find(isEnd).unwrap_or(rest.len())];
        self.position += found.len();
        found
    }

    fn root(&mut self) -> Option<XMLElement<'a>> {
        let mut open = Vec::new();
        let mut root = None;
        while root.is_none() && self.node(&mut open, &mut root).is_some() {}
        // What is still open after an error ends there.
        while root.is_none() && !open.is_empty() {
            close(&mut open, &mut root);
        }
        root
    }

    /// Reads up to the end of the next tag. None at the end of the document or after an error.
    fn node(&mut self, open: &mut Vec<XMLElement<'a>>, root: &mut Option<XMLElement<'a>>) -> Option<()> {
        let text = self.until(|c| c == '<');
        if let Some(parent) = open.last_mut().filter(|_| !text.is_empty()) {
            parent.childNodes.push(XMLNode::Text(self.decode(text, false)));
        }
        let rest = self.rest();
        if rest.starts_with("<!--") {
            return self.skipBehind("-->");
        }
        if rest.starts_with("<![CDATA[") {
            return self.skipBehind("]]>");
        }
        if rest.starts_with("<?") {
            return self.skipBehind("?>");
        }
        if rest.starts_with("<!") {
            return self.doctype();
        }
        if rest.starts_with("</") {
            self.position += 2;
            let name = self.until(|c| isSpace(c) || c == '>');
            if open.last()?.nodeName != name {
                return None;
            }
            close(open, root);
            return self.skipBehind(">");
        }
        self.position += rest.starts_with('<') as usize;
        let nodeName = self.until(|c| isSpace(c) || c == '>' || c == '/');
        if nodeName.is_empty() {
            return None;
        }
        let mut element = XMLElement { nodeName, ..Default::default() };
        loop {
            self.skipSpace();
            let rest = self.rest();
            if rest.starts_with('>') || rest.starts_with("/>") {
                open.push(element);
                if rest.starts_with('/') {
                    close(open, root);
                }
                return self.skipBehind(">");
            }
            let name = self.until(|c| isSpace(c) || c == '=' || c == '>' || c == '/');
            self.skipSpace();
            let value = self.rest().strip_prefix('=')?.trim_start_matches(isSpace);
            let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let value = value[1..].split_once(quote)?.0;
            element.attributes.push((name, self.decode(value, true)));
            // (`value` is a part of `text`.)
            self.position = value.as_ptr() as usize - self.text.as_ptr() as usize + value.len() + 1;
        }
    }

    /// `<!DOCTYPE svg PUBLIC "…" "…" [<!ENTITY name "value">]>`
    fn doctype(&mut self) -> Option<()> {
        let mut depth = 0;
        loop {
            self.until(|c| matches!(c, '<' | '>' | '"' | '\''));
            let rest = self.rest();
            let c = rest.chars().next()?;
            if rest.starts_with("<!--") {
                self.skipBehind("-->")?;
                continue;
            }
            if let Some(declaration) = rest.strip_prefix("<!ENTITY") {
                self.entity(declaration.trim_start_matches(isSpace));
            }
            self.position += 1;
            match c {
                '<' => depth += 1,
                '>' => depth -= 1,
                quote => self.skipBehind(quote.encode_utf8(&mut [0; 4]))?,
            }
            if depth == 0 {
                return Some(());
            }
        }
    }

    /// `name "value">`
    fn entity(&mut self, declaration: &'a str) -> Option<()> {
        let (name, value) = declaration.split_once(isSpace)?;
        let value = value.trim_start_matches(isSpace);
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let value = self.decode(value[1..].split_once(quote)?.0, false);
        // The first declaration of a name is the one that counts.
        if value.len() <= MAX_ENTITY_LENGTH && self.entities.iter().all(|(known, _)| *known != name) {
            self.entities.push((name, value.into_owned()));
        }
        Some(())
    }

    /// Replaces the references, and normalizes the ends of lines, in an attribute also other white space.
    fn decode(&self, raw: &'a str, isAttribute: bool) -> Cow<'a, str> {
        let isSpecial = |c: char| matches!(c, '&' | '\r') || isAttribute && matches!(c, '\n' | '\t');
        if !raw.contains(isSpecial) {
            return raw.into();
        }
        let mut result = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some(index) = rest.find(isSpecial) {
            result.push_str(&rest[..index]);
            let special = rest.as_bytes()[index];
            rest = &rest[index + 1..];
            if special == b'&' {
                let isInName = |c: char| c.is_alphanumeric() || matches!(c, '#' | '_' | '-' | '.' | ':');
                let name = &rest[..rest.find(|c| !isInName(c)).unwrap_or(rest.len())];
                let ends = rest[name.len()..].starts_with(';');
                // (An unknown name is an error in XML. Here it stays as it is.)
                if ends && self.reference(name, &mut result) {
                    rest = &rest[name.len() + 1..];
                } else {
                    result.push('&');
                }
            } else if special != b'\r' || !rest.starts_with('\n') {
                result.push(if isAttribute { ' ' } else { '\n' });
            }
        }
        result.push_str(rest);
        result.into()
    }

    /// Appends what `&name;` stands for. False if that is not known.
    fn reference(&self, name: &str, result: &mut String) -> bool {
        let code = name.strip_prefix('#').map(|code| match code.strip_prefix('x') {
            Some(code) => u32::from_str_radix(code, 16),
            None => code.parse(),
        });
        let character = match (code, name) {
            (Some(code), _) => code.ok().and_then(char::from_u32),
            (_, "amp") => Some('&'),
            (_, "lt") => Some('<'),
            (_, "gt") => Some('>'),
            (_, "quot") => Some('"'),
            (_, "apos") => Some('\''),
            _ => {
                let entity = self.entities.iter().find(|(known, _)| *known == name);
                result.push_str(entity.map_or("", |(_, value)| value));
                return entity.is_some();
            }
        };
        result.extend(character);
        character.is_some()
    }
}

/// Puts the last open element into its parent, or makes it the root.
fn close<'a>(open: &mut Vec<XMLElement<'a>>, root: &mut Option<XMLElement<'a>>) {
    let Some(element) = open.pop() else { return };
    match open.last_mut() {
        Some(parent) => parent.childNodes.push(XMLNode::Element(element)),
        None => *root = Some(element),
    }
}
