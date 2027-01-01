//! The text of one message, cut into bounded fragments that each fill one virtual row.
use crate::chat::Kind;
use gpui::{App, AppContext as _, Entity, SharedString};
use gpui_kit::component::text::TextViewState;
use std::mem;

// Each list item is bounded in both dimensions, even for a minified JSON tool result or
// thousands of short lines. Sealed text never changes; streaming only reshapes the tail.
// The text view parses up to 4 KiB in the frame that first lays it out, so a fragment and
// its prefix stay below that: a taller parse would land later and move the rows below it.
pub(super) const BLOCK_BYTES: usize = 3840;
const PREFIX_BYTES: usize = 200;
pub(super) const BLOCK_LINES: usize = 24;
/// Markdown waits for the end of a paragraph, list or table, up to this many lines.
pub(super) const MARKDOWN_LINES: usize = 96;
// One tool result or diagnostic stream must not own the transcript for the rest of the
// session. The timeline keeps the head of the output and says where it stopped.
pub(super) const OUTPUT_BYTES: usize = 256 * 1024;
pub(super) const CLIPPED: &str = "… Saída cortada: o chat mostra até 256 KiB por item.";
/// Keeps the rest of a cut line literal: without it, `~~~` or `#` would start a block.
const MID_LINE: &str = "\u{200b}";

/// The fence a line opens, or the run of marks that may close one.
fn fence_marks(line: &str) -> Option<(u8, usize, &str)> {
    let line = line.trim();
    let mark = *line.as_bytes().first().filter(|b| matches!(b, b'`' | b'~'))?;
    let count = line.bytes().take_while(|&b| b == mark).count();
    (count >= 3).then(|| (mark, count, line[count..].trim()))
}

struct Fence {
    mark: u8,
    count: usize,
    /// Reopens the fence in the next fragment.
    opening: SharedString,
}

/// What a fragment inherits from the text before it, so each one is a complete document.
#[derive(Default)]
struct Markdown {
    fence: Option<Fence>,
    line: usize,
    mid_line: bool,
}

impl Markdown {
    /// Read the line that just ended. Byte cuts inside a line cannot invent a fence.
    fn end_line(&mut self, tail: &str) {
        let line = &tail[mem::replace(&mut self.line, tail.len())..];
        if mem::take(&mut self.mid_line) {
            return;
        }
        let Some((mark, count, info)) = fence_marks(line) else { return };
        match &self.fence {
            Some(open) => {
                if mark == open.mark && count >= open.count && info.is_empty() {
                    self.fence = None;
                }
            }
            None if mark == b'~' || !info.contains('`') => {
                let language = info.split_whitespace().next().filter(|s| s.len() <= 32).unwrap_or("");
                let marks = char::from(mark).to_string().repeat(count.min(PREFIX_BYTES / 2));
                self.fence = Some(Fence { mark, count, opening: format!("{marks}{language}\n").into() });
            }
            None => {}
        }
    }

    fn cut(&mut self, prefix: Option<&SharedString>, tail: &str) -> Option<SharedString> {
        self.line = 0;
        self.mid_line = !tail.ends_with('\n');
        if let Some(fence) = &self.fence {
            return Some(fence.opening.clone());
        }
        if self.mid_line {
            return Some(MID_LINE.into());
        }
        table_header(prefix, tail)
    }
}

/// A table cut between two rows repeats its header, or the rest would be plain text.
fn table_header(prefix: Option<&SharedString>, tail: &str) -> Option<SharedString> {
    if tail.ends_with("\n\n") || tail.ends_with("\n\r\n") {
        return None;
    }
    let Some((_, paragraph)) = tail.rsplit_once("\n\n") else {
        return prefix.filter(|p| p.contains('|')).cloned().or_else(|| header_of(tail));
    };
    header_of(paragraph)
}

fn header_of(paragraph: &str) -> Option<SharedString> {
    let mut ends = paragraph.match_indices('\n').map(|(i, _)| i + 1);
    let (first, second) = (ends.next()?, ends.next()?);
    let rule = paragraph[first..second].trim();
    (second <= PREFIX_BYTES
        && paragraph[..first].contains('|')
        && rule.contains('-')
        && rule.chars().all(|c| matches!(c, '|' | ':' | '-' | ' ')))
    .then(|| paragraph[..second].to_owned().into())
}

/// Show text as written: the view parses Markdown, so wrap it in a longer fence than its own.
fn literal(text: &str) -> String {
    let (mut longest, mut run) = (2, 0);
    for b in text.bytes() {
        run = if b == b'~' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let mut source = String::with_capacity(longest + text.len() + 2);
    source.extend(std::iter::repeat_n('~', longest + 1));
    source.push('\n');
    source.push_str(text);
    source
}

pub(super) struct Block {
    pub visible: SharedString,
    newline: bool,
    // If a byte cut (rather than a newline) ends this diff block, the next block
    // continues a logical line of this kind. No look-back through earlier rows.
    pub next_sign: Option<char>,
    prefix: Option<SharedString>,
    shown: Shown,
}

/// The selectable rendering of a fragment, created when its row is first drawn.
#[derive(Default)]
struct Shown {
    view: Option<Entity<TextViewState>>,
    stale: bool,
}

#[derive(Default)]
pub(super) struct Body {
    pub blocks: Vec<Block>,
    pub tail: String,
    lines: usize,
    snapshot: Option<SharedString>,
    // Tool output and prompts stay literal; answers and reasoning are Markdown.
    markdown: Option<Markdown>,
    prefix: Option<SharedString>,
    shown: Shown,
    /// The first line names a tool and is drawn apart from its output.
    headed: bool,
    diff: bool,
    // Only tool output, diffs and diagnostics are bounded; answers and prompts stay whole.
    capped: bool,
    bytes: usize,
    pub clipped: bool,
}

impl Body {
    pub fn new(kind: Kind) -> Self {
        Self {
            markdown: matches!(kind, Kind::Assistant | Kind::Thought).then(Markdown::default),
            headed: kind == Kind::Tool,
            diff: kind == Kind::Code,
            capped: matches!(kind, Kind::Tool | Kind::Code | Kind::Info | Kind::Error),
            ..Self::default()
        }
    }

    /// Start over for a replacement snapshot, updating the first row's view in place.
    pub fn restart(&mut self, kind: Kind) {
        let first = self.blocks.first_mut().map_or(&mut self.shown, |b| &mut b.shown);
        let view = first.view.take();
        *self = Self::new(kind);
        self.shown = Shown { view, stale: true };
    }

    pub fn push(&mut self, text: &str) {
        if self.clipped {
            return;
        }
        let room = if self.capped { OUTPUT_BYTES - self.bytes } else { usize::MAX };
        if text.len() <= room {
            self.bytes += text.len();
            return self.write(text);
        }
        let head = &text[..text.floor_char_boundary(room)];
        self.write(head);
        let open_line = if self.tail.is_empty() {
            self.blocks.last().is_some_and(|b| !b.newline)
        } else {
            !self.tail.ends_with('\n')
        };
        if open_line {
            self.write("\n");
        }
        self.write(CLIPPED);
        self.clipped = true;
    }

    fn write(&mut self, text: &str) {
        self.snapshot = None;
        self.shown.stale = true;
        for mut line in text.split_inclusive('\n') {
            while !line.is_empty() {
                let room = BLOCK_BYTES - self.tail.len();
                let end = line.floor_char_boundary(room.min(line.len()));
                if end == 0 || (self.tail.ends_with('\n') && self.full(line)) {
                    self.seal();
                    continue;
                }
                self.tail.push_str(&line[..end]);
                if line[..end].ends_with('\n') {
                    self.lines += 1;
                    if let Some(markdown) = &mut self.markdown {
                        markdown.end_line(&self.tail);
                    }
                }
                line = &line[end..];
            }
        }
    }

    /// Whether `next`, the start of a line, belongs in a new fragment.
    fn full(&self, next: &str) -> bool {
        let full = self.lines >= BLOCK_LINES || self.tail.len() >= BLOCK_BYTES / 2;
        let Some(markdown) = &self.markdown else { return full };
        let between_blocks = markdown.fence.is_none()
            && (self.tail.ends_with("\n\n") || self.tail.ends_with("\n\r\n"))
            && !next.starts_with(char::is_whitespace);
        (full && between_blocks)
            || self.lines >= MARKDOWN_LINES
            || self.tail.len() + next.len() > BLOCK_BYTES
    }

    fn seal(&mut self) {
        let mut tail = mem::take(&mut self.tail);
        let newline = tail.ends_with('\n');
        let next_sign = (self.diff && !newline).then(|| {
            let sign = |line: &str| match line.as_bytes().first() {
                Some(b'+') => '+',
                Some(b'-') => '-',
                _ => ' ',
            };
            match tail.rsplit_once('\n') {
                Some((_, last)) => sign(last),
                None => self.blocks.last().and_then(|b| b.next_sign).unwrap_or_else(|| sign(&tail)),
            }
        });
        let next_prefix = self.markdown.as_mut().and_then(|m| m.cut(self.prefix.as_ref(), &tail));
        if newline {
            tail.pop();
        }
        self.blocks.push(Block {
            visible: tail.into(),
            newline,
            next_sign,
            prefix: mem::replace(&mut self.prefix, next_prefix),
            shown: Shown { stale: true, ..mem::take(&mut self.shown) },
        });
        self.shown.stale = true;
        self.lines = 0;
    }

    pub fn part(&mut self, n: usize) -> SharedString {
        match self.blocks.get(n) {
            Some(block) => block.visible.clone(),
            None => self.snapshot.get_or_insert_with(|| self.tail.as_str().into()).clone(),
        }
    }

    /// Whether a paragraph ends with this fragment and another one follows.
    pub fn gap_after(&self, n: usize) -> bool {
        self.blocks.get(n).is_some_and(|b| b.visible.ends_with(['\n', '\r']))
            && self.prefix(n + 1).is_none()
    }

    fn prefix(&self, n: usize) -> Option<&SharedString> {
        self.blocks.get(n).map_or(&self.prefix, |b| &b.prefix).as_ref()
    }

    /// Whether code continues into this fragment, and out of it into the next one.
    pub fn code_continues(&self, n: usize) -> (bool, bool) {
        let fenced = |n| self.prefix(n).is_some_and(|p| p.starts_with(['`', '~']));
        (fenced(n), n < self.blocks.len() && fenced(n + 1))
    }

    fn source(&self, n: usize) -> String {
        let text = self.blocks.get(n).map_or(self.tail.as_str(), |b| b.visible.as_str());
        if self.markdown.is_some() {
            return [self.prefix(n).map_or("", |p| p.as_str()), text].concat();
        }
        let output = if self.headed && n == 0 { text.split_once('\n').map_or("", |(_, rest)| rest) } else { text };
        literal(output)
    }

    /// The view of a fragment and whether this call created it.
    pub fn view(&mut self, n: usize, cx: &mut App) -> (Entity<TextViewState>, bool) {
        let shown = self.blocks.get(n).map_or(&self.shown, |b| &b.shown);
        if let Some(view) = &shown.view && !shown.stale {
            return (view.clone(), false);
        }
        let source = self.source(n);
        let shown = self.blocks.get_mut(n).map_or(&mut self.shown, |b| &mut b.shown);
        shown.stale = false;
        if let Some(view) = &shown.view {
            view.update(cx, |state, cx| state.set_text(&source, cx));
            return (view.clone(), false);
        }
        let view = cx.new(|cx| TextViewState::markdown(&source, cx));
        shown.view = Some(view.clone());
        (view, true)
    }

    /// Forget a view that can be rebuilt from the text when its row returns.
    pub fn release_view(&mut self, n: usize) {
        self.blocks.get_mut(n).map_or(&mut self.shown, |b| &mut b.shown).view = None;
    }

    pub fn copy(&self) -> String {
        let size = self.blocks.iter().map(|b| b.visible.len() + usize::from(b.newline)).sum::<usize>();
        let mut text = String::with_capacity(size + self.tail.len());
        for b in &self.blocks {
            text.push_str(&b.visible);
            if b.newline {
                text.push('\n');
            }
        }
        text.push_str(&self.tail);
        text
    }

    /// The whole fenced code that `code`, shown by fragment `n`, was cut from.
    pub fn whole_fence(&self, n: usize, code: &str) -> Option<String> {
        let start: usize = self.blocks[..n].iter().map(|b| b.visible.len() + usize::from(b.newline)).sum();
        let end = start + self.blocks.get(n).map_or(self.tail.len(), |b| b.visible.len());
        let text = self.copy();
        let code = code.trim_end();
        let mut open: Option<(u8, usize, usize)> = None;
        let mut offset = 0;
        let holds = |from: usize, to: usize| from < end && to > start && text[from..to].contains(code);
        for line in text.split_inclusive('\n') {
            let line_start = offset;
            offset += line.len();
            let Some((mark, count, info)) = fence_marks(line) else { continue };
            match open {
                Some((m, c, from)) if m == mark && count >= c && info.is_empty() => {
                    if holds(from, line_start) {
                        return Some(text[from..line_start].trim_end_matches(['\r', '\n']).to_owned());
                    }
                    open = None;
                }
                None if mark == b'~' || !info.contains('`') => open = Some((mark, count, offset)),
                _ => {}
            }
        }
        let (_, _, from) = open?;
        holds(from, text.len()).then(|| text[from..].to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(text: &str) -> Body {
        let mut body = Body::new(Kind::Assistant);
        // Streams split anywhere; the fragments must not depend on it.
        for c in text.chars() {
            body.push(c.encode_utf8(&mut [0; 4]));
        }
        assert_eq!(body.copy(), text);
        body
    }

    #[test]
    fn unicode_and_newlines_survive_block_boundaries_and_delta_splits() {
        let text = format!("{}{}{}", "á🙂".repeat(1300), "\r\n".repeat(57), "fim");
        for kind in [Kind::User, Kind::Assistant] {
            let mut body = Body::new(kind);
            for c in text.chars() {
                body.push(c.encode_utf8(&mut [0; 4]));
            }
            assert_eq!(body.copy(), text);
            assert!(body.blocks.iter().all(|b| b.visible.len() <= BLOCK_BYTES));
        }
    }

    #[test]
    fn long_answers_break_between_paragraphs_not_inside_lists() {
        let list = "- item\n\n  continuação\n".repeat(12);
        let body = answer(&format!("{list}\nParágrafo.\n\nFim"));
        assert_eq!(body.blocks.len(), 1);
        assert!(body.gap_after(0));
        assert_eq!(body.source(1), "Parágrafo.\n\nFim");
    }

    #[test]
    fn code_cut_between_fragments_stays_code_and_copies_whole() {
        let code = "let x = \"é\";\n".repeat(MARKDOWN_LINES * 2);
        let body = answer(&format!("Antes\n\n````rust\n{code}```\n````\n## Depois"));
        assert!(body.blocks.len() >= 2);
        assert_eq!(body.code_continues(0), (false, true));
        assert_eq!(body.code_continues(body.blocks.len()), (true, false));
        for n in 1..body.blocks.len() {
            assert!(body.source(n).starts_with("````rust\nlet x"));
            assert!(!body.gap_after(n - 1));
        }
        let whole = body.whole_fence(1, "let x = \"é\";\nlet x = \"é\";\n").unwrap();
        assert_eq!(whole, format!("{code}```"));
        assert!(body.source(body.blocks.len()).ends_with("````\n## Depois"));
    }

    #[test]
    fn rows_of_a_cut_table_keep_their_header() {
        let header = "| a | b |\n|---|:-:|\n";
        let body = answer(&format!("Veja:\n\n{header}{}", "| 1 | 2 |\n".repeat(MARKDOWN_LINES * 3)));
        assert!(body.blocks.len() >= 3);
        for n in 1..=body.blocks.len() {
            assert!(body.source(n).starts_with(&format!("{header}| 1 | 2 |")));
        }
    }

    #[test]
    fn byte_cut_does_not_turn_a_literal_suffix_into_a_fence() {
        let body = answer(&format!("{}~~~\n# Título", "é".repeat(BLOCK_BYTES / 2)));
        assert_eq!(body.source(1), format!("{MID_LINE}~~~\n# Título"));
        assert!(body.markdown.as_ref().unwrap().fence.is_none());
    }

    #[test]
    fn literal_text_outgrows_its_own_fences_and_tool_output_drops_the_header() {
        let mut prompt = Body::new(Kind::User);
        prompt.push("# não é título\n~~~~\n");
        assert_eq!(prompt.source(0), "~~~~~\n# não é título\n~~~~\n");
        let mut tool = Body::new(Kind::Tool);
        tool.push("Ler a.rs · completed\nlinha");
        assert_eq!(tool.source(0), "~~~\nlinha");
    }
}
