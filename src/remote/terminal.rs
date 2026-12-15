use crate::{
    Session, Size, TermMode,
    panes::{MobileGrid, Pane},
    paste::terminal_bytes,
    session::Replies,
    surface::cell_colors,
    theme::{Palette, palette},
};
use alacritty_terminal::Term;
use alacritty_terminal::{
    grid::Dimensions,
    index::{Column, Line},
    term::cell::Flags,
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, Weak};

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(serde::Serialize, Hash)]
struct Run {
    fg: u32,
    bg: u32,
    bold: bool,
    underline: bool,
    text: String,
}
struct Frame {
    palette: Palette,
    generation: u64,
    revision: u64,
    columns: usize,
    cursor_row: i32,
    offset: usize,
    history: usize,
    lines: Vec<(String, Vec<Run>)>,
}
#[derive(Default)]
pub(super) struct FrameCache {
    revision: AtomicU64,
    // Retain one viewport per subscribed panel, never a second scrollback.
    last: Mutex<Option<Frame>>,
}
impl FrameCache {
    pub fn invalidate(&self) {
        self.revision.fetch_add(1, Ordering::Release);
    }
}
pub(super) fn input(s: &Session, data: &Value) -> Result<Value> {
    ensure!(s.running(), "Processo encerrado.");
    let text = data["text"].as_str().unwrap_or_default();
    ensure!(text.len() <= 65536, "Cole até 64 KiB por vez.");
    let mut bytes = if let Some(key) = data["key"].as_str() {
        let key = gpui::Keystroke {
            key: key.to_owned(),
            modifiers: gpui::Modifiers {
                control: data["ctrl"] == true,
                alt: data["alt"] == true,
                shift: data["shift"] == true,
                ..Default::default()
            },
            ..Default::default()
        };
        crate::keys::encode(&key, false).ok_or_else(|| anyhow::anyhow!("Tecla não reconhecida."))?
    } else if data["paste"] == true {
        terminal_bytes(
            text,
            s.grid
                .lock()
                .unwrap()
                .mode()
                .contains(TermMode::BRACKETED_PASTE),
        )
    } else {
        text.as_bytes().to_vec()
    };
    if data["enter"] == true {
        bytes.push(13)
    }
    s.send(bytes);
    Ok(json!({"receipt":data["receipt"]}))
}
/// Auto-fit only on entry. A late keyboard/rotation event cannot take control back
/// from the desktop or from another phone.
pub(super) fn resize(pane: &mut Pane, viewer: &Weak<()>, data: &Value) -> Result<bool> {
    ensure!(viewer.strong_count() != 0, "Conexão encerrada.");
    let owner = pane.mobile.as_ref().is_some_and(|m| m.owner.ptr_eq(viewer));
    match data["mode"].as_str() {
        Some("release") if owner => {
            pane.set_mobile(None)?;
            return Ok(true);
        }
        Some("release" | "follow") if !owner => return Ok(false),
        Some("open") if pane.mobile.as_ref().is_some_and(|m| m.owner.strong_count() != 0) => return Ok(false),
        Some("take" | "open" | "follow") => {}
        _ => anyhow::bail!("Modo de tamanho inválido."),
    }
    if !pane.session.running() {
        return Ok(false);
    }
    let cols = data["columns"].as_u64().unwrap_or_default();
    let rows = data["rows"].as_u64().unwrap_or_default();
    ensure!((20..=240).contains(&cols) && (4..=120).contains(&rows), "Tamanho de terminal inválido.");
    let size = Size(cols as usize, rows as usize);
    if owner && (pane.display_size().0, pane.display_size().1) == (size.0, size.1) {
        return Ok(false);
    }
    pane.set_mobile(Some(MobileGrid { owner: viewer.clone(), size }))?;
    Ok(true)
}

pub(super) struct Source {
    grid: Arc<Mutex<Term<Replies>>>,
    fitted: bool,
    palette: Palette,
    generation: u64,
    cache: Arc<FrameCache>,
}
impl Source {
    pub fn new(s: &Session, cache: Arc<FrameCache>, fitted: bool) -> Self {
        Self {
            grid: s.grid.clone(),
            fitted,
            generation: s.generation,
            cache,
            palette: (*palette()).clone(),
        }
    }
    pub fn capture(&self, data: &Value) -> Result<Value> {
        let mut last = self.cache.last.lock().unwrap();
        let revision = self.cache.revision.load(Ordering::Acquire);
        let requested = data["offset"].as_u64().unwrap_or(0) as usize;
        if last.as_ref().is_none_or(|f| {
            f.generation != self.generation
                || f.palette != self.palette
                || f.revision != revision
                || f.offset != requested.min(f.history)
        }) {
            *last = Some(self.snapshot(revision, requested));
        }
        let frame = last.as_ref().unwrap();
        let changed = frame
            .lines
            .iter()
            .enumerate()
            .filter_map(|(y, (hash, runs))| (data["hashes"][y] != *hash).then_some((y, hash, runs)))
            .collect::<Vec<_>>();
        Ok(json!({
            "columns": frame.columns,
            "fitted": self.fitted,
            "rows": frame.lines.len(),
            "cursorRow": frame.cursor_row,
            "offset": frame.offset,
            "history": frame.history,
            "changed": changed,
        }))
    }
    fn snapshot(&self, revision: u64, requested: usize) -> Frame {
        let p = &self.palette;
        let term = self.grid.lock().unwrap();
        let grid = term.grid();
        let history = grid.history_size();
        let offset = requested.min(history);
        let rows = grid.screen_lines();
        let cols = grid.columns();
        let cursor = grid.cursor.point;
        let colors = term.colors();
        let mut lines = Vec::with_capacity(rows);
        for y in 0..rows {
            let line = Line(y as i32 - offset as i32);
            let mut runs: Vec<Run> = Vec::new();
            for x in 0..cols {
                let cell = &grid[line][Column(x)];
                if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    continue;
                }
                let (mut fg, mut bg) = cell_colors(cell.fg, cell.bg, p, colors);
                let caret = term.mode().contains(TermMode::SHOW_CURSOR)
                    && cursor.line == line
                    && cursor.column.0 == x;
                if cell.flags.contains(Flags::INVERSE) ^ caret {
                    std::mem::swap(&mut fg, &mut bg)
                }
                let bold = cell.flags.contains(Flags::BOLD);
                let underline = cell.flags.contains(Flags::UNDERLINE);
                if runs
                    .last()
                    .is_none_or(|r| (r.fg, r.bg, r.bold, r.underline) != (fg, bg, bold, underline))
                {
                    runs.push(Run {
                        fg,
                        bg,
                        bold,
                        underline,
                        text: String::new(),
                    })
                }
                let text = &mut runs.last_mut().unwrap().text;
                if cell.flags.contains(Flags::HIDDEN) {
                    text.push(' ')
                } else {
                    text.push(cell.c);
                    if let Some(extra) = cell.zerowidth() {
                        text.extend(extra)
                    }
                }
            }
            let mut hash = DefaultHasher::new();
            runs.hash(&mut hash);
            let hash = hash.finish().to_string();
            lines.push((hash, runs));
        }
        Frame {
            generation: self.generation,
            palette: self.palette.clone(),
            revision,
            columns: cols,
            cursor_row: cursor.line.0,
            offset,
            history,
            lines,
        }
    }
}
