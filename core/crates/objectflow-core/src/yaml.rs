//! The strict YAML loader (ADR-0143 decision 3): `saphyr-parser`'s events
//! built into a tree with the line of every node, reading plain scalars as
//! the flow checker's strict loader does (`scripts/check-flows.py`, `load`).
//!
//! - A key repeated in one mapping is refused, not silently overwritten.
//! - A plain scalar is a boolean only when it is exactly `true` or `false`,
//!   so `NO`, `TRUE` and `yes` stay names (YAML 1.2's core schema, and the
//!   flow format's own rule, `flow-format.md` §2).
//! - A timestamp stays text, as the strict loader leaves it.
//! - An alias or anchor is refused: a flow description writes each thing once.
//! - A tag is refused: a value is read as it is written, where a tag would
//!   make `!!str 1` text and `!!int "1"` a number (D712).
//! - Each line a quoted scalar continues onto is indented with spaces past
//!   the key or `-` of the block collection holding it, as YAML 1.2
//!   requires, where saphyr-parser lets a sequence's entry's reach its `-`
//!   and a flow collection's reach less (D711).
//! - Inside `{ … }` or `[ … ]`, a plain scalar holding `?` is refused, as
//!   PyYAML's scanner ends a plain scalar there and refuses what follows,
//!   where YAML 1.2 reads `file?` as one scalar.
//! - A tab is text inside a quoted scalar, a block scalar's content and a
//!   comment, and is refused anywhere else, as PyYAML's scanner refuses
//!   it, where YAML 1.2 lets a tab separate tokens (D710).

use std::fmt;

use saphyr_parser::{Event, Parser, ScalarStyle, Span};

/// A node of a YAML document, with the 1-indexed line it begins on.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// A scalar: its text, and whether it was written plain, unquoted.
    Scalar {
        text: String,
        plain: bool,
        line: usize,
    },
    Seq {
        items: Vec<Node>,
        line: usize,
    },
    /// A mapping, its entries in the order written, every key a scalar, and
    /// the line each key is on.
    Map {
        entries: Vec<(String, Node)>,
        key_lines: Vec<usize>,
        line: usize,
        /// Each key's place among the entries, made on the first lookup of a
        /// large mapping.
        index: KeyIndex,
    },
}

/// A mapping's keys by their place among its entries, made once on the
/// first lookup, since a search of the entries for each finding's line is
/// quadratic in a large module's types (D646).
/// It is a cache, so it takes no part in a node's equality.
#[derive(Clone, Debug, Default)]
pub struct KeyIndex(std::sync::OnceLock<std::collections::HashMap<String, usize>>);

impl PartialEq for KeyIndex {
    fn eq(&self, _: &KeyIndex) -> bool {
        true
    }
}

/// How many entries a mapping holds before a lookup reads its index.
const INDEXED_PAST: usize = 16;

/// The place of a key among a mapping's entries, its first where it is
/// written twice.
fn place(entries: &[(String, Node)], index: &KeyIndex, key: &str) -> Option<usize> {
    if entries.len() <= INDEXED_PAST {
        return entries.iter().position(|(n, _)| n == key);
    }
    index
        .0
        .get_or_init(|| {
            let mut places = std::collections::HashMap::with_capacity(entries.len());
            for (i, (n, _)) in entries.iter().enumerate() {
                places.entry(n.clone()).or_insert(i);
            }
            places
        })
        .get(key)
        .copied()
}

/// A step of a path from a document's root: a mapping's key or a sequence's
/// index, as the flow checker's `line_index` keys them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Seg {
    Key(String),
    Index(usize),
}

/// Why a document does not load, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YamlError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for YamlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for YamlError {}

impl Node {
    pub fn line(&self) -> usize {
        match self {
            Node::Scalar { line, .. } | Node::Seq { line, .. } | Node::Map { line, .. } => *line,
        }
    }

    /// The text of a scalar.
    pub fn text(&self) -> Option<&str> {
        match self {
            Node::Scalar { text, .. } => Some(text),
            _ => None,
        }
    }

    /// A plain `true` or `false`, the only booleans the strict loader reads.
    pub fn boolean(&self) -> Option<bool> {
        match self {
            Node::Scalar {
                text, plain: true, ..
            } if text == "true" => Some(true),
            Node::Scalar {
                text, plain: true, ..
            } if text == "false" => Some(false),
            _ => None,
        }
    }

    /// A plain scalar that is a whole number, as YAML reads `50` or `-3`.
    pub fn integer(&self) -> Option<i64> {
        match self {
            Node::Scalar {
                text, plain: true, ..
            } => text.replace('_', "").parse().ok(),
            _ => None,
        }
    }

    /// The line a finding at a path is reported on: the line of the path's
    /// last key or item, or of the deepest one of its prefixes the document
    /// holds, and the first line where it holds none, as the flow checker's
    /// `line_of` reports it.
    pub fn line_at(&self, path: &[Seg]) -> usize {
        let (mut node, mut line) = (self, 1);
        for seg in path {
            match (node, seg) {
                (
                    Node::Map {
                        entries,
                        key_lines,
                        index,
                        ..
                    },
                    Seg::Key(k),
                ) => match place(entries, index, k) {
                    Some(i) => {
                        line = key_lines.get(i).copied().unwrap_or(line);
                        node = &entries[i].1;
                    }
                    None => break,
                },
                (Node::Seq { items, .. }, Seg::Index(i)) if *i < items.len() => {
                    line = items[*i].line();
                    node = &items[*i];
                }
                _ => break,
            }
        }
        line
    }

    /// A mapping's value for a key.
    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map { entries, index, .. } => place(entries, index, key).map(|i| &entries[i].1),
            _ => None,
        }
    }

    /// A mapping's entries, or none for any other node.
    pub fn entries(&self) -> &[(String, Node)] {
        match self {
            Node::Map { entries, .. } => entries,
            _ => &[],
        }
    }

    /// A sequence's items, or none for any other node.
    pub fn items(&self) -> &[Node] {
        match self {
            Node::Seq { items, .. } => items,
            _ => &[],
        }
    }

    /// The node as JSON, as the flow checker's strict loader reads it: a
    /// plain `true` or `false` a boolean, a plain whole number a number, a
    /// plain null a null, every other scalar a string, a mapping in the order
    /// written.
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Node::Scalar { .. } if self.is_null() => serde_json::Value::Null,
            Node::Scalar { text, .. } => {
                if let Some(b) = self.boolean() {
                    serde_json::Value::Bool(b)
                } else if let Some(n) = self.integer() {
                    serde_json::Value::from(n)
                } else {
                    serde_json::Value::String(text.clone())
                }
            }
            Node::Seq { items, .. } => {
                serde_json::Value::Array(items.iter().map(Node::to_json).collect())
            }
            Node::Map { entries, .. } => serde_json::Value::Object(
                entries
                    .iter()
                    .map(|(k, v)| (k.clone(), v.to_json()))
                    .collect(),
            ),
        }
    }

    /// A null scalar: empty and plain, or `null` or `~` written plain.
    pub fn is_null(&self) -> bool {
        matches!(self, Node::Scalar { text, plain: true, .. } if text.is_empty() || text == "null" || text == "~")
    }
}

enum Open {
    Seq(Vec<Node>, usize),
    /// A mapping's entries, the key awaiting its value, its line, its keys'
    /// lines, and its keys as a set, so a repeated key is found by one
    /// look, never by comparing each key with every earlier one, quadratic
    /// in the keys (ninth production review N-4).
    Map(
        Vec<(String, Node)>,
        Option<(String, usize)>,
        usize,
        Vec<usize>,
        std::collections::HashSet<String>,
    ),
}

fn line_of(span: &Span) -> usize {
    span.start.line()
}

/// How an open collection is written.
#[derive(Clone, Copy)]
enum Written {
    /// In flow style, closed by the character, or by none where it is a
    /// single pair inside `[ … ]`.
    Flow(Option<char>),
    /// In block style, its key or `-` at the column.
    Block(usize),
}

/// The column of the key or `-` of the innermost block collection open,
/// where PyYAML's scanner holds its indentation.
fn block_column(written: &[Written]) -> Option<usize> {
    written.iter().rev().find_map(|w| match w {
        Written::Block(column) => Some(*column),
        Written::Flow(_) => None,
    })
}

/// The words for a tag (D712), the flow checker's.
const TAG: &str = "a tag is refused: a value is read as it is written";
/// The words for an alias, the flow checker's.
const ALIAS: &str = "an alias is refused: a flow description writes each thing once";

/// The opening quote of the quoted scalar whose span begins at `start`, at
/// its tag or anchor where it has one, or the first quote outside a comment
/// from `start`.
fn opening(chars: &[char], start: usize) -> Option<usize> {
    let mut comment = false;
    for (i, c) in chars.iter().enumerate().skip(start) {
        match c {
            '\n' | '\r' => comment = false,
            '#' if i == 0 || matches!(chars[i - 1], ' ' | '\t' | '\n' | '\r') => comment = true,
            '\'' | '"' if !comment => return Some(i),
            _ => {}
        }
    }
    None
}

/// The closing quote of the quoted scalar opening at `open`, or the text's
/// end.
fn closing(chars: &[char], open: usize) -> usize {
    let quote = chars[open];
    let mut i = open + 1;
    while i < chars.len() {
        match chars[i] {
            '\\' if quote == '"' => i += 2,
            '\'' if quote == '\'' && chars.get(i + 1) == Some(&'\'') => i += 2,
            c if c == quote => return i,
            _ => i += 1,
        }
    }
    chars.len()
}

/// Each line the quoted scalar opening at `open` continues onto indented
/// with spaces past `column`, the key or `-` of the block collection
/// holding it, as YAML 1.2 requires (D711), in saphyr-parser's words, which
/// it refuses with where its own indentation is as deep.
fn continuation(chars: &[char], open: usize, column: usize) -> Result<(), YamlError> {
    let close = closing(chars, open);
    let mut i = open + 1;
    while i < close {
        let c = chars[i];
        i += 1;
        // an escaped line break begins a line too
        if !(c == '\n' || (c == '\r' && chars.get(i) != Some(&'\n'))) {
            continue;
        }
        // a line the scalar continues onto, from its first column to its
        // closing quote at most
        let mut col = 0;
        while col <= column && i <= close && i < chars.len() {
            match chars[i] {
                ' ' => {}
                '\t' => {
                    return Err(YamlError {
                        line: line_at(chars, i),
                        message: "tab cannot be used as indentation".to_string(),
                    });
                }
                '\n' | '\r' => break,
                _ => {
                    return Err(YamlError {
                        line: line_at(chars, open),
                        message: "invalid indentation in quoted scalar".to_string(),
                    });
                }
            }
            col += 1;
            i += 1;
        }
    }
    Ok(())
}

/// PyYAML's words for a tab it refuses where it looks for a token, the
/// flow checker's (D710).
const TAB: &str = "found character '\\t' that cannot start any token";
/// PyYAML's words for a tab right after a block scalar's indicators.
const TAB_AFTER_INDICATORS: &str = "expected chomping or indentation indicators, but found '\\t'";
/// PyYAML's words for a tab after a block scalar's indicators and a space.
const TAB_IN_HEADER: &str = "expected a comment or a line break, but found '\\t'";

/// The 1-indexed line of the character at `at`.
fn line_at(chars: &[char], at: usize) -> usize {
    let breaks = chars[..at]
        .iter()
        .enumerate()
        .filter(|&(i, c)| *c == '\n' || (*c == '\r' && chars.get(i + 1) != Some(&'\n')))
        .count();
    breaks + 1
}

/// The tabs of a text judged as PyYAML's scanner takes them (D710): text
/// inside a quoted scalar, a block scalar's content and a comment, and
/// refused anywhere else. Each is judged in the text's order, from the
/// spans of the parser's events, before the event after it is taken.
struct Tabs<'a> {
    chars: &'a [char],
    /// every tab before this index is judged
    judged: usize,
}

impl Tabs<'_> {
    fn refused(&self, at: usize, message: &str) -> YamlError {
        YamlError {
            line: line_at(self.chars, at),
            message: message.to_string(),
        }
    }

    /// The tabs before `to`, between tokens, where only a comment holds one.
    /// A comment's `#` begins a line or follows a blank, as saphyr-parser
    /// refuses one that does not, and a plain scalar may hold `#`.
    fn between(&mut self, to: usize) -> Result<(), YamlError> {
        let to = to.min(self.chars.len());
        let mut comment = false;
        for i in self.judged..to {
            match self.chars[i] {
                '\n' | '\r' => comment = false,
                '#' if i == 0 || matches!(self.chars[i - 1], ' ' | '\t' | '\n' | '\r') => {
                    comment = true;
                }
                '\t' if !comment => return Err(self.refused(i, TAB)),
                _ => {}
            }
        }
        self.judged = self.judged.max(to);
        Ok(())
    }

    /// The tabs of a plain scalar ending before `to`: PyYAML ends a plain
    /// scalar at a tab and then refuses the tab.
    fn plain(&mut self, to: usize) -> Result<(), YamlError> {
        let to = to.min(self.chars.len());
        if let Some(i) = (self.judged..to).find(|&i| self.chars[i] == '\t') {
            return Err(self.refused(i, TAB));
        }
        self.judged = self.judged.max(to);
        Ok(())
    }

    /// A quoted scalar whose span begins at `start`, at its tag where it has
    /// one: the tabs before its opening quote, between tokens, and its own,
    /// which are text. Its span ends past the blanks and the comment after
    /// its closing quote, so the closing quote is found here.
    fn quoted(&mut self, start: usize) -> Result<(), YamlError> {
        let Some(open) = opening(self.chars, start) else {
            return Ok(());
        };
        self.between(open)?;
        self.judged = self.judged.max(closing(self.chars, open) + 1);
        Ok(())
    }

    /// A block scalar whose span is `start..end`, at its tag where it has
    /// one: the tabs before its indicator, between tokens; on its header's
    /// line, where only a comment holds one; and its content's, which are
    /// text. The parser ends its span at a tab before its content's
    /// indentation, which is then judged between tokens, as PyYAML ends
    /// the scalar there and refuses the tab.
    fn block(&mut self, start: usize, end: usize) -> Result<(), YamlError> {
        let chars = self.chars;
        let Some(indicator) = (start..chars.len()).find(|&i| matches!(chars[i], '|' | '>')) else {
            return Ok(());
        };
        self.between(indicator)?;
        // past the chomping and the indentation indicators, in either order
        let mut i = indicator + 1;
        while i < indicator + 3 && matches!(chars.get(i), Some('+' | '-' | '1'..='9')) {
            i += 1;
        }
        if chars.get(i) == Some(&'\t') {
            return Err(self.refused(i, TAB_AFTER_INDICATORS));
        }
        while chars.get(i) == Some(&' ') {
            i += 1;
        }
        if chars.get(i) == Some(&'\t') {
            return Err(self.refused(i, TAB_IN_HEADER));
        }
        self.judged = self.judged.max(end);
        Ok(())
    }

    /// Where the parser refused the text at `at` with `info`: a tab PyYAML
    /// refuses before that point, or the tab the refusal stands for where
    /// saphyr-parser places it at the start of the block or plain scalar
    /// holding the tab. A tab indenting a quoted scalar's continuation line
    /// is refused in the parser's words, the flow checker's (D711), but
    /// that a tab before the scalar's opening quote is refused first.
    fn refusal(&mut self, at: usize, info: &str) -> Option<YamlError> {
        let chars = self.chars;
        let first_tab = |from: usize| (from..chars.len()).find(|&i| chars[i] == '\t');
        let judged = match info {
            "tab cannot be used as indentation" => {
                opening(chars, self.judged).map_or(Ok(()), |open| self.between(open))
            }
            // its header's line, and the tab beginning its content's first
            "a block scalar content cannot start with a tab" => {
                let eol = (at..chars.len())
                    .find(|&i| matches!(chars[i], '\n' | '\r'))
                    .unwrap_or(chars.len());
                let end = first_tab(eol).map_or(chars.len(), |t| t + 1);
                self.block(at, eol).and_then(|()| self.plain(end))
            }
            "while scanning a plain scalar, found a tab" => {
                let end = first_tab(at).map_or(chars.len(), |t| t + 1);
                self.between(at).and_then(|()| self.plain(end))
            }
            _ => self.between(at + 1),
        };
        judged.err()
    }
}

/// How deep a description's collections may nest, which no module comes
/// near, so no walk or drop over the tree overflows the stack, as one over a
/// tree 300,000 deep would (YAML-DEPTH). `check-flows.py`'s `NESTING`.
pub const NESTING: usize = 64;

/// The document a text holds, as a tree; an empty text is a null scalar.
pub fn load(text: &str) -> Result<Node, YamlError> {
    // a byte-order mark at the start is no part of the text, as YAML reads
    // it (fifth production review)
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut parser = Parser::new_from_str(text);
    let chars: Vec<char> = text.chars().collect();
    // how each open collection is written
    let mut written: Vec<Written> = Vec::new();
    let mut tabs = text.contains('\t').then(|| Tabs {
        chars: &chars,
        judged: 0,
    });
    let mut stack: Vec<Open> = Vec::new();
    let mut root: Option<Node> = None;
    let mut documents = 0;

    fn place(stack: &mut [Open], root: &mut Option<Node>, node: Node) -> Result<(), YamlError> {
        match stack.last_mut() {
            None => {
                *root = Some(node);
                Ok(())
            }
            Some(Open::Seq(items, _)) => {
                items.push(node);
                Ok(())
            }
            Some(Open::Map(entries, key, _, key_lines, seen)) => match key.take() {
                None => match node {
                    Node::Scalar { text, line, .. } => {
                        if !seen.insert(text.clone()) {
                            return Err(YamlError {
                                line,
                                message: format!("the key '{text}' appears twice in one mapping"),
                            });
                        }
                        *key = Some((text, line));
                        Ok(())
                    }
                    other => Err(YamlError {
                        line: other.line(),
                        message: "a mapping's key is a scalar".to_string(),
                    }),
                },
                Some((k, line)) => {
                    entries.push((k, node));
                    key_lines.push(line);
                    Ok(())
                }
            },
        }
    }

    while let Some(next) = parser.next_event() {
        let (event, span) = match next {
            Ok(next) => next,
            Err(e) => {
                if let Some(refused) = tabs
                    .as_mut()
                    .and_then(|t| t.refusal(e.marker().index(), e.info()))
                {
                    return Err(refused);
                }
                return Err(YamlError {
                    line: e.marker().line(),
                    // in PyYAML's words, which the flow checker's messages follow
                    message: match e.info() {
                        "mapping values are not allowed in this context" => {
                            "mapping values are not allowed here".to_string()
                        }
                        // an alias whose anchor, refused, was never taken
                        "while parsing node, found unknown anchor" => ALIAS.to_string(),
                        other => other.to_string(),
                    },
                });
            }
        };
        if let Some(tabs) = tabs.as_mut() {
            let (start, end) = (span.start.index(), span.end.index());
            match &event {
                Event::Scalar(_, ScalarStyle::Plain, ..) => {
                    tabs.between(start)?;
                    tabs.plain(end)?;
                }
                Event::Scalar(_, ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted, ..) => {
                    tabs.quoted(start)?;
                }
                Event::Scalar(_, ScalarStyle::Literal | ScalarStyle::Folded, ..) => {
                    tabs.block(start, end)?;
                }
                // the stream's end among them, at the text's end
                _ => tabs.between(start)?,
            }
        }
        if let Event::Scalar(_, ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted, ..) = event
            && let Some(column) = block_column(&written)
            && let Some(open) = opening(&chars, span.start.index())
        {
            continuation(&chars, open, column)?;
        }
        let line = line_of(&span);
        match event {
            Event::StreamStart | Event::StreamEnd | Event::DocumentEnd | Event::Nothing => {}
            Event::DocumentStart(_) => {
                documents += 1;
                if documents > 1 {
                    return Err(YamlError {
                        line,
                        message: "a description is one document".to_string(),
                    });
                }
            }
            Event::Alias(_) => {
                return Err(YamlError {
                    line,
                    message: ALIAS.to_string(),
                });
            }
            Event::Scalar(value, style, anchor, tag) => {
                if anchor != 0 {
                    return Err(YamlError {
                        line,
                        message: "an anchor is refused".to_string(),
                    });
                }
                if tag.is_some() {
                    return Err(YamlError {
                        line,
                        message: TAG.to_string(),
                    });
                }
                if let Some(Written::Flow(Some(close))) = written.last()
                    && style == ScalarStyle::Plain
                    && value.contains('?')
                {
                    return Err(YamlError {
                        line,
                        message: format!("expected ',' or '{close}', but got '?'"),
                    });
                }
                let node = Node::Scalar {
                    text: value.into_owned(),
                    plain: style == ScalarStyle::Plain,
                    line,
                };
                place(&mut stack, &mut root, node)?;
            }
            Event::SequenceStart(anchor, _) | Event::MappingStart(anchor, _) if anchor != 0 => {
                return Err(YamlError {
                    line,
                    message: "an anchor is refused".to_string(),
                });
            }
            Event::SequenceStart(_, Some(_)) | Event::MappingStart(_, Some(_)) => {
                return Err(YamlError {
                    line,
                    message: TAG.to_string(),
                });
            }
            Event::SequenceStart(..) | Event::MappingStart(..) if stack.len() >= NESTING => {
                return Err(YamlError {
                    line,
                    message: format!(
                        "the description nests deeper than {NESTING} levels, which no flow needs"
                    ),
                });
            }
            Event::SequenceStart(..) => {
                written.push(match chars.get(span.start.index()) {
                    Some('[') => Written::Flow(Some(']')),
                    _ if matches!(written.last(), Some(Written::Flow(_))) => Written::Flow(None),
                    Some('-') => Written::Block(span.start.col()),
                    // an indentless sequence, whose span begins past its
                    // first `-`, which is at its mapping's key's column
                    _ => Written::Block(block_column(&written).unwrap_or(0)),
                });
                stack.push(Open::Seq(Vec::new(), line));
            }
            Event::MappingStart(..) => {
                written.push(match chars.get(span.start.index()) {
                    Some('{') => Written::Flow(Some('}')),
                    _ if matches!(written.last(), Some(Written::Flow(_))) => Written::Flow(None),
                    _ => Written::Block(span.start.col()),
                });
                stack.push(Open::Map(
                    Vec::new(),
                    None,
                    line,
                    Vec::new(),
                    std::collections::HashSet::new(),
                ));
            }
            Event::SequenceEnd | Event::MappingEnd => {
                written.pop();
                let node = match stack.pop() {
                    Some(Open::Seq(items, line)) => Node::Seq { items, line },
                    Some(Open::Map(entries, _, line, key_lines, _)) => Node::Map {
                        entries,
                        key_lines,
                        line,
                        index: KeyIndex::default(),
                    },
                    None => {
                        return Err(YamlError {
                            line,
                            message: "a collection closes that never opened".to_string(),
                        });
                    }
                };
                place(&mut stack, &mut root, node)?;
            }
        }
    }
    Ok(root.unwrap_or(Node::Scalar {
        text: String::new(),
        plain: true,
        line: 1,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key's line in a large mapping is found by an index, since a search
    /// of its keys for each finding's line is quadratic in them (thirteenth
    /// production review D).
    #[test]
    fn a_keys_line_in_a_large_mapping_is_found_by_its_index() {
        let n = 50_000;
        let text: String = (0..n).map(|i| format!("k{i}: {i}\n")).collect();
        let doc = load(&text).unwrap();
        let t = std::time::Instant::now();
        for i in (0..n).rev() {
            assert_eq!(doc.line_at(&[Seg::Key(format!("k{i}"))]), i + 1);
        }
        assert!(matches!(doc.get("k7"), Some(Node::Scalar { text, .. }) if text == "7"));
        let took = t.elapsed().as_secs_f64();
        assert!(took < 3.0, "50,000 keys' lines found in {took:.2} s");
    }

    /// A description nested past the bound is refused with its line, and
    /// one nested 300,000 deep is refused as promptly, nothing built of it
    /// (YAML-DEPTH).
    #[test]
    fn a_description_nested_past_its_bound_is_refused() {
        let at = |depth: usize| format!("x:\n  {}z\n", "- ".repeat(depth));
        assert!(load(&at(NESTING - 2)).is_ok());
        let refused = load(&at(NESTING)).unwrap_err();
        assert_eq!(refused.line, 2);
        assert!(
            refused.message.contains("deeper than 64 levels"),
            "{}",
            refused.message
        );
        let deep = load(&at(300_000)).unwrap_err();
        assert!(deep.message.contains("deeper than 64 levels"));
    }

    #[test]
    fn a_mapping_keeps_its_order_and_lines() {
        let doc =
            load("module: service\ntypes:\n  Job:\n    states: { OPEN: {}, DONE: {} }\n").unwrap();
        assert_eq!(doc.get("module").and_then(Node::text), Some("service"));
        let job = doc.get("types").and_then(|t| t.get("Job")).unwrap();
        assert_eq!(job.line(), 4);
        let states: Vec<&str> = job
            .get("states")
            .unwrap()
            .entries()
            .iter()
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(states, ["OPEN", "DONE"]);
    }

    /// An empty block scalar ending the text is empty, as PyYAML, the
    /// reference loader, reads it, where saphyr-parser before 0.3 read a
    /// newline (its issue 143).
    #[test]
    fn an_empty_block_scalar_ending_the_text_is_empty() {
        for text in ["a: |\n", "a: |", "a: >\n"] {
            let doc = load(text).unwrap();
            assert_eq!(doc.get("a").unwrap().text(), Some(""), "{text:?}");
        }
    }

    /// A block scalar begins on its indicator's line, as PyYAML marks it,
    /// so a finding on its value names the line its key is on, as the flow
    /// checker's does; saphyr-parser before 0.4 began it on its first line
    /// of content.
    #[test]
    fn a_block_scalar_begins_on_its_indicators_line() {
        for text in ["a: 1\nb: |\n  text\n", "a: 1\nb: >\n  text\n"] {
            assert_eq!(load(text).unwrap().get("b").unwrap().line(), 2, "{text:?}");
        }
    }

    /// A clipped block scalar keeps one line break where the text ends in a
    /// line of indentation alone, as PyYAML reads it; saphyr-parser before
    /// 0.4.1 added a second.
    #[test]
    fn a_clipped_block_scalar_ending_in_indentation_keeps_one_line_break() {
        for text in ["a: |\n b\n ", "a: >\n b\n "] {
            let doc = load(text).unwrap();
            assert_eq!(doc.get("a").unwrap().text(), Some("b\n"), "{text:?}");
        }
    }

    /// A plain scalar in a flow collection may end in `-`, as PyYAML reads
    /// `[x -]`; saphyr-parser before 0.4.1 refused it.
    #[test]
    fn a_plain_scalar_in_a_flow_collection_may_end_in_a_dash() {
        let doc = load("a: [x -]\n").unwrap();
        let items: Vec<_> = doc
            .get("a")
            .unwrap()
            .items()
            .iter()
            .map(Node::text)
            .collect();
        assert_eq!(items, [Some("x -")]);
    }

    #[test]
    fn only_a_plain_true_or_false_is_a_boolean() {
        let doc = load("a: true\nb: NO\nc: 'true'\nd: TRUE\ne: yes\n").unwrap();
        assert_eq!(doc.get("a").unwrap().boolean(), Some(true));
        for k in ["b", "c", "d", "e"] {
            assert_eq!(doc.get(k).unwrap().boolean(), None, "{k}");
        }
        assert_eq!(doc.get("b").and_then(Node::text), Some("NO"));
    }

    #[test]
    fn a_path_is_reported_at_its_key_or_its_deepest_prefix() {
        let doc = load("module: m\ntypes:\n  Job:\n    states:\n      - A\n      - B\n").unwrap();
        let at = |p: &[&str]| {
            let path: Vec<Seg> = p
                .iter()
                .map(|s| {
                    s.parse()
                        .map_or_else(|_| Seg::Key(s.to_string()), Seg::Index)
                })
                .collect();
            doc.line_at(&path)
        };
        assert_eq!(at(&["types", "Job"]), 3);
        assert_eq!(at(&["types", "Job", "states", "1"]), 6);
        assert_eq!(at(&["types", "Job", "nothing", "here"]), 3);
        assert_eq!(at(&["absent"]), 1);
    }

    #[test]
    fn a_question_mark_inside_a_flow_collection_is_refused() {
        let err = load("a: 1\nphoto: { type: file? }\n").unwrap_err();
        assert_eq!(err.line, 2);
        assert!(load("photo: [ok, why?]\n").is_err());
        // in block style, and quoted, it is text
        assert_eq!(
            load("q: why?\n").unwrap().get("q").and_then(Node::text),
            Some("why?")
        );
        assert!(load("p: { q: 'why?' }\n").is_ok());
        // a multi-byte character before the collection leaves it found
        assert!(load("é: { type: file? }\n").is_err());
    }

    /// A tab is refused where PyYAML's scanner, the flow checker's, refuses
    /// it, at its line and in its words: between tokens, in or after a
    /// plain scalar, before a comment, on a block scalar's header, and on a
    /// line of its content before its indentation (D710).
    #[test]
    fn a_tab_is_refused_where_the_flow_checker_refuses_it() {
        for (text, line, message) in [
            ("a:\tb\n", 1, TAB),
            ("a: \tb\n", 1, TAB),
            ("a: b\tc\n", 1, TAB),
            ("a: b\t\n", 1, TAB),
            ("a: b\t# c\n", 1, TAB),
            ("a: \"b\"\t\n", 1, TAB),
            ("a: [b,\tc]\n", 1, TAB),
            ("a: {b:\tc}\n", 1, TAB),
            ("- \tb\n", 1, TAB),
            ("\ta: 1\n", 1, TAB),
            ("\u{FEFF}\ta: 1\n", 1, TAB),
            ("a: 1\n\t\nb: 2\n", 2, TAB),
            ("a: 1\n\t# c\n", 2, TAB),
            ("a: 1\r\n\t\r\nb: 2\r\n", 2, TAB),
            ("a: 1\n...\t\n", 2, TAB),
            ("a: [b,\n\tc]\n", 2, TAB),
            ("a: b\n  \tc\n", 2, TAB),
            ("?\ta\n: b\n", 1, TAB),
            ("a: |\t\n  b\n", 1, TAB_AFTER_INDICATORS),
            ("a: |2\t\n   b\n", 1, TAB_AFTER_INDICATORS),
            ("a: | \t\n  b\n", 1, TAB_IN_HEADER),
            ("a: |\n  b\n\t\n  c\n", 3, TAB),
            ("a:\n  b: |\n  \tx\n", 3, TAB),
            // where saphyr-parser refuses the text itself, in its own words
            ("a:\n\tb: 1\n", 2, TAB),
            ("a: b\n\tc\n", 2, TAB),
            ("a: |\n\tb\n", 2, TAB),
            ("a:\n- - x\n- |\n\tb\n", 4, TAB),
        ] {
            let refused = load(text).unwrap_err();
            assert_eq!(
                (refused.line, refused.message.as_str()),
                (line, message),
                "{text:?}"
            );
        }
    }

    /// Each line a quoted scalar continues onto is indented with spaces past
    /// the key or `-` of the block collection holding it, as YAML 1.2
    /// requires, in saphyr-parser's words, the flow checker's (D711).
    #[test]
    fn a_quoted_scalar_continues_past_its_block_collection() {
        const UNDER: &str = "invalid indentation in quoted scalar";
        const INDENTED: &str = "tab cannot be used as indentation";
        for (text, line, message) in [
            // which saphyr-parser refuses itself
            ("a: \"b\nc\"\n", 1, UNDER),
            ("a:\n  b: \"c\n  d\"\n", 2, UNDER),
            ("a: \"b\n\tc\"\n", 2, INDENTED),
            ("a: 'b\n\tc'\n", 2, INDENTED),
            ("a: \"b\n\t\n c\"\n", 2, INDENTED),
            ("a:\t\"b\n\tc\"\n", 1, TAB),
            // which it reads: a sequence's entry reaching its `-`, an
            // indentless sequence's included, and a flow collection's
            ("a:\n  - \"b\n  c\"\n", 2, UNDER),
            ("- \"b\nc\"\n", 1, UNDER),
            ("- \"b\n\tc\"\n", 2, INDENTED),
            ("a:\n- \"b\nc\"\n", 2, UNDER),
            ("a: [b, \"c\nd\"]\n", 1, UNDER),
            ("a: {b: \"c\n\td\"}\n", 2, INDENTED),
            // its closing quote, the line after an escaped line break, past
            // an escaped quote and a doubled one, and a mapping a
            // sequence's entry holds
            ("- \"b\n\"\n", 1, UNDER),
            ("- \"b\\\nc\"\n", 1, UNDER),
            ("- \"b\\\"\nc\"\n", 1, UNDER),
            ("- 'b''\nc'\n", 1, UNDER),
            ("- a: \"b\n  c\"\n", 1, UNDER),
        ] {
            let refused = load(text).unwrap_err();
            assert_eq!(
                (refused.line, refused.message.as_str()),
                (line, message),
                "{text:?}"
            );
        }
        for (text, value) in [
            ("a: \"b\n c\"\n", "b c"),
            ("a: \"b\n \tc\"\n", "b c"),
            ("a: \"b\n\n c\"\n", "b\nc"),
        ] {
            let doc = load(text).unwrap();
            assert_eq!(doc.get("a").and_then(Node::text), Some(value), "{text:?}");
        }
        // a sequence's entry past its `-`, an indentless one's past its
        // mapping's key, a flow collection's past the key holding it, and a
        // quoted scalar outside any block collection
        let entry = load("a:\n  - \"b\n   c\"\n").unwrap();
        assert_eq!(entry.get("a").unwrap().items()[0].text(), Some("b c"));
        let indentless = load("a:\n- \"b\n c\"\n").unwrap();
        assert_eq!(indentless.get("a").unwrap().items()[0].text(), Some("b c"));
        let flow = load("a: [\n \"b\n c\"]\n").unwrap();
        assert_eq!(flow.get("a").unwrap().items()[0].text(), Some("b c"));
        let pair = load("a: [b: \"c\n d\"]\n").unwrap();
        let pair = &pair.get("a").unwrap().items()[0];
        assert_eq!(pair.get("b").and_then(Node::text), Some("c d"));
        assert_eq!(load("\"b\nc\"\n").unwrap().text(), Some("b c"));
        assert_eq!(load("[\"b\nc\"]\n").unwrap().items()[0].text(), Some("b c"));
    }

    /// A tag is refused, as a value is read as it is written, in the flow
    /// checker's words (D712).
    #[test]
    fn a_tag_is_refused() {
        for (text, line) in [
            ("a: !!str 1\n", 1),
            ("a: !!int \"1\"\n", 1),
            ("a: !foo b\n", 1),
            ("a: ! b\n", 1),
            ("a: [!t b]\n", 1),
            ("a: !!map\n  b: c\n", 1),
            ("a: !t\n  - b\n", 1),
            ("a: 1\nb: !!str\n  c\n", 2),
            ("!!map\na: b\n", 1),
        ] {
            let refused = load(text).unwrap_err();
            assert_eq!(
                (refused.line, refused.message.as_str()),
                (line, TAG),
                "{text:?}"
            );
        }
    }

    /// A tab is text inside a quoted scalar, a block scalar's content at or
    /// past its indentation, and a comment, as PyYAML reads it (D710).
    #[test]
    fn a_tab_is_text_in_a_quoted_or_block_scalar_and_a_comment() {
        for (text, value) in [
            ("a: \"b\tc\"\n", "b\tc"),
            ("a: 'b\tc'\n", "b\tc"),
            ("a: \"b\t\n  c\"\n", "b c"),
            ("a: |\n  b\tc\n", "b\tc\n"),
            ("a: |\n \tb\n", "\tb\n"),
            ("a: |2\n   \tb\n", " \tb\n"),
            ("a: >\n  b\n  \tc\n", "b\n\tc\n"),
            ("a: | # c\td\n  b\n", "b\n"),
            ("a: b # c\td\n", "b"),
            ("# c\td\na: b\n", "b"),
        ] {
            let doc = load(text).unwrap();
            assert_eq!(doc.get("a").and_then(Node::text), Some(value), "{text:?}");
        }
        // a block scalar in a sequence its mapping does not indent
        let doc = load("a:\n- - x\n- |\n \tb\n").unwrap();
        let items = doc.get("a").unwrap().items();
        assert_eq!(items[1].text(), Some("\tb\n"));
    }

    #[test]
    fn a_timestamp_stays_text() {
        let doc = load("at: 2026-01-01T00:00:00Z\n").unwrap();
        assert_eq!(
            doc.get("at").and_then(Node::text),
            Some("2026-01-01T00:00:00Z")
        );
    }

    #[test]
    fn a_repeated_key_is_refused_with_its_line() {
        let err = load("guards:\n  a: deny\n  a: audit\n").unwrap_err();
        assert_eq!(err.line, 3);
        assert!(err.message.contains("appears twice"));
    }

    #[test]
    fn anchors_aliases_and_bad_yaml_are_refused() {
        assert!(load("a: &x 1\nb: *x\n").is_err());
        // an alias, whose anchor is refused before it, in the flow
        // checker's words (D711)
        let refused = load("b: *x\n").unwrap_err();
        assert_eq!((refused.line, refused.message.as_str()), (1, ALIAS));
        assert!(load("a: [1, 2\n").is_err());
        assert!(load("a: 1\n---\nb: 2\n").is_err());
    }
}
