use super::body::Body;
use crate::chat::Kind;
use gpui::{App, Entity, FollowMode, Image, ListAlignment, ListState, SharedString, px};
use gpui_kit::component::text::TextViewState;
use std::{collections::{HashMap, VecDeque}, sync::Arc};

/// Text views kept for rows that were drawn. Older ones are rebuilt if their row returns.
const LIVE_VIEWS: usize = 256;

// A harness can stream dots between tool calls. Keep the raw prefix for a later
// delta (e.g. ".gitignore"), without rendering an assistant row for it.
fn only_dots_or_space(text: &str) -> bool {
    text.chars()
        .all(|c| matches!(c, '.' | '…') || c.is_whitespace())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Disclosure {
    Settled,
    LiveAuto,
    LiveManual,
}

pub(super) struct Message {
    pub kind: Kind,
    first: usize,
    body: Body,
    pub expanded: bool,
    disclosure: Disclosure,
    final_answer: bool,
    pub(super) code_path: Option<SharedString>,
    hidden: bool,
    pub has_activity: bool,
    pub images: Box<[(usize, Arc<Image>)]>,
}

impl Message {
    pub fn can_copy(&self) -> bool {
        self.kind == Kind::User || self.final_answer
    }

    pub fn foldable(&self) -> bool {
        matches!(self.kind, Kind::Tool | Kind::Thought | Kind::Code)
    }

    pub fn is_live(&self) -> bool {
        self.disclosure != Disclosure::Settled
    }

    pub fn code_continuation(&self, part: usize) -> Option<char> {
        part.checked_sub(1)
            .and_then(|n| self.body.blocks[n].next_sign)
    }

    fn rows(&self) -> usize {
        if self.hidden {
            0
        } else if self.foldable() && !self.expanded {
            1
        } else {
            self.body.blocks.len() + 1
        }
    }

    pub fn part(&mut self, n: usize) -> SharedString {
        self.body.part(n)
    }

    pub fn code_continues(&self, n: usize) -> (bool, bool) {
        self.body.code_continues(n)
    }

    pub fn gap_after(&self, n: usize) -> bool {
        self.body.gap_after(n)
    }

    pub fn last_part(&self, n: usize) -> bool {
        n == self.body.blocks.len()
    }

    pub fn preview(&self) -> String {
        if self.kind == Kind::Thought {
            let last = self.body.tail.trim_end();
            let last = if last.is_empty() {
                self.body
                    .blocks
                    .iter()
                    .rev()
                    .map(|b| b.visible.trim_end())
                    .find(|s| !s.is_empty())
                    .unwrap_or("")
            } else {
                last
            };
            let line = last
                .rsplit('\n')
                .next()
                .unwrap_or("")
                .trim()
                .trim_start_matches('#')
                .trim_start();
            let clipped = line
                .char_indices()
                .rev()
                .nth(107)
                .filter(|(start, _)| *start != 0);
            let (prefix, line) = clipped.map_or(("", line), |(start, _)| ("…", &line[start..]));
            let mut preview = String::with_capacity(prefix.len() + line.len());
            preview.push_str(prefix);
            for segment in line.split("**") {
                for text in segment.split('`') {
                    preview.push_str(text);
                }
            }
            return preview;
        }
        let first = self
            .body
            .blocks
            .first()
            .map_or(self.body.tail.as_str(), |b| b.visible.as_str());
        first.lines().next().unwrap_or_default().trim().to_owned()
    }
}

pub(super) struct Timeline {
    pub list: ListState,
    messages: Vec<Message>,
    // A provider may reuse keys across turns or use the same key for a thought and its answer.
    keys: HashMap<Kind, HashMap<String, usize>>,
    work: Option<usize>,
    thought: Option<usize>,
    writing: Vec<usize>,
    turn_finished: bool,
    views: VecDeque<(usize, usize)>,
}

impl Timeline {
    pub(super) fn web_page(&self,before:Option<usize>)->serde_json::Value {
        let end=before.unwrap_or(self.messages.len()).min(self.messages.len());
        let mut start=end;
        let mut bytes=0;
        let mut items=Vec::new();
        while start>0 && items.len()<32 && bytes<128*1024 {
            start-=1;
            let m = &self.messages[start];
            // Desktop folding is local; provisional assistant dots are not messages.
            if m.hidden && !m.foldable() {
                continue;
            }
            let text=m.body.copy();bytes+=text.len();
            items.push(serde_json::json!({"index":start,"kind":format!("{:?}",m.kind),"text":text,"path":m.code_path.as_deref()}));
        }
        items.reverse();serde_json::json!({"before":start,"items":items})
    }
    pub fn new() -> Self {
        let list = ListState::new(0, ListAlignment::Top, px(80.));
        list.set_follow_mode(FollowMode::Tail);
        Self {
            list,
            messages: Vec::new(),
            keys: HashMap::new(),
            work: None,
            thought: None,
            writing: Vec::new(),
            turn_finished: false,
            views: VecDeque::new(),
        }
    }

    pub fn new_turn(&mut self) {
        self.finish_activity();
        self.turn_finished = false;
        self.keys.clear();
        self.work = None;
        self.list.set_follow_mode(FollowMode::Tail);
    }
    pub fn is_empty(&self) -> bool {
        self.list.item_count() == 0
    }

    pub fn row(&mut self, row: usize) -> (usize, usize, &mut Message) {
        let i = self.messages.partition_point(|m| m.first <= row) - 1;
        let msg = &mut self.messages[i];
        (i, row - msg.first, msg)
    }

    /// The selectable text of a fragment, parsed when its row is first drawn.
    pub fn view(&mut self, id: usize, part: usize, cx: &mut App) -> Entity<TextViewState> {
        let (view, created) = self.messages[id].body.view(part, cx);
        if created {
            if self.views.len() == LIVE_VIEWS
                && let Some((old, part)) = self.views.pop_front()
            {
                self.messages[old].body.release_view(part);
            }
            self.views.push_back((id, part));
        }
        view
    }

    pub fn whole_fence(&self, id: usize, part: usize, code: &str) -> Option<String> {
        self.messages[id].body.whole_fence(part, code)
    }

    /// Whether the agent can still be working on this message.
    pub fn in_progress(&self, id: usize) -> bool {
        !self.turn_finished && self.work.is_none_or(|work| id > work)
    }

    /// The text-only prompt sent before message `before`, newest first.
    pub fn prompt_before(&self, before: Option<usize>) -> Option<(usize, String)> {
        let end = before.unwrap_or(self.messages.len());
        let i = self.messages[..end].iter().rposition(Self::reusable)?;
        Some((i, self.messages[i].body.copy()))
    }

    pub fn prompt_after(&self, after: usize) -> Option<(usize, String)> {
        let i = after + 1 + self.messages[after + 1..].iter().position(Self::reusable)?;
        Some((i, self.messages[i].body.copy()))
    }

    // An image marker is only text once its attachment is gone.
    fn reusable(message: &Message) -> bool {
        message.kind == Kind::User && !message.hidden && message.images.is_empty()
    }

    /// Whether enough of the conversation is below the window to offer a way back.
    pub fn away_from_end(&self) -> bool {
        !self.list.is_following_tail()
            && self.list.max_offset_for_scrollbar().y + self.list.scroll_px_offset_for_scrollbar().y > px(48.)
    }

    #[cfg(test)]
    pub fn copy(&self, i: usize) -> String {
        self.messages[i].body.copy()
    }

    pub fn copy_message(&self, id: usize) -> Option<String> {
        let message = self.messages.get(id)?;
        message.can_copy().then(|| message.body.copy())
    }

    pub fn mark_final_answer(&mut self, key: &str) {
        if let Some(i) = self.keyed(Kind::Assistant, key) {
            let answer = &mut self.messages[i];
            let old = answer.rows();
            answer.final_answer = true;
            answer.hidden = false;
            self.resize(i, old, 0);
        }
    }

    pub fn start_work(&mut self) {
        let i = self.messages.len();
        self.text(Kind::Work, String::new(), "Trabalhando há 0s", false);
        self.work = Some(i);
    }

    pub fn update_work(&mut self, seconds: u64, finished: bool) {
        if finished {
            self.finish_activity();
        }
        let Some(i) = self.work else { return };
        let label = if finished {
            "Trabalhou por"
        } else {
            "Trabalhando há"
        };
        let text = if seconds >= 3600 {
            format!(
                "{label} {}h {:02}m {:02}s",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            )
        } else if seconds >= 60 {
            format!("{label} {}m {:02}s", seconds / 60, seconds % 60)
        } else {
            format!("{label} {seconds}s")
        };
        let msg = &mut self.messages[i];
        msg.body.tail.clear();
        msg.body.push(&text);
        if finished
            && msg.expanded
            && msg.has_activity
            && !self.messages[i + 1..]
                .iter()
                .any(|m| m.foldable() && m.expanded)
        {
            self.toggle(i);
        } else {
            let first = self.messages[i].first;
            self.list.remeasure_items(first..first + 1);
        }
    }

    pub fn toggle(&mut self, i: usize) {
        if self.messages[i].kind == Kind::Work {
            let expanded = !self.messages[i].expanded;
            self.messages[i].expanded = expanded;
            let header = self.messages[i].first;
            self.list.remeasure_items(header..header + 1);
            let mut row = header + 1;
            let tail = &mut self.messages[i + 1..];
            let boundary = tail
                .iter()
                .position(|m| matches!(m.kind, Kind::User | Kind::Work))
                .unwrap_or(tail.len());
            let (children, later) = tail.split_at_mut(boundary);

            // Splice only runs of activity. GPUI shifts the anchor and retains the
            // measurements of surviving rows, including interleaved answer parts.
            for run in children.chunk_by_mut(|a, b| a.foldable() == b.foldable()) {
                let foldable = run[0].foldable();
                let start = row;
                let mut old_rows = 0;
                for child in run {
                    child.first = row;
                    if foldable {
                        old_rows += child.rows();
                        child.hidden = !expanded;
                    }
                    row += child.rows();
                }
                if foldable {
                    self.list.splice(start..start + old_rows, row - start);
                }
            }
            if let Some(old_end) = later.first().map(|m| m.first)
                && row != old_end
            {
                for msg in later {
                    msg.first = msg.first - old_end + row;
                }
            }
            return;
        }
        let msg = &mut self.messages[i];
        let old = msg.rows();
        msg.expanded = !msg.expanded;
        if msg.is_live() {
            msg.disclosure = Disclosure::LiveManual;
        }
        self.resize(i, old, 0);
    }

    fn resize(&mut self, i: usize, old: usize, dirty_from: usize) {
        let msg = &self.messages[i];
        let (first, new) = (msg.first, msg.rows());
        let same = old.min(new);
        if dirty_from < same {
            self.list.remeasure_items(first + dirty_from..first + same);
        }
        if new != old {
            self.list.splice(first + same..first + old, new - same);
            for next in &mut self.messages[i + 1..] {
                next.first = next.first - old + new;
            }
        }
    }

    /// Append what the user sent and return its identity.
    pub fn prompt(&mut self, text: &str, previews: Vec<(usize, Arc<Image>)>) -> usize {
        let id = self.messages.len();
        self.text(Kind::User, String::new(), text, false);
        let msg = &mut self.messages[id];
        msg.images = previews.into_boxed_slice();
        self.list.remeasure_items(msg.first..msg.first + 1);
        id
    }

    /// Hide a prompt the agent refused and the clock of its turn. Diagnostics stay.
    pub fn withdraw(&mut self, prompt: usize) {
        self.finish_activity();
        for i in [Some(prompt), self.work.take()].into_iter().flatten() {
            let old = self.messages[i].rows();
            self.messages[i].hidden = true;
            self.resize(i, old, 0);
        }
    }

    pub fn images(&self) -> impl Iterator<Item = &Arc<Image>> {
        self.messages.iter().flat_map(|m| m.images.iter().map(|(_, image)| image))
    }

    fn keyed(&self, kind: Kind, key: &str) -> Option<usize> {
        self.keys.get(&kind)?.get(key).copied()
    }

    pub fn end_thought(&mut self, key: &str) {
        if self.thought.is_some() && self.thought == self.keyed(Kind::Thought, key) {
            self.finish_thought();
        }
    }

    pub fn finish_thought(&mut self) {
        if let Some(i) = self.thought.take() {
            self.settle(i);
        }
    }

    // A cancel or turn boundary ends disclosure, not the ability to receive a
    // final snapshot. Late data remains inspectable without restarting the UI.
    pub fn finish_activity(&mut self) {
        self.turn_finished = true;
        self.finish_thought();
        while let Some(i) = self.writing.pop() {
            self.settle(i);
        }
    }

    fn settle(&mut self, i: usize) {
        let msg = &mut self.messages[i];
        let old = msg.rows();
        if msg.disclosure == Disclosure::LiveAuto {
            msg.expanded = false;
        }
        msg.disclosure = Disclosure::Settled;
        if old != msg.rows() {
            self.resize(i, old, 0);
        } else if !msg.hidden {
            self.list.remeasure_items(msg.first..msg.first + 1);
        }
    }

    pub fn code(
        &mut self,
        key: String,
        path: Option<String>,
        text: &str,
        append: bool,
        done: bool,
    ) {
        if let Some(i) = self.keyed(Kind::Code, &key) {
            if done && self.messages[i].is_live() {
                self.writing.retain(|&w| w != i);
                self.settle(i);
            }
            if let Some(path) = path {
                let msg = &mut self.messages[i];
                if msg.code_path.as_ref().map(|s| s.as_str()) != Some(path.as_str()) {
                    msg.code_path = Some(path.into());
                    if !msg.hidden {
                        self.list.remeasure_items(msg.first..msg.first + 1);
                    }
                }
            }
            self.update_body(i, text, append);
        } else {
            let live = !done && !self.turn_finished;
            if live {
                self.finish_thought();
            }
            let i = self.insert(Kind::Code, key, text, path, live);
            if live {
                self.writing.push(i);
            }
        }
    }

    pub fn text(&mut self, kind: Kind, key: String, text: &str, append: bool) {
        let found = self.keyed(kind, &key);
        // Only a new stream is a new thought. Final/replayed snapshots and late
        // deltas for older keys update their original rows without taking focus.
        let live = kind == Kind::Thought && found.is_none() && append && !self.turn_finished;
        if live
            || (matches!(kind, Kind::User | Kind::Assistant) && (found.is_none() || append))
            || (kind == Kind::Tool && found.is_none())
        {
            self.finish_thought();
        }
        if let Some(i) = found {
            self.update_body(i, text, append);
        } else {
            let i = self.insert(kind, key, text, None, live);
            if live {
                self.thought = Some(i);
            }
        }
    }

    fn update_body(&mut self, i: usize, text: &str, append: bool) {
        if append && (text.is_empty() || self.messages[i].body.clipped) {
            return;
        }
        let msg = &mut self.messages[i];
        let old = msg.rows();
        if msg.kind == Kind::Assistant && !msg.final_answer && (msg.hidden || !append) {
            msg.hidden = only_dots_or_space(text);
        }
        // A folded code row previews its first block. Once sealed, appending
        // later bytes cannot change that preview, but a replacement still can.
        let visible_change = !msg.hidden
            && (msg.kind != Kind::Code || msg.expanded || !append || msg.body.blocks.is_empty());
        let dirty = if append {
            old.saturating_sub(1)
        } else {
            msg.body.restart(msg.kind);
            0
        };
        msg.body.push(text);
        if visible_change || (old != 0 && msg.hidden) {
            self.resize(i, old, dirty);
        }
    }

    fn insert(
        &mut self,
        kind: Kind,
        key: String,
        text: &str,
        path: Option<String>,
        live: bool,
    ) -> usize {
        let i = self.messages.len();
        if !key.is_empty() || kind == Kind::Code {
            self.keys.entry(kind).or_default().insert(key, i);
        }
        let mut body = Body::new(kind);
        body.push(text);
        let mut msg = Message {
            kind,
            first: self.list.item_count(),
            body,
            final_answer: false,
            expanded: live || kind == Kind::Work,
            disclosure: if live {
                Disclosure::LiveAuto
            } else {
                Disclosure::Settled
            },
            code_path: path.map(Into::into),
            has_activity: false,
            hidden: kind == Kind::Assistant && only_dots_or_space(text),
            images: Box::default(),
        };
        if msg.foldable()
            && let Some(header) = self.work
        {
            let work = &mut self.messages[header];
            msg.hidden = !work.expanded;
            if !work.has_activity {
                work.has_activity = true;
                self.list.remeasure_items(work.first..work.first + 1);
            }
        }
        if !msg.hidden {
            self.list.splice(msg.first..msg.first, msg.rows());
        }
        self.messages.push(msg);
        i
    }
}

#[cfg(test)]
mod work_tests {
    use super::*;
    use crate::chat_view::body::BLOCK_BYTES;

    #[test]
    fn provisional_dots_do_not_create_answer_rows_or_lose_real_punctuation() {
        let mut t = Timeline::new();
        for (key, text) in [("noise", "."), ("path", "\n."), ("another", "… ...")] {
            t.text(Kind::Assistant, key.into(), text, true);
        }
        assert!(t.is_empty());
        t.text(Kind::Tool, "tool".into(), "Lendo", false);
        t.text(Kind::Assistant, "path".into(), "gitignore", true);
        t.text(Kind::Assistant, "path".into(), ".", true);
        assert_eq!(t.list.item_count(), 2);
        assert_eq!(t.row(0).2.part(0).as_str(), "\n.gitignore.");
        assert_eq!(t.row(1).2.kind, Kind::Tool);
        t.text(Kind::Assistant, "path".into(), "...", false);
        assert_eq!(t.list.item_count(), 1);
        assert_eq!(t.row(0).2.kind, Kind::Tool);
        t.mark_final_answer("noise");
        assert_eq!(t.list.item_count(), 2);
        let id = t.row(0).0;
        assert_eq!(t.copy_message(id).as_deref(), Some("."));
    }

    #[test]
    fn copy_keeps_only_the_selected_turn_message_across_virtual_blocks() {
        let mut t = Timeline::new();
        let answer = "```rust\nlet custo = \"€\";\n```\n".repeat(180);
        t.text(Kind::User, String::new(), "Meu prompt", false);
        t.start_work();
        t.text(Kind::Assistant, "comment".into(), "Vou verificar.", true);
        t.text(Kind::Thought, "final".into(), "Atividade interna", true);
        t.text(Kind::Assistant, "final".into(), &answer, true);
        t.text(Kind::Usage, String::new(), "42 tokens", false);
        assert_eq!(t.copy_message(0).as_deref(), Some("Meu prompt"));
        assert!((1..=5).all(|i| t.copy_message(i).is_none()));
        t.mark_final_answer("final");
        assert_eq!(t.copy_message(4).as_deref(), Some(answer.as_str()));
        assert!(
            [1, 2, 3, 5]
                .into_iter()
                .all(|i| t.copy_message(i).is_none())
        );
        t.new_turn();
        t.start_work();
        t.text(Kind::Assistant, "comment".into(), "Outra etapa", false);
        t.mark_final_answer("final");
        assert!(t.copy_message(7).is_none());
        assert_eq!(t.copy_message(4).as_deref(), Some(answer.as_str()));
    }

    fn state(t: &mut Timeline, row: usize) -> (bool, bool) {
        let message = t.row(row).2;
        (message.expanded, message.is_live())
    }

    #[test]
    fn four_reasoning_phases_disclose_only_current_work_and_respect_history_inspection() {
        let mut t = Timeline::new();
        t.text(Kind::Thought, "one".into(), "First", true);
        assert_eq!(state(&mut t, 0), (true, true));
        t.text(Kind::Thought, "two".into(), "Second", true);
        assert_eq!(state(&mut t, 0), (false, false));
        assert_eq!(state(&mut t, 1), (true, true));

        // Inspect an older thought as its final snapshot arrives out of order.
        t.toggle(0);
        t.text(Kind::Thought, "one".into(), "Final first", false);
        t.end_thought("one");
        t.text(Kind::Thought, "one".into(), "!", true);
        assert_eq!(t.row(0).2.part(0).as_str(), "Final first!");
        assert_eq!(state(&mut t, 0), (true, false));
        assert_eq!(state(&mut t, 1), (true, true));

        t.text(Kind::Tool, "tool".into(), "Reading", false);
        assert_eq!(state(&mut t, 1), (false, false));
        t.text(Kind::Thought, "three".into(), "Third", true);
        assert_eq!(state(&mut t, 3), (true, true));
        t.text(Kind::Assistant, "answer".into(), "Found it", true);
        assert_eq!(state(&mut t, 3), (false, false));
        t.text(Kind::Thought, "four".into(), "Fourth", true);

        // A final-only snapshot is inspectable but never a fifth live phase.
        t.text(Kind::Thought, "historical".into(), "Earlier", false);
        t.end_thought("historical");
        assert_eq!(state(&mut t, 5), (true, true));
        assert_eq!(state(&mut t, 6), (false, false));
        t.end_thought("four");
        assert_eq!(state(&mut t, 5), (false, false));
        assert_eq!(state(&mut t, 0), (true, false));
    }

    #[test]
    fn background_events_leave_the_entire_current_thought_open_until_the_answer() {
        let mut t = Timeline::new();
        t.text(Kind::Thought, "first".into(), "First paragraph.", true);
        t.text(Kind::Tool, "read".into(), "Reading", false);
        t.text(Kind::Tool, "edit".into(), "Editing", false);
        assert_eq!(state(&mut t, 0), (false, false));
        t.text(Kind::Thought, "next".into(), "Second paragraph: ", true);
        let thought = 3;
        let fragment = "checking a detail; ".repeat(40);
        for i in 0..8 {
            t.text(Kind::Thought, "next".into(), &fragment, true);
            match i {
                0 => t.text(Kind::Info, "plan".into(), "Plano", false),
                1 => t.text(Kind::Error, "notice".into(), "Error notice", false),
                2 => t.text(Kind::Info, "process:stderr".into(), "Diagnostic\n", true),
                3 => t.text(Kind::Tool, "read".into(), "Completed", false),
                4 => t.text(Kind::Tool, "edit".into(), "Completed", false),
                5 => t.code("result".into(), None, "+final", false, true),
                _ => {}
            }
            assert_eq!(state(&mut t, thought), (true, true));
        }
        let expected = format!("Second paragraph: {}", fragment.repeat(8));
        assert_eq!(t.copy(thought), expected);
        t.text(Kind::Assistant, "answer".into(), "Answer", true);
        assert_eq!(state(&mut t, thought), (false, false));
        assert_eq!(t.copy(thought), expected);
        assert_eq!(t.copy(0), "First paragraph.");
    }

    #[test]
    fn web_history_keeps_folded_tools_and_code_but_not_provisional_dots() {
        let mut t = Timeline::new();
        t.start_work();
        t.text(Kind::Assistant, "noise".into(), "...", true);
        t.text(Kind::Tool, "read".into(), "Read file", false);
        t.code("write".into(), Some("src/a.rs".into()), "+new", false, true);
        t.update_work(12, true);
        let page = t.web_page(None);
        let items = page["items"].as_array().unwrap();
        assert!(items.iter().any(|m| m["kind"] == "Tool" && m["text"] == "Read file"));
        assert!(items.iter().any(|m| m["path"] == "src/a.rs" && m["text"] == "+new"));
        assert!(!items.iter().any(|m| m["text"] == "..."));
    }

    #[test]
    fn permission_boundary_and_turn_completion_settle_live_rows_but_keep_contents() {
        let mut t = Timeline::new();
        t.start_work();
        t.text(Kind::Thought, "reason".into(), "Ask before writing", true);
        t.finish_thought();
        assert_eq!(state(&mut t, 1), (false, false));
        t.code(
            "write".into(),
            Some("src/a.rs".into()),
            "+new",
            false,
            false,
        );
        t.text(Kind::Thought, "more".into(), "Next", true);
        t.update_work(12, true);
        assert_eq!(t.list.item_count(), 1);
        t.toggle(0);
        assert_eq!(state(&mut t, 2), (false, false));
        assert_eq!(state(&mut t, 3), (false, false));
        t.toggle(2);
        assert_eq!(t.row(2).2.part(0).as_str(), "+new");
        assert_eq!(t.row(0).2.part(0).as_str(), "Trabalhou por 12s");
    }

    #[test]
    fn parallel_writes_complete_independently_and_late_snapshots_do_not_reopen_them() {
        let mut t = Timeline::new();
        t.text(Kind::Thought, "plan".into(), "Writing", true);
        t.code("a".into(), Some("a.rs".into()), "-old\n+", false, false);
        t.code("b".into(), None, "+second", false, false);
        assert_eq!(state(&mut t, 0), (false, false));
        assert_eq!(state(&mut t, 1), (true, true));
        assert_eq!(state(&mut t, 2), (true, true));
        t.code("a".into(), None, "café", true, false);
        t.code("a".into(), None, "", true, true);
        assert_eq!(t.row(1).2.code_path.as_ref().unwrap().as_str(), "a.rs");
        assert_eq!(t.row(1).2.part(0).as_str(), "-old\n+café");
        assert_eq!(state(&mut t, 1), (false, false));
        assert_eq!(state(&mut t, 2), (true, true));
        t.code("a".into(), Some("new.rs".into()), "+final", false, false);
        assert_eq!(state(&mut t, 1), (false, false));
        t.toggle(1);
        assert_eq!(t.row(1).2.code_path.as_ref().unwrap().as_str(), "new.rs");
        assert_eq!(t.row(1).2.part(0).as_str(), "+final");
        t.code("b".into(), None, " line", true, true);
        assert_eq!(t.row(2).2.part(0).as_str(), "+second line");
        assert_eq!(state(&mut t, 2), (false, false));
    }

    #[test]
    fn cancelling_freezes_disclosure_until_the_next_turn_without_dropping_final_bytes() {
        let mut t = Timeline::new();
        t.code("a".into(), None, "+one", true, false);
        t.code("b".into(), None, "-two", true, false);
        t.text(Kind::Thought, "reason".into(), "Thinking", true);
        t.finish_activity();
        t.code("a".into(), None, "\n", true, false);
        t.text(Kind::Thought, "late".into(), "Before cancellation", true);
        t.code("late".into(), None, "+last", true, false);
        for row in 0..5 {
            assert_eq!(state(&mut t, row), (false, false));
        }
        assert_eq!(t.row(0).2.part(0).as_str(), "+one\n");
        t.new_turn();
        t.code("a".into(), None, "+independent", false, false);
        assert_eq!(state(&mut t, 5), (true, true));
        assert_eq!(t.row(5).2.part(0).as_str(), "+independent");
    }

    #[test]
    fn byte_cut_diff_rows_inherit_the_original_sign_and_keep_literal_text() {
        let mut t = Timeline::new();
        let patch = format!(
            "@@ -1 +1 @@\n-old\n+{}\n{}",
            "é".repeat(BLOCK_BYTES),
            " same\n".repeat(30)
        );
        t.code("a".into(), None, &patch, false, false);
        assert_eq!(t.copy(0), patch);
        for (row, sign) in [None, Some('+'), Some('+'), None].into_iter().enumerate() {
            let (_, part, msg) = t.row(row);
            assert_eq!(msg.code_continuation(part), sign);
            assert!(msg.part(part).len() <= BLOCK_BYTES);
        }
    }

    #[test]
    fn folding_work_preserves_the_readers_row_and_pixel_offset() {
        let mut t = Timeline::new();
        t.start_work();
        t.text(Kind::Thought, "thought".into(), "Checking", true);
        t.text(Kind::Tool, "tool".into(), "Reading", false);
        let answer = "a".repeat(BLOCK_BYTES + 1);
        t.text(Kind::Assistant, "answer".into(), &answer, true);
        t.code("result".into(), None, "+done", false, true);
        t.text(Kind::Info, "note".into(), "Result saved", false);

        let offset = |item_ix| gpui::ListOffset {
            item_ix,
            offset_in_item: px(9.),
        };
        let assert_anchor = |t: &mut Timeline, row, id, part| {
            let anchor = t.list.logical_scroll_top();
            assert_eq!(anchor, offset(row));
            let (message, block, _) = t.row(anchor.item_ix);
            assert_eq!((message, block), (id, part));
        };

        // Seed real list height hints: replacing a surviving row would discard its height.
        t.list = t.list.clone().with_uniform_item_height(px(30.));
        t.list.scroll_to(offset(4)); // Second block of the answer.
        t.update_work(3, true);
        assert_anchor(&mut t, 2, 3, 1);
        assert_eq!(t.list.scroll_px_offset_for_scrollbar().y, -px(69.));

        t.new_turn();
        t.text(Kind::User, String::new(), &answer, false);
        t.start_work();
        t.list = t.list.clone().with_uniform_item_height(px(30.));
        for (collapsed, expanded, id, part) in [(2, 4, 3, 1), (3, 6, 5, 0), (5, 8, 6, 1)] {
            t.list.scroll_to(offset(collapsed));
            let pixel_offset = t.list.scroll_px_offset_for_scrollbar();
            t.toggle(0);
            assert_anchor(&mut t, expanded, id, part);
            // Reinserted activity has not been laid out yet; only retained rows
            // contribute to the physical scroll distance, just as before expansion.
            assert_eq!(t.list.scroll_px_offset_for_scrollbar(), pixel_offset);
            t.toggle(0);
            assert_anchor(&mut t, collapsed, id, part);
            assert_eq!(t.list.scroll_px_offset_for_scrollbar(), pixel_offset);
        }
    }

    #[test]
    fn folding_one_turn_keeps_interleaved_answers_and_other_turns_visible() {
        let mut t = Timeline::new();
        t.start_work();
        t.text(Kind::Thought, "thought".into(), "Primeira", true);
        t.text(Kind::Assistant, "answer".into(), "A", true);
        t.toggle(0);
        t.text(Kind::Thought, "thought".into(), "\n**Última** etapa", true);
        t.text(Kind::Tool, "tool".into(), "read", false);
        t.text(Kind::Assistant, "answer".into(), "B", true);
        assert_eq!(t.list.item_count(), 2);
        assert_eq!(t.row(1).2.part(0).as_str(), "AB");
        t.update_work(140, true);
        t.new_turn();
        t.text(Kind::User, String::new(), "Mais", false);
        t.start_work();
        t.update_work(3662, false);
        t.toggle(0);
        assert_eq!(t.row(1).2.preview(), "Última etapa");
        assert_eq!(t.row(3).2.kind, Kind::Tool);
        assert_eq!(t.row(4).2.kind, Kind::User);
        assert_eq!(t.row(5).2.part(0).as_str(), "Trabalhando há 1h 01m 02s");
        t.toggle(0);
        assert_eq!(t.row(0).2.part(0).as_str(), "Trabalhou por 2m 20s");
        assert_eq!(t.row(3).2.kind, Kind::Work);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_view::body::{BLOCK_BYTES, BLOCK_LINES, CLIPPED, MARKDOWN_LINES, OUTPUT_BYTES};
    use std::time::Instant;

    #[test]
    fn ten_thousand_deltas_keep_two_messages_and_bound_visible_fragments() {
        let mut t = Timeline::new();
        let start = Instant::now();
        for i in 0..10_000 {
            t.text(Kind::Assistant, "stream".into(), "á\n", true);
            if i % 100 == 0 {
                t.text(Kind::Tool, "stream".into(), "ok\n", true);
            }
        }
        eprintln!(
            "10.000 deltas + 100 atualizações de ferramenta: {:?}",
            start.elapsed()
        );

        assert_eq!(t.messages.len(), 2);
        assert_eq!(t.copy(0), "á\n".repeat(10_000));
        assert_eq!(t.copy(1), "ok\n".repeat(100));
        let parts = 10_000_usize.div_ceil(MARKDOWN_LINES);
        assert_eq!(t.list.item_count(), parts + 1);
        assert_eq!(t.row(parts).2.kind, Kind::Tool);
        for block in &t.messages[0].body.blocks {
            assert!(block.visible.len() <= BLOCK_BYTES);
            assert!(block.visible.lines().count() <= MARKDOWN_LINES);
        }
        t.toggle(1);
        assert_eq!(t.list.item_count(), parts + 100_usize.div_ceil(BLOCK_LINES));
        t.toggle(1);
        assert_eq!(t.list.item_count(), parts + 1);
    }

    #[test]
    fn a_refused_prompt_leaves_only_the_reason_and_later_turns_keep_their_rows() {
        let mut t = Timeline::new();
        let refused = t.prompt("recusada", Vec::new());
        t.start_work();
        t.text(Kind::Error, "why".into(), "Motivo", false);
        t.withdraw(refused);
        assert_eq!(t.list.item_count(), 1);
        assert_eq!(t.row(0).2.kind, Kind::Error);
        assert!(t.prompt_before(None).is_none());
        assert_eq!(t.web_page(None)["items"].as_array().unwrap().len(), 1);
        t.new_turn();
        t.prompt("aceita", Vec::new());
        t.start_work();
        t.update_work(2, true);
        assert_eq!(t.list.item_count(), 3);
        assert_eq!(t.row(1).2.part(0).as_str(), "aceita");
        assert_eq!(t.row(2).2.part(0).as_str(), "Trabalhou por 2s");
    }

    #[test]
    fn recalled_prompts_walk_both_ways_over_the_users_messages_only() {
        let mut t = Timeline::new();
        for text in ["um", "dois"] {
            t.new_turn();
            t.text(Kind::User, String::new(), text, false);
            t.start_work();
            t.text(Kind::Assistant, "a".into(), "resposta", false);
        }
        let (last, text) = t.prompt_before(None).unwrap();
        assert_eq!(text, "dois");
        let (first, text) = t.prompt_before(Some(last)).unwrap();
        assert_eq!(text, "um");
        assert!(t.prompt_before(Some(first)).is_none());
        assert_eq!(t.prompt_after(first).unwrap().1, "dois");
        assert!(t.prompt_after(last).is_none());
    }

    #[test]
    fn expanding_and_replacing_an_earlier_result_preserves_later_rows() {
        let mut t = Timeline::new();
        t.text(Kind::Tool, "a".into(), &"feito\n".repeat(80), false);
        t.text(Kind::Assistant, "a".into(), "resposta", false);
        assert_eq!(t.list.item_count(), 2);
        t.toggle(0);
        assert_eq!(t.row(4).2.kind, Kind::Assistant);
        t.text(Kind::Tool, "a".into(), "pronto", false);
        assert_eq!(t.row(1).2.kind, Kind::Assistant);
        t.new_turn();
        t.text(Kind::Assistant, "a".into(), "nova resposta", true);
        assert_eq!(t.copy(1), "resposta");
        assert_eq!(t.copy(2), "nova resposta");
    }

    #[test]
    fn tool_output_stops_at_the_display_limit_until_replaced() {
        let mut t = Timeline::new();
        // 301-byte lines put the cut inside a three-byte character.
        let line = format!("{}\n", "€".repeat(100));
        for _ in 0..OUTPUT_BYTES.div_ceil(line.len()) + 10 {
            t.text(Kind::Info, "process:stderr".into(), &line, true);
        }
        let shown = t.copy(0);
        let head = &shown[..shown.len() - CLIPPED.len() - 1];
        assert!(shown.ends_with(&format!("\n{CLIPPED}")));
        assert!(OUTPUT_BYTES - head.len() < "€".len());
        assert!(line.repeat(OUTPUT_BYTES / line.len() + 1).starts_with(head));
        let rows = t.list.item_count();
        t.text(Kind::Info, "process:stderr".into(), "mais", true);
        assert_eq!((t.copy(0), t.list.item_count()), (shown, rows));

        t.text(Kind::Info, "process:stderr".into(), "novo", false);
        assert_eq!(t.copy(0), "novo");
        let answer = "a".repeat(OUTPUT_BYTES + 1);
        t.text(Kind::Assistant, "r".into(), &answer, false);
        assert_eq!(t.copy(1), answer);
    }
}
