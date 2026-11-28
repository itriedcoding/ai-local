//! Markdown → renderable blocks. Parsing is pure so it can be unit tested;
//! drawing lives in `ui::render`.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpanStyle {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub style: SpanStyle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListItem {
    pub depth: usize,
    pub marker: String,
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Paragraph(Vec<Span>),
    Heading { level: u8, spans: Vec<Span> },
    Code { lang: String, code: String },
    List { ordered: bool, items: Vec<ListItem> },
    Quote(Vec<Block>),
    Rule,
    Table { header: Vec<String>, rows: Vec<Vec<String>> },
}

/// Parse markdown into blocks. Anything pulldown-cmark reports that the app does
/// not model yet degrades to plain text rather than disappearing.
pub fn parse(text: &str) -> Vec<Block> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_SMART_PUNCTUATION);

    let mut builder = Builder::default();
    for event in Parser::new_ext(text, options) {
        builder.event(event);
    }
    builder.finish()
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    quotes: Vec<Vec<Block>>,
    spans: Vec<Span>,
    style: SpanStyle,
    heading: Option<u8>,
    code: Option<(String, String)>,
    list: Option<(bool, Vec<ListItem>)>,
    list_depth: usize,
    item: Option<ListItem>,
    counter: u64,
    table: Option<TableBuilder>,
    cell: Option<String>,
    in_header: bool,
}

#[derive(Default)]
struct TableBuilder {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
    current: Vec<String>,
}

impl Builder {
    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(text) | Event::InlineMath(text) | Event::DisplayMath(text) => {
                let mut style = self.style.clone();
                style.code = true;
                self.push_span(Span {
                    text: text.to_string(),
                    style,
                });
            }
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.text("\n"),
            Event::Rule => self.push_block(Block::Rule),
            Event::TaskListMarker(done) => self.text(if done { "[x] " } else { "[ ] " }),
            Event::Html(text) | Event::InlineHtml(text) => self.text(&text),
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {}
            Tag::Heading { level, .. } => {
                self.spans.clear();
                self.heading = Some(heading_level(level));
            }
            Tag::BlockQuote(_) => self.quotes.push(Vec::new()),
            Tag::CodeBlock(kind) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_lowercase(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((lang, String::new()));
            }
            Tag::List(start) => {
                self.list_depth += 1;
                if self.list.is_none() {
                    self.counter = start.unwrap_or(1);
                    self.list = Some((start.is_some(), Vec::new()));
                }
            }
            Tag::Item => {
                let marker = match self.list.as_ref() {
                    Some((true, _)) => {
                        let m = format!("{}.", self.counter);
                        self.counter += 1;
                        m
                    }
                    _ => "•".to_string(),
                };
                self.item = Some(ListItem {
                    depth: self.list_depth.saturating_sub(1),
                    marker,
                    spans: Vec::new(),
                });
            }
            Tag::Strong => self.style.bold = true,
            Tag::Emphasis => self.style.italic = true,
            Tag::Strikethrough => self.style.strike = true,
            Tag::Link { dest_url, .. } => self.style.link = Some(dest_url.to_string()),
            Tag::Table(_) => {
                self.table = Some(TableBuilder::default());
                self.in_header = false;
            }
            Tag::TableHead => self.in_header = true,
            Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.current.clear();
                }
            }
            Tag::TableCell => self.cell = Some(String::new()),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.flush_paragraph(),
            TagEnd::Heading(level) => {
                let spans = std::mem::take(&mut self.spans);
                if !spans.is_empty() {
                    self.push_block(Block::Heading {
                        level: heading_level(level),
                        spans,
                    });
                }
                self.heading = None;
            }
            TagEnd::BlockQuote(_) => {
                if let Some(quoted) = self.quotes.pop() {
                    if !quoted.is_empty() {
                        self.push_block(Block::Quote(quoted));
                    }
                }
            }
            TagEnd::CodeBlock => {
                if let Some((lang, code)) = self.code.take() {
                    self.push_block(Block::Code { lang, code });
                }
            }
            TagEnd::List(_) => {
                self.list_depth = self.list_depth.saturating_sub(1);
                if self.list_depth == 0 {
                    if let Some((ordered, items)) = self.list.take() {
                        if !items.is_empty() {
                            self.push_block(Block::List { ordered, items });
                        }
                    }
                }
            }
            TagEnd::Item => {
                if let Some(item) = self.item.take() {
                    if let Some((_, items)) = &mut self.list {
                        if !item.spans.is_empty() {
                            items.push(item);
                        }
                    }
                }
            }
            TagEnd::Strong => self.style.bold = false,
            TagEnd::Emphasis => self.style.italic = false,
            TagEnd::Strikethrough => self.style.strike = false,
            TagEnd::Link => self.style.link = None,
            TagEnd::TableHead => {
                // pulldown-cmark wraps the header cells in TableHead without a
                // TableRow, so the header is whatever is pending here.
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.current);
                    if !row.is_empty() {
                        table.header = row;
                    }
                }
                self.in_header = false;
            }
            TagEnd::TableRow => {
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.current);
                    if !row.is_empty() {
                        table.rows.push(row);
                    }
                }
            }
            TagEnd::TableCell => {
                if let (Some(cell), Some(table)) = (self.cell.take(), &mut self.table) {
                    table.current.push(cell.trim().to_string());
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.push_block(Block::Table {
                        header: table.header,
                        rows: table.rows,
                    });
                }
            }
            _ => {}
        }
    }

    fn text(&mut self, text: &str) {
        if let Some((_, code)) = &mut self.code {
            code.push_str(text);
            return;
        }
        if let Some(cell) = &mut self.cell {
            cell.push_str(text);
            return;
        }
        let span = Span {
            text: text.to_string(),
            style: self.style.clone(),
        };
        if self.item.is_some() {
            if let Some(item) = &mut self.item {
                push_span_into(&mut item.spans, span);
            }
            return;
        }
        push_span_into(&mut self.spans, span);
    }

    fn push_span(&mut self, span: Span) {
        if self.item.is_some() {
            if let Some(item) = &mut self.item {
                push_span_into(&mut item.spans, span);
            }
            return;
        }
        push_span_into(&mut self.spans, span);
    }

    fn flush_paragraph(&mut self) {
        if self.spans.is_empty() {
            return;
        }
        let spans = std::mem::take(&mut self.spans);
        // Inside a list item, a paragraph is the item text.
        if let Some(item) = &mut self.item {
            for span in spans {
                push_span_into(&mut item.spans, span);
            }
            return;
        }
        self.push_block(Block::Paragraph(spans));
    }

    fn push_block(&mut self, block: Block) {
        match self.quotes.last_mut() {
            Some(quoted) => quoted.push(block),
            None => self.blocks.push(block),
        }
    }

    fn finish(mut self) -> Vec<Block> {
        self.flush_paragraph();
        while let Some(quoted) = self.quotes.pop() {
            if !quoted.is_empty() {
                self.blocks.push(Block::Quote(quoted));
            }
        }
        if self.blocks.is_empty() && !self.spans.is_empty() {
            let spans = std::mem::take(&mut self.spans);
            self.blocks.push(Block::Paragraph(spans));
        }
        self.blocks
    }
}

fn heading_level(level: pulldown_cmark::HeadingLevel) -> u8 {
    use pulldown_cmark::HeadingLevel::*;
    match level {
        H1 => 1,
        H2 => 2,
        H3 => 3,
        H4 => 4,
        H5 => 5,
        H6 => 6,
    }
}

fn push_span_into(spans: &mut Vec<Span>, span: Span) {
    if span.text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(last) if last.style == span.style => last.text.push_str(&span.text),
        _ => spans.push(span),
    }
}

/// Flatten blocks back to plain text (used by tests and copy helpers).
#[cfg(test)]
pub fn to_plain_text(blocks: &[Block]) -> String {
    let mut out = String::new();
    fn walk(blocks: &[Block], out: &mut String) {
        for block in blocks {
            match block {
                Block::Paragraph(spans) => out.push_str(&spans_text(spans)),
                Block::Heading { level, spans } => {
                    out.push_str(&"#".repeat(*level as usize));
                    out.push(' ');
                    out.push_str(&spans_text(spans));
                }
                Block::Code { code, .. } => out.push_str(code),
                Block::List { items, .. } => {
                    for item in items {
                        out.push_str(&"  ".repeat(item.depth));
                        out.push_str(&item.marker);
                        out.push(' ');
                        out.push_str(&spans_text(&item.spans));
                        out.push('\n');
                    }
                }
                Block::Quote(inner) => walk(inner, out),
                Block::Rule => out.push_str("---"),
                Block::Table { header, rows } => {
                    out.push_str(&header.join(" | "));
                    out.push('\n');
                    for row in rows {
                        out.push_str(&row.join(" | "));
                        out.push('\n');
                    }
                }
            }
            out.push('\n');
        }
    }
    walk(blocks, &mut out);
    out.trim_end().to_string()
}

#[cfg(test)]
fn spans_text(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_paragraphs_and_inline_styles() {
        let blocks = parse("# Title\n\nSome **bold** and *italic* and `code`.");
        assert_eq!(blocks.len(), 2);
        match &blocks[0] {
            Block::Heading { level, spans } => {
                assert_eq!(*level, 1);
                assert_eq!(spans[0].text, "Title");
            }
            other => panic!("expected heading, got {other:?}"),
        }
        match &blocks[1] {
            Block::Paragraph(spans) => {
                assert!(spans.iter().any(|s| s.style.bold && s.text == "bold"));
                assert!(spans.iter().any(|s| s.style.italic && s.text == "italic"));
                assert!(spans.iter().any(|s| s.style.code && s.text == "code"));
            }
            other => panic!("expected paragraph, got {other:?}"),
        }
    }

    #[test]
    fn fenced_code_keeps_language_and_content() {
        let blocks = parse("```rust\nfn main() {}\n```");
        match &blocks[0] {
            Block::Code { lang, code } => {
                assert_eq!(lang, "rust");
                assert!(code.contains("fn main"));
            }
            other => panic!("expected code, got {other:?}"),
        }
    }

    #[test]
    fn lists_are_grouped_with_markers() {
        let blocks = parse("- one\n- two\n\n1. first\n2. second");
        assert_eq!(blocks.len(), 2);
        match &blocks[0] {
            Block::List { ordered, items } => {
                assert!(!ordered);
                assert_eq!(items.len(), 2);
                assert_eq!(items[0].marker, "•");
            }
            other => panic!("expected list, got {other:?}"),
        }
        match &blocks[1] {
            Block::List { ordered, items } => {
                assert!(ordered);
                assert_eq!(items[1].marker, "2.");
            }
            other => panic!("expected ordered list, got {other:?}"),
        }
    }

    #[test]
    fn tables_and_quotes_are_captured() {
        let blocks = parse("| a | b |\n|---|---|\n| 1 | 2 |");
        match &blocks[0] {
            Block::Table { header, rows } => {
                assert_eq!(header, &vec!["a".to_string(), "b".to_string()]);
                assert_eq!(rows[0], vec!["1".to_string(), "2".to_string()]);
            }
            other => panic!("expected table, got {other:?}"),
        }
        let blocks = parse("> quoted **text**");
        match &blocks[0] {
            Block::Quote(inner) => match &inner[0] {
                Block::Paragraph(spans) => assert!(spans.iter().any(|s| s.style.bold)),
                other => panic!("expected paragraph in quote, got {other:?}"),
            },
            other => panic!("expected quote, got {other:?}"),
        }
    }

    #[test]
    fn links_keep_their_target_and_strikethrough_works() {
        let blocks = parse("See [the docs](https://example.com/x) and ~~old~~.");
        match &blocks[0] {
            Block::Paragraph(spans) => {
                let link = spans.iter().find(|s| s.style.link.is_some()).unwrap();
                assert_eq!(link.style.link.as_deref(), Some("https://example.com/x"));
                assert!(spans.iter().any(|s| s.style.strike));
            }
            other => panic!("expected paragraph, got {other:?}"),
        }
    }

    #[test]
    fn unfinished_markdown_still_produces_blocks() {
        // An unclosed `**` is literal text in CommonMark; it must still render.
        let blocks = parse("**still typing");
        assert_eq!(blocks.len(), 1);
        assert!(to_plain_text(&blocks).contains("still typing"));
    }

    #[test]
    fn plain_text_round_trip() {
        let blocks = parse("# H\n\ntext\n\n- a\n- b");
        let text = to_plain_text(&blocks);
        assert!(text.contains("# H"));
        assert!(text.contains("• a"));
        assert!(text.contains("• b"));
    }

    #[test]
    fn empty_input_is_empty() {
        assert!(parse("   \n\n ").is_empty());
    }
}
