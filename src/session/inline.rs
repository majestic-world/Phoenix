//! iTerm2 inline images (OSC 1337 File). ConPTY owns cursor movement;
//! OMP reserves the image rows before emitting the bitmap.
use crate::document::raster;
use alacritty_terminal::{
    Term,
    event::EventListener,
    grid::{Dimensions, Indexed},
    index::{Column, Line},
    term::cell::{Cell, CellExtra},
    vte::ansi::{Color, NamedColor, Processor},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use gpui::RenderImage;
use memchr::{memchr, memchr2, memmem};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, Weak},
};

const PREFIX: &[u8] = b"\x1b]1337;File=";
const MAX_ENCODED: usize = 16 * 1024 * 1024;
const MAX_RETAINED: usize = 32 * 1024 * 1024;
const MAX_PLACEMENTS: usize = 32;

#[derive(Default)]
pub(super) struct Output {
    ansi: Processor,
    matched: usize,
    file: Vec<u8>,
    discard: bool,
    pending: Option<Placement>,
    cursor: Vec<u8>,
}

impl Output {
    // Keep ordinary VT runs intact, including partial UTF-8 and other OSCs. Only
    // a matching prefix and its bounded payload need buffering across PTY reads.
    pub(super) fn advance<T: EventListener>(
        &mut self,
        term: &Mutex<Term<T>>,
        images: &Mutex<Images>,
        mut bytes: &[u8],
    ) -> bool {
        let mut changed = false;
        while !bytes.is_empty() {
            // With a hidden cursor ConPTY can flush the entire screen before
            // forwarding the OSC. The following CUP then identifies the first
            // row below the image. It may arrive in a different pipe read.
            if self.pending.is_some() {
                while let Some((&byte, rest)) = bytes.split_first() {
                    self.cursor.push(byte);
                    bytes = rest;
                    if !cursor_prefix(&self.cursor) {
                        let mut grid = term.lock().unwrap();
                        let below = cursor_row(&self.cursor);
                        images.lock().unwrap().place(
                            &mut grid,
                            self.pending.take().unwrap(),
                            below,
                        );
                        self.ansi.advance(&mut *grid, &self.cursor);
                        self.cursor.clear();
                        changed = true;
                        break;
                    }
                }
                continue;
            }
            if self.matched == PREFIX.len() {
                let end = memchr2(7, 0x1b, bytes).unwrap_or(bytes.len());
                if self.file.len() + end > MAX_ENCODED {
                    self.discard = true;
                    self.file = Vec::new();
                } else if !self.discard {
                    self.file.extend_from_slice(&bytes[..end]);
                }
                if end == bytes.len() {
                    break;
                }
                // BEL belongs to the OSC, not the terminal bell. Pass ESC back
                // to VTE: ST (ESC backslash) is harmless and ESC may start a new command.
                bytes = &bytes[end + usize::from(bytes[end] == 7)..];
                self.matched = 0;
                self.discard = false;
                let file = std::mem::take(&mut self.file);
                if let Some(image) = Placement::decode(&file, images) {
                    let mut grid = term.lock().unwrap();
                    if self.ansi.sync_bytes_count() != 0 {
                        self.ansi.stop_sync(&mut *grid);
                    }
                    let cursor = grid.grid().cursor.point;
                    if cursor.column.0 + 1 == grid.columns()
                        && cursor.line.0 + 1 == grid.screen_lines() as i32
                        && !grid
                            .mode()
                            .contains(alacritty_terminal::term::TermMode::SHOW_CURSOR)
                    {
                        self.pending = Some(image);
                    } else {
                        images.lock().unwrap().place(&mut grid, image, None);
                        changed = true;
                    }
                }
                continue;
            }
            if self.matched != 0 {
                if bytes[0] == PREFIX[self.matched] {
                    self.matched += 1;
                    bytes = &bytes[1..];
                    continue;
                }
                self.ansi
                    .advance(&mut *term.lock().unwrap(), &PREFIX[..self.matched]);
                self.matched = 0;
            }
            let end = match memmem::find(bytes, PREFIX) {
                Some(at) => {
                    self.matched = PREFIX.len();
                    at
                }
                None => {
                    let tail = &bytes[bytes.len().saturating_sub(PREFIX.len() - 1)..];
                    if let Some(at) = memchr::memrchr(0x1b, tail)
                        && PREFIX.starts_with(&tail[at..])
                    {
                        self.matched = tail.len() - at;
                    }
                    bytes.len() - self.matched
                }
            };
            if end != 0 {
                self.ansi.advance(&mut *term.lock().unwrap(), &bytes[..end]);
                changed = true;
            }
            bytes = &bytes[end + self.matched..];
        }
        changed
    }
}

fn cursor_prefix(bytes: &[u8]) -> bool {
    bytes == b"\x1b"
        || (bytes.len() < 16
            && bytes.starts_with(b"\x1b[")
            && bytes[2..].iter().all(|b| b.is_ascii_digit() || *b == b';'))
}

fn cursor_row(bytes: &[u8]) -> Option<usize> {
    let row = bytes.strip_prefix(b"\x1b[")?.strip_suffix(b";1H")?;
    std::str::from_utf8(row)
        .ok()?
        .parse::<usize>()
        .ok()?
        .checked_sub(1)
}

struct Placement {
    digest: [u8; 32],
    bitmap: Arc<RenderImage>,
    left: usize,
    width: usize,
    height: usize,
    // One identity per row. The actual cells carry the strong references, so
    // scrollback, alternate screens, erasure and reflow use the grid's own lifetime.
    rows: Vec<Weak<CellExtra>>,
}

impl Placement {
    fn decode(file: &[u8], images: &Mutex<Images>) -> Option<Self> {
        let colon = memchr(b':', &file[..file.len().min(4096)])?;
        let header = std::str::from_utf8(&file[..colon]).ok()?;
        let mut inline = false;
        let (mut width, mut height) = (0, 0);
        for pair in header.split(';') {
            match pair.split_once('=') {
                Some(("inline", value)) => inline = value == "1",
                Some(("width", value)) => width = value.parse().ok()?,
                Some(("height", value)) => height = value.parse().ok()?,
                _ => (),
            }
        }
        if !inline || width == 0 || height == 0 {
            return None;
        }
        let payload = &file[colon + 1..];
        let digest = Sha256::digest(payload).into();
        let cached = images
            .lock()
            .unwrap()
            .placements
            .iter()
            .find(|p| p.digest == digest)
            .map(|p| p.bitmap.clone());
        // Decode on the reader thread without holding either UI-facing lock.
        let bitmap = match cached {
            Some(image) => image,
            None => raster::decode_embedded(&STANDARD.decode(payload).ok()?)?.ok()?,
        };
        Some(Self {
            digest,
            bitmap,
            left: 0,
            width,
            height,
            rows: Vec::new(),
        })
    }
}

#[derive(Default)]
pub(crate) struct Images {
    placements: VecDeque<Placement>,
}

pub(crate) struct VisibleImage {
    pub bitmap: Arc<RenderImage>,
    pub column: usize,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    pub start: usize,
    pub end: usize,
    pub columns: usize,
}

impl Images {
    fn place<T: EventListener>(
        &mut self,
        term: &mut Term<T>,
        mut image: Placement,
        below: Option<usize>,
    ) {
        let grid = term.grid_mut();
        let anchor = grid.cursor.point;
        let mut top = anchor.line.0 as usize;
        image.left = anchor.column.0;
        // A flush of cleared rows ends at the right margin, not the top-left
        // draw position. The reserved block ends on that row, or before CUP.
        if image.left + 1 == grid.columns() && image.width > 1 {
            let end = below
                .filter(|&row| row >= image.height && row <= top)
                .unwrap_or(top + 1);
            top = end.saturating_sub(image.height);
            image.left = 0;
        }
        image.width = image.width.min(grid.columns() - image.left);
        image.height = image.height.min(grid.screen_lines() - top);
        for row in 0..image.height {
            let tag = Arc::new(CellExtra::default());
            image.rows.push(Arc::downgrade(&tag));
            let line = &mut grid[Line((top + row) as i32)];
            for x in image.left..image.left + image.width {
                let cell = &mut line[Column(x)];
                if cell.c != ' ' {
                    continue;
                }
                // A nondefault foreground keeps image-only rows in the scrollbar
                // without adding text to selections or remote terminal snapshots.
                *cell = Cell {
                    extra: Some(tag.clone()),
                    fg: Color::Named(NamedColor::White),
                    bg: cell.bg,
                    ..Cell::default()
                };
            }
        }
        self.placements.push_front(image);
        let mut budget = MAX_RETAINED;
        self.placements.retain(|p| {
            if !p.rows.iter().any(|row| row.strong_count() != 0) {
                return false;
            }
            let Some(remaining) = budget.checked_sub(p.bitmap.as_bytes(0).unwrap().len()) else {
                return false;
            };
            budget = remaining;
            true
        });
        self.placements.truncate(MAX_PLACEMENTS);
    }

    pub(crate) fn visible(&self, frame: &[Indexed<Cell>], cols: usize) -> Vec<VisibleImage> {
        let mut visible: Vec<VisibleImage> = Vec::new();
        for p in &self.placements {
            if p.left >= cols {
                continue;
            }
            let first = visible.len();
            for (y, line) in frame.chunks_exact(cols).enumerate() {
                let Some(tag) = &line[p.left].cell.extra else {
                    continue;
                };
                let Some(row) = p.rows.iter().position(|r| r.as_ptr() == Arc::as_ptr(tag)) else {
                    continue;
                };
                let columns = line[p.left..]
                    .iter()
                    .take(p.width)
                    .take_while(|cell| {
                        cell.cell
                            .extra
                            .as_ref()
                            .is_some_and(|extra| Arc::ptr_eq(tag, extra))
                    })
                    .count();
                let top = y as i32 - row as i32;
                if let Some(last) = visible[first..].last_mut()
                    && last.end == y
                    && last.top == top
                    && last.columns == columns
                {
                    last.end += 1;
                } else {
                    visible.push(VisibleImage {
                        bitmap: p.bitmap.clone(),
                        column: p.left,
                        top,
                        width: p.width,
                        height: p.height,
                        start: y,
                        end: y + 1,
                        columns,
                    });
                }
            }
        }
        visible
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Size;
    use alacritty_terminal::{event::VoidListener, grid::Scroll, term::Config};

    fn visible(term: &Mutex<Term<VoidListener>>, images: &Mutex<Images>) -> Vec<VisibleImage> {
        let grid = term.lock().unwrap();
        let frame = grid
            .renderable_content()
            .display_iter
            .map(|it| Indexed {
                point: it.point,
                cell: it.cell.clone(),
            })
            .collect::<Vec<_>>();
        images.lock().unwrap().visible(&frame, grid.columns())
    }

    #[test]
    fn omp_image_survives_split_reads_scrolling_and_screen_switches_but_not_erasure() {
        let term = Mutex::new(Term::new(Config::default(), &Size(16, 4), VoidListener));
        let images = Mutex::new(Images::default());
        let mut output = Output::default();
        let data = STANDARD.encode(include_bytes!("../../assets/phoenix.png"));
        let bytes = format!(
            "\r\n  \x1b7\x1b[1A\x1b]1337;File=inline=1;width=4;height=2:{data}\x07\x1b8\r\nnext"
        );
        for chunk in bytes.as_bytes().chunks(1) {
            output.advance(&term, &images, chunk);
        }
        let view = visible(&term, &images);
        assert_eq!(view.len(), 1);
        let img = &view[0];
        assert_eq!((img.column, img.top, img.columns, img.end), (2, 0, 4, 2));
        assert_eq!(img.bitmap.size(0).width.0, 256);
        assert_eq!(term.lock().unwrap().grid()[Line(2)][Column(0)].c, 'n');
        output.advance(&term, &images, b"\x1b[?1049h");
        assert!(visible(&term, &images).is_empty());
        output.advance(&term, &images, b"\x1b[?1049l\r\n\r\n");
        let clipped = visible(&term, &images);
        assert_eq!((clipped[0].top, clipped[0].end), (-1, 1));
        term.lock().unwrap().scroll_display(Scroll::Delta(1));
        assert_eq!(visible(&term, &images)[0].end, 2);
        output.advance(&term, &images, b"\x1b[3J\x1b[2J");
        assert!(visible(&term, &images).is_empty());
    }

    #[test]
    fn hidden_conpty_cursor_uses_the_reserved_rows_not_the_last_column() {
        let term = Mutex::new(Term::new(Config::default(), &Size(16, 10), VoidListener));
        let images = Mutex::new(Images::default());
        let mut output = Output::default();
        let data = STANDARD.encode(include_bytes!("../../assets/phoenix.png"));
        let file = format!("\x1b]1337;File=inline=1;width=6;height=3:{data}\x07");
        let bytes = format!(
            "before\x1b[?25l\x1b[10;1H\x1b[16C{file}\x1b[5;1H\x1b[K\r\n\r\n\x1b[16C{file}\r\nafter"
        );
        for chunk in bytes.as_bytes().chunks(1) {
            output.advance(&term, &images, chunk);
        }
        let view = visible(&term, &images);
        assert_eq!(view.len(), 2);
        assert_eq!((view[0].column, view[0].top, view[0].end), (0, 4, 7));
        assert_eq!((view[1].column, view[1].top, view[1].end), (0, 1, 4));
        assert_eq!(term.lock().unwrap().grid()[Line(7)][Column(0)].c, 'a');
    }

    #[test]
    fn invalid_and_non_inline_files_do_not_print_payload_or_swallow_the_next_command() {
        let term = Mutex::new(Term::new(Config::default(), &Size(16, 4), VoidListener));
        let images = Mutex::new(Images::default());
        let mut output = Output::default();
        let data = STANDARD.encode(include_bytes!("../../assets/phoenix.png"));
        let bytes = format!(
            "\x1b]1337;File=width=5;height=2:{data}\x07\x1b]1337;File=inline=1;width=3;height=2:bad!\x1b\\ok"
        );
        output.advance(&term, &images, bytes.as_bytes());
        assert!(visible(&term, &images).is_empty());
        assert_eq!(term.lock().unwrap().grid()[Line(0)][Column(0)].c, 'o');
        output.advance(&term, &images, b"\x1b]1337;File=inline=1;width=5;height=2:");
        let part = [b'A'; 16384];
        for _ in 0..=MAX_ENCODED / part.len() {
            output.advance(&term, &images, &part);
        }
        output.advance(&term, &images, b"\x07!");
        assert_eq!(term.lock().unwrap().grid()[Line(0)][Column(2)].c, '!');
    }
}
