//! `RegExp.prototype.test` of JavaScript, for the conditions of an option. Hand-written, not a translation.
//!
//! It searches with backtracking, as a JavaScript engine does, so that lookarounds and back references work, too. A text is
//! a list of code points here. (JavaScript only sees it like that with the flag `u`.)

use std::iter::Peekable;
use std::str::Chars;

enum Node {
    Char(char),
    Any,
    Class { negated: bool, items: Vec<ClassItem> },
    Start,
    End,
    /// `\b`, or `\B` if it is false
    WordBoundary(bool),
    /// A group with its number, or without one if it does not capture
    Group(Box<Node>, Option<usize>),
    BackReference(usize),
    Look { behind: bool, negated: bool, node: Box<Node> },
    Repeat { node: Box<Node>, min: usize, max: usize, lazy: bool },
    Sequence(Vec<Node>),
    Alternatives(Vec<Node>),
}

enum ClassItem {
    Range(char, char),
    /// `\d`, `\w`, `\s`, or `\D`, `\W`, `\S`
    Escape(char),
}

pub struct RegExp {
    node: Node,
    groupCount: usize,
    ignoreCase: bool,
    multiline: bool,
    dotAll: bool,
}

type Captures = Vec<Option<(usize, usize)>>;

impl RegExp {
    /// `new RegExp(source, flags)`. An error if the pattern is not valid.
    pub fn new(source: &str, flags: &str) -> Result<RegExp, String> {
        let rest = source.chars().peekable();
        let mut parser = Parser { rest, names: Vec::new(), references: Vec::new(), groupCount: 0 };
        let node = parser.alternatives().and_then(|node| match parser.rest.peek() {
            None => Ok(node),
            Some(_) => Err("Unmatched ')'".to_string()),
        });
        let known = |name: &String| parser.names.iter().any(|(known, _)| known == name);
        let node = node.and_then(|node| match parser.references.iter().all(known) {
            true => Ok(node),
            false => Err("Invalid named reference".to_string()),
        });
        Ok(RegExp {
            node: node.map_err(|error| format!("Invalid regular expression: /{source}/: {error}"))?,
            groupCount: parser.groupCount,
            ignoreCase: flags.contains('i'),
            multiline: flags.contains('m'),
            dotAll: flags.contains('s'),
        })
    }

    pub fn test(&self, text: &str) -> bool {
        let text: Vec<char> = text.chars().collect();
        let matcher = Matcher { regExp: self, text: &text };
        (0..=text.len()).any(|start| matcher.run(&self.node, start, &mut vec![None; self.groupCount + 1], &mut |_, _| true))
    }
}

struct Parser<'a> {
    rest: Peekable<Chars<'a>>,
    names: Vec<(String, usize)>,
    /// The names of all `\k<name>`
    references: Vec<String>,
    groupCount: usize,
}

impl Parser<'_> {
    fn eat(&mut self, expected: &str) -> bool {
        let mut ahead = self.rest.clone();
        let found = expected.chars().all(|c| ahead.next() == Some(c));
        if found {
            self.rest = ahead;
        }
        found
    }

    fn alternatives(&mut self) -> Result<Node, String> {
        let mut alternatives = vec![self.sequence()?];
        while self.eat("|") {
            alternatives.push(self.sequence()?);
        }
        Ok(Node::Alternatives(alternatives))
    }

    fn sequence(&mut self) -> Result<Node, String> {
        let mut nodes = Vec::new();
        while self.rest.peek().is_some_and(|c| !matches!(c, '|' | ')')) {
            let atom = self.atom()?;
            nodes.push(self.quantified(atom)?);
        }
        Ok(Node::Sequence(nodes))
    }

    fn quantified(&mut self, node: Node) -> Result<Node, String> {
        let (min, max) = if self.eat("*") {
            (0, usize::MAX)
        } else if self.eat("+") {
            (1, usize::MAX)
        } else if self.eat("?") {
            (0, 1)
        } else if let Some(range) = self.braces() {
            range
        } else {
            return Ok(node);
        };
        if min > max {
            return Err("numbers out of order in {} quantifier".into());
        }
        if matches!(node, Node::Start | Node::End | Node::WordBoundary(_) | Node::Look { behind: true, .. }) {
            return Err("Nothing to repeat".into());
        }
        let lazy = self.eat("?");
        Ok(Node::Repeat { node: Box::new(node), min, max, lazy })
    }

    /// `{2}`, `{2,}` or `{2,5}`. Another `{` is a character.
    fn braces(&mut self) -> Option<(usize, usize)> {
        let mut ahead = self.rest.clone();
        if ahead.next() != Some('{') {
            return None;
        }
        let mut inner = String::new();
        loop {
            match ahead.next()? {
                '}' => break,
                c => inner.push(c),
            }
        }
        let number = |digits: &str| -> Option<usize> {
            let isNumber = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
            isNumber.then(|| digits.parse().unwrap_or(usize::MAX))
        };
        let range = match inner.split_once(',') {
            None => (number(&inner)?, number(&inner)?),
            Some((min, "")) => (number(min)?, usize::MAX),
            Some((min, max)) => (number(min)?, number(max)?),
        };
        self.rest = ahead;
        Some(range)
    }

    fn atom(&mut self) -> Result<Node, String> {
        Ok(match self.rest.next().ok_or("Unexpected end")? {
            '^' => Node::Start,
            '$' => Node::End,
            '.' => Node::Any,
            '(' => self.group()?,
            '[' => self.class()?,
            '\\' => self.escape()?,
            '*' | '+' | '?' => return Err("Nothing to repeat".into()),
            c => Node::Char(c),
        })
    }

    fn group(&mut self) -> Result<Node, String> {
        let mut look = None;
        let mut number = None;
        if self.eat("?=") {
            look = Some((false, false));
        } else if self.eat("?!") {
            look = Some((false, true));
        } else if self.eat("?<=") {
            look = Some((true, false));
        } else if self.eat("?<!") {
            look = Some((true, true));
        } else if !self.eat("?:") {
            self.groupCount += 1;
            number = Some(self.groupCount);
            if self.eat("?<") {
                let name = self.name()?;
                self.names.push((name, self.groupCount));
            } else if self.rest.peek() == Some(&'?') {
                return Err("Invalid group".into());
            }
        }
        let node = Box::new(self.alternatives()?);
        if !self.eat(")") {
            return Err("Unterminated group".into());
        }
        Ok(match look {
            Some((behind, negated)) => Node::Look { behind, negated, node },
            None => Node::Group(node, number),
        })
    }

    /// The rest of `<name>`
    fn name(&mut self) -> Result<String, String> {
        let name: String = self.rest.by_ref().take_while(|c| *c != '>').collect();
        if name.is_empty() { Err("Invalid capture group name".into()) } else { Ok(name) }
    }

    fn class(&mut self) -> Result<Node, String> {
        let negated = self.eat("^");
        let mut items = Vec::new();
        loop {
            match self.classAtom()? {
                None => return Ok(Node::Class { negated, items }),
                Some(ClassItem::Range(from, _)) if self.rest.peek() == Some(&'-') => {
                    self.rest.next();
                    match self.classAtom()? {
                        // A `-` at the end
                        None => {
                            items.extend([ClassItem::Range(from, from), ClassItem::Range('-', '-')]);
                            return Ok(Node::Class { negated, items });
                        }
                        Some(ClassItem::Range(to, _)) if from <= to => items.push(ClassItem::Range(from, to)),
                        Some(ClassItem::Range(..)) => return Err("Range out of order in character class".into()),
                        Some(escape) => {
                            items.extend([ClassItem::Range(from, from), ClassItem::Range('-', '-'), escape]);
                        }
                    }
                }
                Some(item) => items.push(item),
            }
        }
    }

    /// `None` at the `]`
    fn classAtom(&mut self) -> Result<Option<ClassItem>, String> {
        let c = match self.rest.next().ok_or("Unterminated character class")? {
            ']' => return Ok(None),
            '\\' => match self.rest.next().ok_or("\\ at end of pattern")? {
                c @ ('d' | 'D' | 'w' | 'W' | 's' | 'S') => return Ok(Some(ClassItem::Escape(c))),
                'b' => '\u{8}',
                c => self.escapedChar(c),
            },
            c => c,
        };
        Ok(Some(ClassItem::Range(c, c)))
    }

    fn escape(&mut self) -> Result<Node, String> {
        Ok(match self.rest.next().ok_or("\\ at end of pattern")? {
            'b' => Node::WordBoundary(true),
            'B' => Node::WordBoundary(false),
            c @ ('d' | 'D' | 'w' | 'W' | 's' | 'S') => Node::Class { negated: false, items: vec![ClassItem::Escape(c)] },
            c @ '1'..='9' => {
                let mut number = c as usize - '0' as usize;
                while let Some(digit) = self.rest.peek().and_then(|c| c.to_digit(10)) {
                    number = number.saturating_mul(10).saturating_add(digit as usize);
                    self.rest.next();
                }
                Node::BackReference(number)
            }
            'k' if self.eat("<") => {
                let name = self.name()?;
                let group = self.names.iter().find(|known| known.0 == name).map(|known| known.1);
                self.references.push(name);
                // (A group that comes later has not captured anything.)
                Node::BackReference(group.unwrap_or(usize::MAX))
            }
            c => Node::Char(self.escapedChar(c)),
        })
    }

    /// The character of `\n`, `\x41`, `\u0041` or `\u{41}`. Any other one is itself.
    fn escapedChar(&mut self, c: char) -> char {
        match c {
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'v' => '\u{b}',
            'f' => '\u{c}',
            '0' => '\0',
            'c' => match self.rest.next_if(char::is_ascii_alphabetic) {
                Some(letter) => (letter as u8 % 32) as char,
                None => 'c',
            },
            'x' => self.hex(2).unwrap_or('x'),
            'u' if self.rest.peek() == Some(&'{') => {
                let mut ahead = self.rest.clone();
                ahead.next();
                let digits: String = ahead.by_ref().take_while(|c| *c != '}').collect();
                let code = u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32);
                if code.is_some() {
                    self.rest = ahead;
                }
                code.unwrap_or('u')
            }
            'u' => self.hex(4).unwrap_or('u'),
            c => c,
        }
    }

    fn hex(&mut self, count: usize) -> Option<char> {
        let digits: String = self.rest.clone().take(count).collect();
        let isHex = digits.len() == count && digits.bytes().all(|b| b.is_ascii_hexdigit());
        let code = isHex.then(|| u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32))??;
        self.rest.by_ref().take(count).for_each(drop);
        Some(code)
    }
}

struct Matcher<'a> {
    regExp: &'a RegExp,
    text: &'a [char],
}

fn isLineEnd(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn isWord(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn matchesEscape(escape: char, c: char) -> bool {
    match escape {
        'd' => c.is_ascii_digit(),
        'w' => isWord(c),
        's' => (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}',
        negated => !matchesEscape(negated.to_ascii_lowercase(), c),
    }
}

impl Matcher<'_> {
    fn canonicalize(&self, c: char) -> char {
        let mut upper = c.to_uppercase();
        match (self.regExp.ignoreCase, upper.next(), upper.next()) {
            (true, Some(upper), None) => upper,
            _ => c,
        }
    }

    fn matchesClass(&self, items: &[ClassItem], c: char) -> bool {
        let inItem = |c: char, item: &ClassItem| match item {
            ClassItem::Range(from, to) => (*from..=*to).contains(&c),
            ClassItem::Escape(escape) => matchesEscape(*escape, c),
        };
        items.iter().any(|item| {
            inItem(c, item)
                || self.regExp.ignoreCase
                    && (c.to_lowercase().any(|c| inItem(c, item)) || c.to_uppercase().any(|c| inItem(c, item)))
        })
    }

    /// Whether the text matches the node from a position on, and then what follows it, which is `next`
    fn run(
        &self, node: &Node, at: usize, captures: &mut Captures, next: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        let char = self.text.get(at).copied();
        let before = at.checked_sub(1).map(|before| self.text[before]);
        let mut step = |yes: bool, captures: &mut Captures| yes && next(at + 1, captures);
        match node {
            Node::Char(expected) => {
                step(char.is_some_and(|c| self.canonicalize(c) == self.canonicalize(*expected)), captures)
            }
            Node::Any => step(char.is_some_and(|c| self.regExp.dotAll || !isLineEnd(c)), captures),
            Node::Class { negated, items } => {
                step(char.is_some_and(|c| self.matchesClass(items, c) != *negated), captures)
            }
            Node::Start => {
                (at == 0 || self.regExp.multiline && before.is_some_and(isLineEnd)) && next(at, captures)
            }
            Node::End => {
                (char.is_none() || self.regExp.multiline && char.is_some_and(isLineEnd)) && next(at, captures)
            }
            Node::WordBoundary(expected) => {
                (before.is_some_and(isWord) != char.is_some_and(isWord)) == *expected && next(at, captures)
            }
            Node::Group(node, None) => self.run(node, at, captures, next),
            Node::Group(node, Some(number)) => {
                let old = captures[*number];
                let found = self.run(node, at, captures, &mut |end, captures| {
                    let inner = captures[*number].replace((at, end));
                    let found = next(end, captures);
                    if !found {
                        captures[*number] = inner;
                    }
                    found
                });
                if !found {
                    captures[*number] = old;
                }
                found
            }
            Node::BackReference(number) => {
                // A group that has not matched is like an empty one.
                let (from, to) = captures.get(*number).copied().flatten().unwrap_or((0, 0));
                let same = |(a, b): (&char, &char)| self.canonicalize(*a) == self.canonicalize(*b);
                let end = at + to - from;
                end <= self.text.len()
                    && self.text[from..to].iter().zip(&self.text[at..end]).all(same)
                    && next(end, captures)
            }
            Node::Look { behind, negated, node } => {
                let mut inner = captures.clone();
                let found = if *behind {
                    (0..=at).rev().any(|start| self.run(node, start, &mut inner, &mut |end, _| end == at))
                } else {
                    self.run(node, at, &mut inner, &mut |_, _| true)
                };
                if found && !negated {
                    *captures = inner;
                }
                found != *negated && next(at, captures)
            }
            Node::Repeat { node, min, max, lazy } => self.repeat((node, *min, *max, *lazy), 0, at, captures, next),
            Node::Sequence(nodes) => self.sequence(nodes, at, captures, next),
            Node::Alternatives(nodes) => nodes.iter().any(|node| self.run(node, at, captures, next)),
        }
    }

    fn sequence(
        &self, nodes: &[Node], at: usize, captures: &mut Captures, next: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        match nodes {
            [] => next(at, captures),
            [node, rest @ ..] => {
                self.run(node, at, captures, &mut |end, captures| self.sequence(rest, end, captures, next))
            }
        }
    }

    fn repeat(
        &self, repeat: (&Node, usize, usize, bool), count: usize, at: usize, captures: &mut Captures,
        next: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        let (node, min, max, lazy) = repeat;
        // Without recursion for each character
        if matches!(node, Node::Char(_) | Node::Any | Node::Class { .. }) {
            let mut matching = (at..self.text.len()).take_while(|at| self.run(node, *at, captures, &mut |_, _| true));
            if lazy {
                let start = if min == 0 { Some(()) } else { matching.nth(min - 1).map(drop) };
                let mut end = at + min;
                return start.is_some()
                    && loop {
                        if next(end, captures) {
                            break true;
                        }
                        let isMore = end - at < max && end < self.text.len();
                        if !isMore || !self.run(node, end, captures, &mut |_, _| true) {
                            break false;
                        }
                        end += 1;
                    };
            }
            let count = matching.take(max).count();
            return count >= min && (min..=count).rev().any(|count| next(at + count, captures));
        }
        if lazy && count >= min && next(at, captures) {
            return true;
        }
        let done = count;
        let again = count < max
            && self.run(node, at, captures, &mut |end, captures| {
                // Another empty repetition does not lead anywhere, and the others that are needed can be empty, too.
                let count = if end > at { count + 1 } else { min };
                (end > at || count > done) && self.repeat(repeat, count, end, captures, next)
            });
        again || !lazy && count >= min && next(at, captures)
    }
}
