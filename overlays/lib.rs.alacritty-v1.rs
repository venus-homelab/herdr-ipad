#![allow(dead_code)]
//! Rust-native VT state machine for herdr (armv7s-apple-ios port).
//!
//! Replaces the zig FFI (ghostty-vt 0.16) with alacritty_terminal as the
//! terminal state-machine kernel. The public API mirrors the FFI-era
//! surface herdr already consumes, so herdr's own code is untouched.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub mod pane_graphics_files;

// ============================================================
// Pure data types consumed by herdr
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellWide {
    Narrow,
    Wide,
    SpacerHead,
    SpacerTail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CellColor {
    #[default]
    Reset,
    Named(u8),
    Palette(u8),
    Rgb(u8, u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CellStyle {
    pub fg_color: Option<CellColor>,
    pub bg_color: Option<CellColor>,
    pub underline_color: Option<CellColor>,
    pub bold: bool,
    pub italic: bool,
    pub faint: bool,
    pub blink: bool,
    pub underlined: bool,
    pub strikethrough: bool,
    pub invisible: bool,
    pub inverse: bool,
    pub underline: Underline,
}

impl Default for CellBasicData {
    fn default() -> Self {
        Self { wide: CellWide::Narrow, style: CellStyle::default() }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellBasicData {
    pub wide: CellWide,
    pub style: CellStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusEvent {
    Gained,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveScreen {
    Primary,
    Alternate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dirty {
    None,
    Rows,
    Full,
}

pub const MOD_SHIFT: u16 = 1;
pub const MOD_CTRL: u16 = 2;
pub const MOD_ALT: u16 = 4;
pub const MOD_SUPER: u16 = 8;

pub const MODE_SYNCHRONIZED_OUTPUT: u32 = 1 << 0;

pub const MOUSE_ACTION_PRESS: i32 = 0;
pub const MOUSE_ACTION_RELEASE: i32 = 1;
pub const MOUSE_ACTION_MOTION: i32 = 2;
pub const MOUSE_BUTTON_LEFT: i32 = 0;
pub const MOUSE_BUTTON_MIDDLE: i32 = 1;
pub const MOUSE_BUTTON_RIGHT: i32 = 2;

#[derive(Debug, Clone)]
pub struct Error {
    pub code: i32,
    pub message: String,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ghostty error {}", self.code)
    }
}
impl std::error::Error for Error {}
impl Error {
    pub fn code(&self) -> i32 {
        self.code
    }
}
fn color_to_cell_color(color: alacritty_terminal::vte::ansi::Color) -> CellColor {
    use alacritty_terminal::vte::ansi::Color;
    match color {
        Color::Named(named) => CellColor::Named(named as u8),
        Color::Indexed(idx) => CellColor::Palette(idx),
        Color::Spec(rgb) => CellColor::Rgb(rgb.r, rgb.g, rgb.b),
    }
}

fn err_generic() -> Error {
    Error { code: -1, message: "operation failed".into() }
}
type Result<T> = std::result::Result<T, Error>;

// ============================================================
// Terminal (alacritty kernel)
// ============================================================

#[derive(Default, Clone, Copy)]
pub struct Size {
    pub cols: usize,
    pub lines: usize,
}

impl alacritty_terminal::grid::Dimensions for Size {
    fn columns(&self) -> usize {
        self.cols
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn total_lines(&self) -> usize {
        self.lines
    }
}

/// Events forwarded out of the terminal (herdr consumes these the same way
/// it consumed the FFI-era callback data).
#[derive(Debug, Clone)]
pub enum TermEvent {
    /// Bytes the terminal wants written back to the pty (DA/DSR replies,
    /// bracketed paste, kitty keyboard queries...).
    PtyWrite(Vec<u8>),
    PwdChanged(String),
    Bell,
    SizeReport { rows: u16, cols: u16 },
    ColorReport { index: usize, rgb: RgbColor },
}

#[derive(Default)]
pub struct SharedEvents {
    inner: Mutex<Vec<TermEvent>>,
}
impl SharedEvents {
    pub fn push(&self, event: TermEvent) {
        self.inner.lock().unwrap().push(event);
    }
    pub fn take(&self) -> Vec<TermEvent> {
        std::mem::take(&mut self.inner.lock().unwrap())
    }
}

struct Listener {
    events: Arc<SharedEvents>,
    pty_out: Arc<Mutex<Vec<u8>>>,
    pwd: Arc<Mutex<String>>,
}
impl alacritty_terminal::event::EventListener for Listener {
    fn send_event(&self, event: alacritty_terminal::event::Event) {
        use alacritty_terminal::event::Event;
        match event {
            Event::PtyWrite(text) => {
                self.pty_out.lock().unwrap().extend_from_slice(text.as_bytes());
            }
            Event::Bell => self.events.push(TermEvent::Bell),
            Event::Title(_) => {}
            Event::ClipboardStore(_, data) => {
                // OSC 52 store: recorded for herdr's clipboard path.
                self.events.push(TermEvent::PwdChanged(data));
            }
            _ => {}
        }
    }
}

pub struct Terminal {
    term: alacritty_terminal::term::Term<Listener>,
    parser: alacritty_terminal::vte::ansi::Processor,
    events: Arc<SharedEvents>,
    pty_out: Arc<Mutex<Vec<u8>>>,
    pwd: Arc<Mutex<String>>,
    size: Size,
    max_scrollback: usize,
}

impl Terminal {
    pub fn new(cols: u16, rows: u16, max_scrollback: usize) -> Result<Self> {
        let size = Size { cols: cols as usize, lines: rows as usize };
        let events = Arc::new(SharedEvents::default());
        let pty_out = Arc::new(Mutex::new(Vec::new()));
        let pwd = Arc::new(Mutex::new(String::new()));
        let listener = Listener { events: Arc::clone(&events), pty_out: Arc::clone(&pty_out), pwd: Arc::clone(&pwd) };
        let term = alacritty_terminal::term::Term::new(
            alacritty_terminal::term::Config::default(),
            &size,
            listener,
        );
        Ok(Self {
            term,
            parser: alacritty_terminal::vte::ansi::Processor::new(),
            events,
            pty_out,
            pwd,
            size,
            max_scrollback,
        })
    }

    /// Feed VT bytes (as if read from the pty).
    pub fn vt_write(&mut self, bytes: &[u8]) -> Result<()> {
        self.parser.advance(&mut self.term, bytes);
        Ok(())
    }

    /// Bytes the terminal wants written back to the pty.
    pub fn take_pty_output(&mut self) -> Vec<u8> {
        let mut out = self.pty_out.lock().unwrap().clone();
        for event in self.events.take() {
            if let TermEvent::PtyWrite(bytes) = event {
                out.extend_from_slice(&bytes);
            }
        }
        self.pty_out.lock().unwrap().clear();
        out
    }

    pub fn pending_events(&mut self) -> Vec<TermEvent> {
        self.events.take()
    }

    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        self.size = Size { cols: cols as usize, lines: rows as usize };
        self.term.resize(self.size);
        Ok(())
    }

    pub fn cols(&self) -> u16 {
        self.size.cols as u16
    }

    pub fn rows(&self) -> u16 {
        self.size.lines as u16
    }

    pub fn clear_screen(&mut self) -> Result<()> {
        // alacritty Terminal has no direct clear API; emulate by feeding CSI.
        let bytes = b"\x1b[2J\x1b[H";
        self.parser.advance(&mut self.term, bytes);
        Ok(())
    }

    pub fn reset(&mut self) -> Result<()> {
        let bytes = b"\x1bc"; // RIS full reset
        self.parser.advance(&mut self.term, bytes);
        Ok(())
    }

    pub fn default_palette(&self) -> Result<HashMap<usize, RgbColor>> {
        Ok(HashMap::new())
    }
}

// ============================================================
// RenderState (snapshot taken from the Term)
// ============================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellSnapshot {
    pub grapheme: String,
    pub wide: CellWide,
    pub style: CellStyle,
    pub palette_fg: Option<CellColor>,
    pub palette_bg: Option<CellColor>,
    pub content_bg: Option<CellColor>,
}

#[derive(Debug, Clone)]
pub struct RowSnapshot {
    pub cells: Vec<CellSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderCursor {
    pub x: u16,
    pub y: u16,
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RenderColors {
    pub fg: Option<CellColor>,
    pub bg: Option<CellColor>,
}

pub struct RenderState {
    snapshot: Vec<RowSnapshot>,
    cursor: RenderCursor,
    colors: RenderColors,
    palette: HashMap<usize, RgbColor>,
    cols: u16,
    rows: u16,
    dirty: Dirty,
}

impl Default for RenderState {
    fn default() -> Self {
        Self::new().unwrap_or(Self {
            snapshot: Vec::new(),
            cursor: RenderCursor { x: 0, y: 0, visible: true },
            colors: RenderColors::default(),
            palette: HashMap::new(),
            cols: 80,
            rows: 24,
            dirty: Dirty::Full,
        })
    }
}

impl RenderState {
    pub fn new() -> Result<Self> {
        Ok(Self {
            snapshot: Vec::new(),
            cursor: RenderCursor { x: 0, y: 0, visible: true },
            colors: RenderColors::default(),
            palette: HashMap::new(),
            cols: 80,
            rows: 24,
            dirty: Dirty::Full,
        })
    }

    /// Take a snapshot of the terminal's renderable content.
    pub fn update(&mut self, terminal: &Terminal) -> Result<()> {
        use alacritty_terminal::grid::Dimensions as _;
        use alacritty_terminal::term::cell::Flags;
        let grid = terminal.term.grid();
        self.cols = grid.columns() as u16;
        self.rows = grid.screen_lines() as u16;
        self.cursor = RenderCursor {
            x: grid.cursor.point.column.0 as u16,
            y: grid.cursor.point.line.0 as u16,
            visible: true,
        };
        self.dirty = Dirty::Full;

        // Group the linear display iterator into rows by point.line.
        let mut by_line: HashMap<i32, Vec<CellSnapshot>> = HashMap::new();
        let mut order: Vec<i32> = Vec::new();
        for indexed in grid.display_iter() {
            let line: i32 = indexed.point.line.0;
            let cell = indexed.cell;
            let c = cell.c;
                        let grapheme = if c == ' ' {
                            " ".to_string()
                        } else {
                            c.to_string()
                        };
                        let wide = if cell.flags.contains(Flags::WIDE_CHAR) {
                            CellWide::Wide
                        } else if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                            CellWide::SpacerTail
                        } else {
                            CellWide::Narrow
                        };
                        let mut style = CellStyle {
                            fg_color: None,
                            bg_color: None,
                            underline_color: None,
                            bold: cell.flags.contains(Flags::BOLD),
                            italic: cell.flags.contains(Flags::ITALIC),
                            faint: cell.flags.contains(Flags::DIM),
                            blink: false,
                            underlined: cell.flags.contains(Flags::UNDERLINE),
                            strikethrough: cell.flags.contains(Flags::STRIKEOUT),
                            invisible: cell.flags.contains(Flags::HIDDEN),
                            inverse: cell.flags.contains(Flags::INVERSE),
                            underline: if cell.flags.contains(Flags::UNDERLINE) {
                                Underline::Single
                            } else {
                                Underline::None
                            },
                        };
                        style.fg_color = Some(color_to_cell_color(cell.fg));
                        style.bg_color = Some(color_to_cell_color(cell.bg));
                        let entry = by_line.entry(line).or_insert_with(|| {
                            order.push(line);
                            Vec::new()
                        });
                        entry.push(CellSnapshot {
                            grapheme,
                            wide,
                            style,
                            palette_fg: None,
                            palette_bg: None,
                            content_bg: None,
                        });
                    }
        order.sort();
        self.snapshot = order
            .into_iter()
            .map(|line| RowSnapshot { cells: by_line.remove(&line).unwrap_or_default() })
            .collect();
        Ok(())
    }

    pub fn cols(&self) -> Result<u16> {
        Ok(self.cols)
    }
    pub fn rows(&self) -> Result<u16> {
        Ok(self.rows)
    }
    pub fn dirty(&self) -> Result<Dirty> {
        Ok(self.dirty)
    }
    pub fn set_dirty(&mut self, dirty: Dirty) -> Result<()> {
        self.dirty = dirty;
        Ok(())
    }
    pub fn clean(&mut self) -> Result<()> {
        self.dirty = Dirty::None;
        Ok(())
    }
    pub fn cursor(&self) -> Result<RenderCursor> {
        Ok(self.cursor)
    }
    pub fn colors(&self) -> Result<RenderColors> {
        Ok(self.colors)
    }
    pub fn default_palette(&self) -> Result<HashMap<usize, RgbColor>> {
        Ok(self.palette.clone())
    }

    pub fn populate_row_iterator<'a>(
        &'a self,
        iterator: &'a mut RowIterator,
    ) -> Result<RowIter<'a>> {
        iterator.row_idx = 0;
        Ok(RowIter { state: self, row_idx: 0 })
    }

    fn line(&self, idx: usize) -> Option<&RowSnapshot> {
        self.snapshot.get(idx)
    }
}

/// Row iterator over a render-state snapshot.
pub struct RowIterator {
    row_idx: usize,
}

impl Default for RowIterator {
    fn default() -> Self {
        Self::new().unwrap_or(Self { row_idx: 0 })
    }
}

impl RowIterator {
    pub fn new() -> Result<Self> {
        Ok(Self { row_idx: 0 })
    }
}

pub struct RowIter<'a> {
    state: &'a RenderState,
    row_idx: usize,
}

impl RowIter<'_> {
    pub fn next(&mut self) -> bool {
        if self.row_idx < self.state.rows as usize {
            self.row_idx += 1;
            true
        } else {
            false
        }
    }

    /// Populate the row-cells iterator with the current row (1-based cursor).
    pub fn populate_cells(&self, cells: &mut RowCells) -> Result<()> {
        cells.populate_from(self.state, self.row_idx.saturating_sub(1));
        Ok(())
    }
}

/// Row-cells iterator over the snapshot row.
pub struct RowCells {
    snapshot: Vec<CellSnapshot>,
    row_idx: usize,
    cell_idx: usize,
}

impl Default for RowCells {
    fn default() -> Self {
        Self::new().unwrap_or(Self { snapshot: Vec::new(), row_idx: 0, cell_idx: 0 })
    }
}

impl RowCells {
    pub fn new() -> Result<Self> {
        Ok(Self { snapshot: Vec::new(), row_idx: 0, cell_idx: 0 })
    }

    pub fn populate_from(&mut self, state: &RenderState, row_idx: usize) {
        self.snapshot = state
            .line(row_idx)
            .map(|row| row.cells.clone())
            .unwrap_or_default();
        self.row_idx = row_idx;
        self.cell_idx = 0;
    }

    pub fn next(&mut self) -> bool {
        if self.cell_idx < self.snapshot.len() {
            self.cell_idx += 1;
            true
        } else {
            false
        }
    }

    fn current(&self) -> Option<&CellSnapshot> {
        self.snapshot.get(self.cell_idx.saturating_sub(1))
    }

    pub fn basic_data(&self) -> Option<CellBasicData> {
        self.current().map(|c| CellBasicData { wide: c.wide, style: c.style })
    }

    pub fn fg_color(&self) -> Result<Option<CellColor>> {
        Ok(self.current().and_then(|c| c.palette_fg))
    }

    pub fn bg_color(&self) -> Result<Option<CellColor>> {
        Ok(self.current().and_then(|c| c.palette_bg))
    }

    pub fn content_bg_color(&self) -> Result<Option<CellColor>> {
        Ok(self.current().and_then(|c| c.content_bg))
    }

    pub fn grapheme_text_into(&self, bytes: &mut Vec<u8>) -> Result<()> {
        if let Some(cell) = self.current() {
            bytes.clear();
            bytes.extend_from_slice(cell.grapheme.as_bytes());
        }
        Ok(())
    }
}
