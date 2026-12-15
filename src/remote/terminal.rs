use crate::{
    Session, TermMode,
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
use std::sync::{Arc, Mutex};

type Run = (u32, u32, bool, bool, String);
pub(super) fn input(s: &Session, data: &Value) -> Result<Value> {
    ensure!(s.running(), "Processo encerrado.");
    let text = data["text"].as_str().unwrap_or_default();
    ensure!(text.len() <= 65536, "Cole até 64 KiB por vez.");
    let mut bytes = if data["paste"] == true {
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
pub(super) struct Source {
    grid: Arc<Mutex<Term<Replies>>>,
    palette: Palette,
}
impl Source {
    pub fn new(s: &Session) -> Self {
        Self {
            grid: s.grid.clone(),
            palette: (*palette()).clone(),
        }
    }
    pub fn capture(&self, data: &Value) -> Result<Value> {
        let p = &self.palette;
        let term = self.grid.lock().unwrap();
        let grid = term.grid();
        let history = grid.history_size();
        let offset = (data["offset"].as_u64().unwrap_or(0) as usize).min(history);
        let rows = grid.screen_lines();
        let cols = grid.columns();
        let cursor = grid.cursor.point;
        let colors = term.colors();
        let mut changed = Vec::new();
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
                    .is_none_or(|r| (r.0, r.1, r.2, r.3) != (fg, bg, bold, underline))
                {
                    runs.push((fg, bg, bold, underline, String::new()))
                }
                let text = &mut runs.last_mut().unwrap().4;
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
            if data["hashes"][y] != hash {
                changed.push((y, hash, runs))
            }
        }
        drop(term);
        Ok(json!({"columns":cols,"rows":rows,"offset":offset,"history":history,"changed":changed}))
    }
}
