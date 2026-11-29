//! Rust-native VT state machine for herdr (armv7s-apple-ios port).
//!
//! Replaces the zig FFI (ghostty-vt 0.16) with alacritty_terminal as the
//! terminal state-machine kernel. The public API mirrors the FFI-era
//! surface herdr already consumes, so herdr's own code is untouched.
//!
//! Known degradations vs the zig backend (documented in the herdr-ipad
//! repo docs/herdr.md):
//! - kitty graphics pipeline disabled (was the SIGSEGV source on arm32)
//! - per-row damage tracking is coarse (every snapshot marks rows dirty)
//! - hyperlink word-selection is a simple bounded whitespace-token scan

use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

pub mod ffi;
pub mod input;
pub mod kitty;
pub mod palette;

pub use input::{EncoderModes, KeyEncoder, KeyEvent, MouseEncoder, MouseEvent};
pub use kitty::{
    KittyImageDescriptor, KittyImageFormat, KittyImagePlacement, KittyPlacementRenderInfo,
};
use palette::xterm256_default;

pub mod pane_graphics_files;

// ============================================================
// Constants
// ============================================================

pub const TERM: &str = "xterm-256color";

pub const MOD_SHIFT: u16 = 1;
pub const MOD_CTRL: u16 = 2;
pub const MOD_ALT: u16 = 4;
pub const MOD_SUPER: u16 = 8;

pub const MODE_APPLICATION_CURSOR_KEYS: u16 = 1;
pub const MODE_FOCUS_EVENT: u16 = 1004;
pub const MODE_MOUSE_UTF8: u16 = 1005;
pub const MODE_MOUSE_SGR: u16 = 1006;
pub const MODE_MOUSE_ALTERNATE_SCROLL: u16 = 1007;
pub const MODE_MOUSE_SGR_PIXELS: u16 = 1016;
pub const MODE_BRACKETED_PASTE: u16 = 2004;
pub const MODE_SYNCHRONIZED_OUTPUT: u16 = 2026;
pub const MODE_GRAPHEME_CLUSTER: u16 = 2027;
pub const MODE_COLOR_SCHEME_REPORT: u16 = 2031;

pub const MOUSE_ACTION_PRESS: ffi::GhosttyMouseAction = ffi::GhosttyMouseAction_GHOSTTY_MOUSE_ACTION_PRESS;
pub const MOUSE_ACTION_RELEASE: ffi::GhosttyMouseAction =
    ffi::GhosttyMouseAction_GHOSTTY_MOUSE_ACTION_RELEASE;
pub const MOUSE_ACTION_MOTION: ffi::GhosttyMouseAction =
    ffi::GhosttyMouseAction_GHOSTTY_MOUSE_ACTION_MOTION;
pub const MOUSE_BUTTON_LEFT: ffi::GhosttyMouseButton = ffi::GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_LEFT;
pub const MOUSE_BUTTON_RIGHT: ffi::GhosttyMouseButton =
    ffi::GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_RIGHT;
pub const MOUSE_BUTTON_MIDDLE: ffi::GhosttyMouseButton =
    ffi::GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_MIDDLE;
pub const MOUSE_BUTTON_WHEEL_UP: ffi::GhosttyMouseButton =
    ffi::GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_FOUR;
pub const MOUSE_BUTTON_WHEEL_DOWN: ffi::GhosttyMouseButton =
    ffi::GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_FIVE;
pub const MOUSE_BUTTON_WHEEL_LEFT: ffi::GhosttyMouseButton =
    ffi::GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_SIX;
pub const MOUSE_BUTTON_WHEEL_RIGHT: ffi::GhosttyMouseButton =
    ffi::GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_SEVEN;
pub const MOUSE_FORMAT_SGR: ffi::GhosttyMouseFormat =
    ffi::GhosttyMouseFormat_GHOSTTY_MOUSE_FORMAT_SGR;
pub const MOUSE_FORMAT_SGR_PIXELS: ffi::GhosttyMouseFormat =
    ffi::GhosttyMouseFormat_GHOSTTY_MOUSE_FORMAT_SGR_PIXELS;

pub const KITTY_UNICODE_PLACEHOLDER: u32 = 0x10EEEE;

// ============================================================
// Data types consumed by herdr
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CellWide {
    Narrow,
    Wide,
    SpacerHead,
    SpacerTail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellColor {
    Palette(u8),
    Rgb(RgbColor),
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
    pub inverse: bool,
    pub invisible: bool,
    pub strikethrough: bool,
    pub overline: bool,
    pub underline: u8,
    pub underlined: bool,
}

impl CellStyle {
    fn is_default(&self) -> bool {
        self.fg_color.is_none()
            && self.bg_color.is_none()
            && self.underline_color.is_none()
            && !self.bold
            && !self.italic
            && !self.faint
            && !self.blink
            && !self.inverse
            && !self.invisible
            && !self.strikethrough
            && !self.overline
            && self.underline == 0
            && !self.underlined
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellBasicData {
    pub wide: CellWide,
    pub has_hyperlink: bool,
    pub has_styling: bool,
    pub style: CellStyle,
}

impl Default for CellBasicData {
    fn default() -> Self {
        Self {
            wide: CellWide::Narrow,
            has_hyperlink: false,
            has_styling: false,
            style: CellStyle::default(),
        }
    }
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
    Clean,
    Partial,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalCompressionResult {
    Unsupported,
    Pending,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowSelection {
    pub start_x: u16,
    pub end_x: u16,
}

impl RowSelection {
    pub fn range(self) -> RangeInclusive<u16> {
        self.start_x..=self.end_x
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorScheme {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorVisualStyle {
    Bar,
    Block,
    Underline,
    BlockHollow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalScrollbar {
    pub total: usize,
    pub offset: usize,
    pub len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorViewport {
    pub x: u16,
    pub y: u16,
    pub wide_tail: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderCursor {
    pub viewport: Option<CursorViewport>,
    pub visible: bool,
    pub blinking: bool,
    pub visual_style: CursorVisualStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderColors {
    pub background: RgbColor,
    pub foreground: RgbColor,
    pub palette: [RgbColor; 256],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenTextCell {
    pub wide: CellWide,
    pub graphemes: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenTextRow {
    pub cells: Vec<ScreenTextCell>,
    pub soft_wrapped: bool,
    pub wrap_continuation: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LinkTarget {
    Uri(String),
    Text { text: String, clicked_byte: usize },
}

/// Inclusive display-cell columns on the current viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkRegion {
    pub row: u16,
    pub start_col: u16,
    pub end_col: u16,
}

#[derive(Debug, Clone)]
pub struct Error {
    pub code: i32,
    pub message: String,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ghostty error {}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}
impl Error {
    pub fn code(&self) -> i32 {
        self.code
    }
}

fn err<T>(code: i32, message: &str) -> Result<T> {
    Err(Error { code, message: message.to_owned() })
}

fn err_generic<T>() -> Result<T> {
    err(-1, "operation failed")
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Default, Clone, Copy)]
pub struct GridSize {
    pub cols: usize,
    pub lines: usize,
}

impl alacritty_terminal::grid::Dimensions for GridSize {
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

// ============================================================
// Events
// ============================================================

/// Events forwarded out of the terminal.
#[derive(Debug, Clone)]
pub enum TermEvent {
    PtyWrite(Vec<u8>),
    ClipboardStore(Vec<u8>),
    Bell,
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

type WritePtyCallback = Box<dyn FnMut(&[u8]) + Send>;

#[derive(Default)]
struct ListenerShared {
    pty_out: Mutex<Vec<u8>>,
    write_pty: Mutex<Option<WritePtyCallback>>,
    events: SharedEvents,
}

struct Listener {
    shared: Arc<ListenerShared>,
}

impl alacritty_terminal::event::EventListener for Listener {
    fn send_event(&self, event: alacritty_terminal::event::Event) {
        use alacritty_terminal::event::Event;
        match event {
            Event::PtyWrite(text) => {
                let bytes = text.into_bytes();
                let mut cb = self.shared.write_pty.lock().unwrap();
                match cb.as_mut() {
                    Some(callback) => callback(&bytes),
                    None => self.shared.pty_out.lock().unwrap().extend_from_slice(&bytes),
                }
            }
            Event::Bell => self.shared.events.push(TermEvent::Bell),
            Event::ClipboardStore(_, data) => {
                self.shared
                    .events
                    .push(TermEvent::ClipboardStore(data.into_bytes()));
            }
            _ => {}
        }
    }
}

// ============================================================
// Terminal
// ============================================================

/// Snapshot of the mode bits the encoders care about.
#[derive(Debug, Clone, Copy, Default)]
pub struct ModeSnapshot {
    pub app_cursor: bool,
    pub bracketed_paste: bool,
    pub sgr_mouse: bool,
    pub sgr_pixels: bool,
    pub utf8_mouse: bool,
    pub mouse_click: bool,
    pub mouse_motion: bool,
    pub mouse_drag: bool,
    pub alternate_scroll: bool,
    pub focus_events: bool,
}

use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::Color as AColor;

pub struct Terminal {
    term: alacritty_terminal::term::Term<Listener>,
    parser: alacritty_terminal::vte::ansi::Processor,
    shared: Arc<ListenerShared>,
    size: GridSize,
    max_scrollback: usize,
    /// Host-side mode overrides (herdr's mode_set calls), layered over the
    /// app-driven modes alacritty tracks.
    mode_overrides: HashMap<u16, bool>,
    color_scheme: Option<ColorScheme>,
    default_palette: Option<[RgbColor; 256]>,
    cell_width_px: u32,
    cell_height_px: u32,
    compression_activity: u64,
}

impl Terminal {
    pub fn new(cols: u16, rows: u16, max_scrollback: usize) -> Result<Self> {
        let size = GridSize { cols: cols as usize, lines: rows as usize };
        let shared = Arc::new(ListenerShared::default());
        let listener = Listener { shared: Arc::clone(&shared) };
        let term = alacritty_terminal::term::Term::new(
            alacritty_terminal::term::Config::default(),
            &size,
            listener,
        );
        Ok(Self {
            term,
            parser: alacritty_terminal::vte::ansi::Processor::new(),
            shared,
            size,
            max_scrollback,
            mode_overrides: HashMap::new(),
            color_scheme: None,
            default_palette: None,
            cell_width_px: 0,
            cell_height_px: 0,
            compression_activity: 0,
        })
    }

    /// Feed VT bytes (as if read from the pty). This is the FFI-era
    /// `write`: pty output INTO the terminal.
    pub fn write(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
        self.compression_activity = self.compression_activity.saturating_add(bytes.len() as u64);
    }

    /// Alias kept from the skeleton era.
    pub fn vt_write(&mut self, bytes: &[u8]) -> Result<()> {
        self.write(bytes);
        Ok(())
    }

    /// Bytes the terminal wants written back to the pty (only when no
    /// write-pty callback is installed).
    pub fn take_pty_output(&mut self) -> Vec<u8> {
        let mut out = std::mem::take(&mut *self.shared.pty_out.lock().unwrap());
        for event in self.shared.events.take() {
            if let TermEvent::PtyWrite(bytes) = event {
                out.extend_from_slice(&bytes);
            }
        }
        out
    }

    /// Install the callback that receives terminal→pty responses (DA/DSR
    /// replies, mouse events, bracketed paste...).
    pub fn set_write_pty_callback<F>(&mut self, callback: F) -> Result<()>
    where
        F: FnMut(&[u8]) + Send + 'static,
    {
        *self.shared.write_pty.lock().unwrap() = Some(Box::new(callback));
        Ok(())
    }

    pub fn take_bell_count(&mut self) -> u16 {
        let mut count = 0u16;
        for event in self.shared.events.take() {
            if matches!(event, TermEvent::Bell) {
                count = count.saturating_add(1);
            }
        }
        count
    }

    pub fn take_pwd_changes(&mut self) -> Vec<Vec<u8>> {
        // alacritty_terminal does not track OSC 7; herdr's cwd indicator
        // degrades to empty (pane keeps its last known cwd).
        Vec::new()
    }

    pub fn take_clipboard_writes(&mut self) -> Vec<Vec<u8>> {
        self.shared
            .events
            .take()
            .into_iter()
            .filter_map(|event| match event {
                TermEvent::ClipboardStore(data) => Some(data),
                _ => None,
            })
            .collect()
    }

    pub fn pending_events(&mut self) -> Vec<TermEvent> {
        self.shared.events.take()
    }

    // ---- modes ----

    fn term_mode_bit(mode: u16) -> Option<TermMode> {
        let bit = match mode {
            MODE_APPLICATION_CURSOR_KEYS => TermMode::APP_CURSOR,
            1000 => TermMode::MOUSE_REPORT_CLICK,
            1002 => TermMode::MOUSE_DRAG,
            1003 => TermMode::MOUSE_MOTION,
            MODE_FOCUS_EVENT => TermMode::FOCUS_IN_OUT,
            MODE_MOUSE_UTF8 => TermMode::UTF8_MOUSE,
            MODE_MOUSE_SGR => TermMode::SGR_MOUSE,
            MODE_MOUSE_ALTERNATE_SCROLL => TermMode::ALTERNATE_SCROLL,
            MODE_BRACKETED_PASTE => TermMode::BRACKETED_PASTE,
            _ => return None,
        };
        Some(bit)
    }

    pub fn mode_get(&self, mode: u16) -> Result<bool> {
        if let Some(&value) = self.mode_overrides.get(&mode) {
            return Ok(value);
        }
        if let Some(bit) = Self::term_mode_bit(mode) {
            return Ok(self.term.mode().contains(bit));
        }
        // Modes alacritty does not track (1016/2026/2027/2031 and friends):
        // default off unless herdr set an override above.
        Ok(false)
    }

    pub fn mode_set(&mut self, mode: u16, value: bool) -> Result<()> {
        self.mode_overrides.insert(mode, value);
        Ok(())
    }

    pub fn kitty_keyboard_flags(&self) -> Result<u8> {
        let mode = self.term.mode();
        let mut flags = 0u8;
        if mode.contains(TermMode::DISAMBIGUATE_ESC_CODES) {
            flags |= 0x1;
        }
        if mode.contains(TermMode::REPORT_EVENT_TYPES) {
            flags |= 0x2;
        }
        if mode.contains(TermMode::REPORT_ALTERNATE_KEYS) {
            flags |= 0x4;
        }
        if mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC) {
            flags |= 0x8;
        }
        if mode.contains(TermMode::REPORT_ASSOCIATED_TEXT) {
            flags |= 0x10;
        }
        Ok(flags)
    }

    pub fn mouse_tracking_enabled(&self) -> Result<bool> {
        Ok(self.term.mode().intersects(TermMode::MOUSE_MODE))
    }

    pub fn modify_other_keys_enabled(&self) -> Result<bool> {
        // alacritty_terminal does not track xterm modifyOtherKeys; herdr's
        // legacy key path uses false (classic behaviour), which is correct
        // for the vast majority of panes.
        Ok(false)
    }

    pub fn active_screen(&self) -> Result<ActiveScreen> {
        if self.term.mode().contains(TermMode::ALT_SCREEN) {
            Ok(ActiveScreen::Alternate)
        } else {
            Ok(ActiveScreen::Primary)
        }
    }

    pub(crate) fn mode_snapshot(&self) -> ModeSnapshot {
        let m = self.term.mode();
        ModeSnapshot {
            app_cursor: m.contains(TermMode::APP_CURSOR),
            bracketed_paste: m.contains(TermMode::BRACKETED_PASTE),
            sgr_mouse: m.contains(TermMode::SGR_MOUSE),
            sgr_pixels: self.mode_overrides.get(&MODE_MOUSE_SGR_PIXELS).copied().unwrap_or(false),
            utf8_mouse: m.contains(TermMode::UTF8_MOUSE),
            mouse_click: m.contains(TermMode::MOUSE_REPORT_CLICK),
            mouse_motion: m.contains(TermMode::MOUSE_MOTION),
            mouse_drag: m.contains(TermMode::MOUSE_DRAG),
            alternate_scroll: m.contains(TermMode::ALTERNATE_SCROLL),
            focus_events: m.contains(TermMode::FOCUS_IN_OUT),
        }
    }

    // ---- geometry / scrolling ----

    pub fn resize(&mut self, cols: u16, rows: u16, cell_width_px: u32, cell_height_px: u32) -> Result<()> {
        self.size = GridSize { cols: cols as usize, lines: rows as usize };
        self.cell_width_px = cell_width_px;
        self.cell_height_px = cell_height_px;
        self.term.resize(self.size);
        Ok(())
    }

    pub fn cols(&self) -> Result<u16> {
        Ok(self.size.cols as u16)
    }

    pub fn rows(&self) -> Result<u16> {
        Ok(self.size.lines as u16)
    }

    pub fn max_scrollback(&self) -> usize {
        self.max_scrollback
    }

    fn history_rows(&self) -> usize {
        use alacritty_terminal::grid::Dimensions as _;
        let grid = self.term.grid();
        grid.total_lines().saturating_sub(grid.screen_lines())
    }

    pub fn total_rows(&self) -> Result<usize> {
        use alacritty_terminal::grid::Dimensions as _;
        Ok(self.term.grid().total_lines())
    }

    pub fn scrollback_rows(&self) -> Result<usize> {
        Ok(self.history_rows())
    }

    pub fn scrollbar(&self) -> Result<TerminalScrollbar> {
        use alacritty_terminal::grid::Dimensions as _;
        let grid = self.term.grid();
        let history = self.history_rows();
        let screen = grid.screen_lines();
        let offset = history.saturating_sub(grid.display_offset());
        Ok(TerminalScrollbar { total: history + screen, offset, len: screen })
    }

    pub fn scroll_viewport_bottom(&mut self) {
        self.term.grid_mut().scroll_display(alacritty_terminal::grid::Scroll::Bottom);
    }

    pub fn scroll_viewport_delta(&mut self, delta: isize) {
        if delta != 0 {
            self.term
                .grid_mut()
                .scroll_display(alacritty_terminal::grid::Scroll::Delta(delta as i32));
        }
    }

    pub fn scroll_viewport_row(&mut self, row: usize) {
        use alacritty_terminal::grid::Dimensions as _;
        let history = self.history_rows();
        let desired = history.saturating_sub(row);
        let current = self.term.grid().display_offset();
        let delta = desired as isize - current as isize;
        self.scroll_viewport_delta(delta);
    }

    pub fn cursor_y(&self) -> Result<u16> {
        Ok(self.term.grid().cursor.point.line.0.max(0) as u16)
    }

    // ---- colors ----

    pub fn set_default_palette(&mut self, palette: &[RgbColor; 256]) -> Result<()> {
        self.default_palette = Some(*palette);
        Ok(())
    }

    pub fn default_palette(&self) -> Result<[RgbColor; 256]> {
        Ok(self.default_palette.unwrap_or_else(xterm256_default))
    }

    pub fn set_color_scheme(&mut self, color_scheme: Option<ColorScheme>) -> Option<ColorScheme> {
        std::mem::replace(&mut self.color_scheme, color_scheme)
    }

    pub fn effective_foreground_color(&self) -> Result<Option<RgbColor>> {
        Ok(self.term.colors()[alacritty_terminal::vte::ansi::NamedColor::Foreground].map(Into::into))
    }

    pub fn effective_cursor_color(&self) -> Result<Option<RgbColor>> {
        Ok(self.term.colors()[alacritty_terminal::vte::ansi::NamedColor::Cursor].map(Into::into))
    }

    pub fn width_px(&self) -> Result<u32> {
        Ok(self.cell_width_px.saturating_mul(self.size.cols as u32))
    }

    pub fn height_px(&self) -> Result<u32> {
        Ok(self.cell_height_px.saturating_mul(self.size.lines as u32))
    }

    // ---- screen clearing ----

    pub fn clear_screen(&mut self) -> bool {
        self.term.grid_mut().clear_viewport();
        true
    }

    pub fn reset(&mut self) -> Result<()> {
        self.write(b"\x1bc");
        Ok(())
    }

    // ---- compression (unsupported: pure-Rust renderer keeps the grid hot) ----

    pub fn compression_activity(&self) -> Result<u64> {
        Ok(self.compression_activity)
    }

    pub fn compress_incremental(&mut self) -> Result<TerminalCompressionResult> {
        Ok(TerminalCompressionResult::Unsupported)
    }

    // ---- kitty graphics (disabled on this port) ----

    pub fn enable_kitty_graphics(&mut self) -> Result<()> {
        Ok(())
    }

    pub fn set_kitty_source_forwarding(&mut self, _enabled: bool) -> Result<()> {
        Ok(())
    }

    pub fn kitty_graphics_generation(&self) -> Result<u64> {
        Ok(0)
    }

    pub fn kitty_graphics_may_have_placements(&self) -> Result<bool> {
        Ok(false)
    }

    pub fn kitty_image_fingerprints(&self, image_ids: &[u32]) -> Result<Vec<Option<u64>>> {
        Ok(vec![None; image_ids.len()])
    }

    pub fn kitty_image_placements(&self) -> Result<Vec<KittyImagePlacement>> {
        Ok(Vec::new())
    }

    pub fn kitty_image_placements_with_data_filter<F>(
        &self,
        mut _needs_data: F,
    ) -> Result<Vec<KittyImagePlacement>>
    where
        F: FnMut(KittyImageDescriptor) -> bool,
    {
        Ok(Vec::new())
    }

    // ---- grid reading helpers ----

    /// Line for a screen coordinate (row counted from the TOP of the whole
    /// scrollable area: history first, then the viewport).
    fn line_from_screen_row(&self, y: u32) -> Line {
        Line(y as i32 - self.history_rows() as i32)
    }

    fn cell_at_screen(&self, x: u16, y: u32) -> Option<&alacritty_terminal::term::cell::Cell> {
        use alacritty_terminal::grid::Dimensions as _;
        let line = self.line_from_screen_row(y);
        let grid = self.term.grid();
        if line.0 < -(self.history_rows() as i32) || line.0 >= grid.screen_lines() as i32 {
            return None;
        }
        if x as usize >= grid.columns() {
            return None;
        }
        Some(&grid[Point { line, column: Column(x as usize) }])
    }

    fn cell_at_viewport(&self, x: u16, y: u32) -> Option<&alacritty_terminal::term::cell::Cell> {
        use alacritty_terminal::grid::Dimensions as _;
        if y >= self.size.lines as u32 {
            return None;
        }
        let grid = self.term.grid();
        if x as usize >= grid.columns() {
            return None;
        }
        Some(&grid[Point { line: Line(y as i32), column: Column(x as usize) }])
    }

    fn cell_graphemes(cell: &alacritty_terminal::term::cell::Cell) -> Vec<u32> {
        let mut out = Vec::with_capacity(1);
        if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            return out;
        }
        out.push(cell.c as u32);
        if let Some(zw) = cell.zerowidth() {
            out.extend(zw.iter().map(|&c| c as u32));
        }
        out
    }

    fn cell_wide(cell: &alacritty_terminal::term::cell::Cell) -> CellWide {
        if cell.flags.contains(Flags::WIDE_CHAR) {
            CellWide::Wide
        } else if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            CellWide::SpacerTail
        } else {
            CellWide::Narrow
        }
    }

    pub fn screen_cell(&self, x: u16, y: u32) -> Result<(CellWide, Vec<u32>)> {
        let Some(cell) = self.cell_at_screen(x, y) else {
            return err_generic();
        };
        Ok((Self::cell_wide(cell), Self::cell_graphemes(cell)))
    }

    /// Visit every cell of one screen row without allocating owned grapheme
    /// vectors (the borrowed slice is only valid during the callback).
    pub fn for_each_screen_row_cell(
        &self,
        row: u32,
        mut visit: impl FnMut(CellWide, &[u32]),
    ) -> Result<()> {
        let cols = self.size.cols as u32;
        for x in 0..cols {
            let Some(cell) = self.cell_at_screen(x as u16, row) else {
                visit(CellWide::Narrow, &[]);
                continue;
            };
            let wide = Self::cell_wide(cell);
            let graphemes = Self::cell_graphemes(cell);
            visit(wide, &graphemes);
        }
        Ok(())
    }

    fn row_soft_wrapped(&self, y: u32) -> bool {
        let cols = self.size.cols;
        if cols == 0 {
            return false;
        }
        self.cell_at_screen((cols - 1) as u16, y)
            .is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE))
    }

    pub fn screen_text_rows(&self) -> Result<Vec<ScreenTextRow>> {
        self.screen_text_rows_range(0, usize::MAX)
    }

    pub fn screen_text_rows_range(
        &self,
        start_row: usize,
        end_row_exclusive: usize,
    ) -> Result<Vec<ScreenTextRow>> {
        let total = self.total_rows()?;
        let start_row = start_row.min(total);
        let end_row_exclusive = end_row_exclusive.min(total).max(start_row);
        let cols = self.size.cols as u32;
        let mut rows = Vec::with_capacity(end_row_exclusive - start_row);
        for y in start_row..end_row_exclusive {
            let y = y as u32;
            let soft_wrapped = self.row_soft_wrapped(y);
            let wrap_continuation = y > 0 && self.row_soft_wrapped(y - 1);
            let mut cells = Vec::with_capacity(cols as usize);
            for x in 0..cols {
                let cell = self.cell_at_screen(x as u16, y);
                let (wide, graphemes) = match cell {
                    Some(cell) => (Self::cell_wide(cell), Self::cell_graphemes(cell)),
                    None => (CellWide::Narrow, Vec::new()),
                };
                cells.push(ScreenTextCell { wide, graphemes });
            }
            rows.push(ScreenTextRow { cells, soft_wrapped, wrap_continuation });
        }
        Ok(rows)
    }

    // ---- links ----

    pub fn viewport_hyperlink_uri(&self, x: u16, y: u32) -> Result<Option<String>> {
        Ok(self
            .cell_at_viewport(x, y)
            .and_then(|cell| cell.hyperlink())
            .map(|link| link.uri().to_owned()))
    }

    pub fn viewport_link_target(&self, x: u16, y: u32) -> Result<Option<LinkTarget>> {
        if let Some(uri) = self.viewport_hyperlink_uri(x, y)? {
            return Ok(Some(LinkTarget::Uri(uri)));
        }
        let Some(clicked) = self.cell_at_viewport(x, y) else {
            return Ok(None);
        };
        // Skip wide-char tails.
        let mut cx = x;
        if clicked.flags.contains(Flags::WIDE_CHAR_SPACER) {
            cx = cx.saturating_sub(1);
        }
        let Some(clicked) = self.cell_at_viewport(cx, y) else {
            return Ok(None);
        };
        let graphemes = Self::cell_graphemes(clicked);
        if graphemes
            .first()
            .copied()
            .and_then(char::from_u32)
            .is_none_or(char::is_whitespace)
        {
            return Ok(None);
        }
        // Bounded word scan: expand whitespace-delimited run around the click.
        const MAX_TOKEN: usize = 8192;
        let cols = self.size.cols as u16;
        let is_boundary = |cell: &alacritty_terminal::term::cell::Cell| {
            cell.c.is_whitespace() || cell.flags.contains(Flags::WIDE_CHAR_SPACER)
        };
        let mut start = cx;
        while start > 0
            && self
                .cell_at_viewport(start - 1, y)
                .is_some_and(|c| !is_boundary(c))
        {
            start -= 1;
            if (cx - start) as usize > MAX_TOKEN {
                break;
            }
        }
        let mut end = cx;
        while end + 1 < cols
            && self.cell_at_viewport(end + 1, y).is_some_and(|c| !is_boundary(c))
        {
            end += 1;
            if (end - start) as usize > MAX_TOKEN {
                break;
            }
        }
        let mut text = String::new();
        let mut clicked_byte = 0usize;
        for col in start..=end {
            let Some(cell) = self.cell_at_viewport(col, y) else { continue };
            if col == cx {
                clicked_byte = text.len();
            }
            for g in Self::cell_graphemes(cell) {
                if let Some(c) = char::from_u32(g) {
                    text.push(c);
                }
            }
        }
        if text.is_empty() {
            return Ok(None);
        }
        Ok(Some(LinkTarget::Text { text, clicked_byte }))
    }

    pub fn viewport_link_regions(
        &self,
        x: u16,
        y: u32,
        resolve: fn(&str, usize) -> Option<std::ops::Range<usize>>,
    ) -> Result<Vec<LinkRegion>> {
        let cols = self.cols()?;
        let rows = self.rows()?;
        if x >= cols || y >= u32::from(rows) {
            return Ok(Vec::new());
        }
        let Some(LinkTarget::Text { text, clicked_byte }) = self.viewport_link_target(x, y)? else {
            return Ok(Vec::new());
        };
        let Some(range) = resolve(&text, clicked_byte) else {
            return Ok(Vec::new());
        };
        // Map byte range back to display columns.
        let mut regions = Vec::new();
        let mut byte_cursor = 0usize;
        let mut start_col: Option<u16> = None;
        let mut end_col: u16 = 0;
        for col in 0..cols {
            let Some(cell) = self.cell_at_viewport(col, y) else { continue };
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            let len = Self::cell_graphemes(cell)
                .into_iter()
                .filter_map(char::from_u32)
                .map(|c| c.len_utf8())
                .sum::<usize>();
            let cell_range = byte_cursor..byte_cursor + len;
            if cell_range.end > range.start && cell_range.start < range.end {
                if start_col.is_none() {
                    start_col = Some(col);
                }
                end_col = col;
            }
            byte_cursor += len;
            if byte_cursor >= range.end {
                break;
            }
        }
        if let Some(start_col) = start_col {
            regions.push(LinkRegion { row: y as u16, start_col, end_col });
        }
        Ok(regions)
    }

    // ---- selection reading (ANSI / plain text) ----

    fn read_region(
        &self,
        start: (u16, u32),
        end: (u16, u32),
        rectangle: bool,
        viewport_coords: bool,
        ansi: bool,
        unwrap: bool,
        trim: bool,
    ) -> Result<String> {
        let cols = self.size.cols as u32;
        let history = self.history_rows() as u32;
        let total = history + self.size.lines as u32;
        let max_y = if viewport_coords { self.size.lines as u32 } else { total };
        let (sy, ey) = (start.1.min(max_y.saturating_sub(1)), end.1.min(max_y.saturating_sub(1)));
        if ey < sy {
            return Ok(String::new());
        }
        let cell = |x: u16, y: u32| {
            if viewport_coords {
                self.cell_at_viewport(x, y)
            } else {
                self.cell_at_screen(x, y)
            }
        };
        let mut out = String::new();
        let mut last_style: Option<CellStyle> = None;
        for y in sy..=ey {
            let first_col = if rectangle || y == sy { start.0 as u32 } else { 0 };
            let last_col = if rectangle || y == ey { end.0 as u32 } else { cols.saturating_sub(1) };
            let mut line = String::new();
            for x in first_col..=last_col.min(cols.saturating_sub(1)) {
                let Some(cell) = cell(x as u16, y) else { continue };
                if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    continue;
                }
                if ansi {
                    let style = self.cell_style(cell);
                    if last_style.as_ref() != Some(&style) {
                        emit_style_reset(&mut line);
                        emit_style(&mut line, &style);
                        last_style = Some(style);
                    }
                }
                line.push(cell.c);
                if let Some(zw) = cell.zerowidth() {
                    for &c in zw {
                        line.push(c);
                    }
                }
            }
            if trim {
                let trimmed = line.trim_end();
                out.push_str(trimmed);
            } else {
                out.push_str(&line);
            }
            let soft = self.row_soft_wrapped_screen(y, viewport_coords);
            if !(unwrap && soft) && y != ey {
                out.push('\n');
            }
            if ansi {
                // Reset styling per line so the next line starts clean.
                emit_style_reset(&mut out);
                last_style = None;
            }
        }
        Ok(out)
    }

    /// Soft-wrap flag using the same coordinate space as the caller.
    fn row_soft_wrapped_screen(&self, y: u32, viewport_coords: bool) -> bool {
        let cols = self.size.cols;
        if cols == 0 {
            return false;
        }
        let cell = if viewport_coords {
            self.cell_at_viewport((cols - 1) as u16, y)
        } else {
            self.cell_at_screen((cols - 1) as u16, y)
        };
        cell.is_some_and(|c| c.flags.contains(Flags::WRAPLINE))
    }

    fn cell_style(&self, cell: &alacritty_terminal::term::cell::Cell) -> CellStyle {
        let mut style = CellStyle {
            fg_color: color_to_cell_color(cell.fg),
            bg_color: color_to_cell_color(cell.bg),
            underline_color: None,
            bold: cell.flags.contains(Flags::BOLD),
            italic: cell.flags.contains(Flags::ITALIC),
            faint: cell.flags.contains(Flags::DIM),
            blink: false,
            inverse: cell.flags.contains(Flags::INVERSE),
            invisible: cell.flags.contains(Flags::HIDDEN),
            strikethrough: cell.flags.contains(Flags::STRIKEOUT),
            overline: false,
            underline: 0,
            underlined: cell.flags.contains(Flags::UNDERLINE),
        };
        if style.underlined {
            style.underline = 1;
        }
        if let Some(link) = cell.hyperlink() {
            style.underline = 1;
            style.underlined = true;
            let _ = link;
        }
        style
    }

    pub fn read_ansi_viewport(
        &self,
        start: (u16, u32),
        end: (u16, u32),
        rectangle: bool,
    ) -> Result<String> {
        self.read_region(start, end, rectangle, true, true, false, true)
    }

    pub fn read_text_screen(
        &self,
        start: (u16, u32),
        end: (u16, u32),
        rectangle: bool,
    ) -> Result<String> {
        self.read_region(start, end, rectangle, false, false, true, true)
    }

    pub fn read_ansi_screen(
        &self,
        start: (u16, u32),
        end: (u16, u32),
        rectangle: bool,
        unwrap: bool,
    ) -> Result<String> {
        self.read_region(start, end, rectangle, false, true, unwrap, true)
    }

    /// Plain reading of the whole viewport (used by herdr's copy mode).
    pub fn read_viewport_plain(&self) -> Result<String> {
        let rows = self.size.lines as u32;
        self.read_region((0, 0), (self.size.cols as u16, rows.saturating_sub(1)), false, true, false, true, false)
    }
}

fn emit_style_reset(out: &mut String) {
    out.push_str("\x1b[0m");
}

fn emit_style(out: &mut String, style: &CellStyle) {
    let mut params: Vec<String> = Vec::with_capacity(4);
    if style.bold {
        params.push("1".into());
    }
    if style.faint {
        params.push("2".into());
    }
    if style.italic {
        params.push("3".into());
    }
    if style.underlined {
        params.push("4".into());
    }
    if style.blink {
        params.push("5".into());
    }
    if style.inverse {
        params.push("7".into());
    }
    if style.invisible {
        params.push("8".into());
    }
    if style.strikethrough {
        params.push("9".into());
    }
    if let Some(fg) = style.fg_color {
        push_color(&mut params, fg, false);
    }
    if let Some(bg) = style.bg_color {
        push_color(&mut params, bg, true);
    }
    if !params.is_empty() {
        out.push_str("\x1b[");
        out.push_str(&params.join(";"));
        out.push('m');
    }
}

fn push_color(params: &mut Vec<String>, color: CellColor, background: bool) {
    match color {
        CellColor::Palette(idx) if idx < 8 => {
            params.push((if background { 40 } else { 30 } + idx as u32).to_string());
        }
        CellColor::Palette(idx) if idx < 16 => {
            params.push((if background { 100 } else { 90 } + (idx - 8) as u32).to_string());
        }
        CellColor::Palette(idx) => {
            params.push(format!("{};5;{}", if background { 48 } else { 38 }, idx));
        }
        CellColor::Rgb(rgb) => {
            params.push(format!(
                "{};2;{};{};{}",
                if background { 48 } else { 38 },
                rgb.r,
                rgb.g,
                rgb.b
            ));
        }
    }
}

/// Maps an alacritty cell color to herdr's CellColor. Theme-default colors
/// (Foreground/Background/Cursor) map to None — matches the FFI-era style
/// where default-colored cells reported no explicit color.
fn color_to_cell_color(color: AColor) -> Option<CellColor> {
    use alacritty_terminal::vte::ansi::NamedColor as NC;
    match color {
        AColor::Named(NC::Black | NC::Red | NC::Green | NC::Blue | NC::Yellow | NC::Magenta | NC::Cyan | NC::White)
        | AColor::Named(NC::DimBlack | NC::DimRed | NC::DimGreen | NC::DimBlue | NC::DimYellow | NC::DimMagenta | NC::DimCyan | NC::DimWhite) => {
            Some(CellColor::Palette(color_index(color)))
        }
        AColor::Named(NC::BrightBlack | NC::BrightRed | NC::BrightGreen | NC::BrightBlue | NC::BrightYellow | NC::BrightMagenta | NC::BrightCyan | NC::BrightWhite) => {
            Some(CellColor::Palette(color_index(color) + 8))
        }
        AColor::Named(NC::Foreground | NC::Background | NC::Cursor | NC::BrightForeground | NC::DimForeground) => None,
        AColor::Indexed(idx) => Some(CellColor::Palette(idx)),
        AColor::Spec(rgb) => Some(CellColor::Rgb(RgbColor { r: rgb.r, g: rgb.g, b: rgb.b })),
    }
}

/// Resolve a CellColor through the snapshot palette into display RGB.
fn resolve_color(color: CellColor, palette: &[RgbColor; 256]) -> Option<RgbColor> {
    match color {
        CellColor::Palette(idx) => palette.get(idx as usize).copied(),
        CellColor::Rgb(rgb) => Some(rgb),
    }
}

fn color_index(color: AColor) -> u8 {    use alacritty_terminal::vte::ansi::NamedColor as NC;
    match color {
        AColor::Named(NC::Black | NC::BrightBlack | NC::DimBlack) => 0,
        AColor::Named(NC::Red | NC::BrightRed | NC::DimRed) => 1,
        AColor::Named(NC::Green | NC::BrightGreen | NC::DimGreen) => 2,
        AColor::Named(NC::Yellow | NC::BrightYellow | NC::DimYellow) => 3,
        AColor::Named(NC::Blue | NC::BrightBlue | NC::DimBlue) => 4,
        AColor::Named(NC::Magenta | NC::BrightMagenta | NC::DimMagenta) => 5,
        AColor::Named(NC::Cyan | NC::BrightCyan | NC::DimCyan) => 6,
        _ => 7,
    }
}

impl From<alacritty_terminal::vte::ansi::Rgb> for RgbColor {
    fn from(rgb: alacritty_terminal::vte::ansi::Rgb) -> Self {
        RgbColor { r: rgb.r, g: rgb.g, b: rgb.b }
    }
}

// ============================================================
// Free functions
// ============================================================

pub fn unicode_codepoint_width(codepoint: u32) -> u8 {
    palette::unicode_codepoint_width(codepoint)
}

pub fn unicode_grapheme_width(codepoints: &[u32]) -> (usize, u8) {
    palette::unicode_grapheme_width(codepoints)
}

pub fn encode_focus(event: FocusEvent) -> Result<Vec<u8>> {
    Ok(match event {
        FocusEvent::Gained => b"\x1b[I".to_vec(),
        FocusEvent::Lost => b"\x1b[O".to_vec(),
    })
}

pub fn default_palette() -> [RgbColor; 256] {
    xterm256_default()
}

// ============================================================
// RenderState (snapshot taken from the Term)
// ============================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellSnapshot {
    pub grapheme: String,
    pub wide: CellWide,
    pub style: CellStyle,
    pub has_hyperlink: bool,
    /// Colors resolved through the snapshot palette (FFI-era contract:
    /// fg_color/bg_color return display RGB, not palette indices).
    pub palette_fg: Option<RgbColor>,
    pub palette_bg: Option<RgbColor>,
    /// Raw (unresolved) content background, used for inverse handling.
    pub content_bg: Option<CellColor>,
}

#[derive(Debug, Clone)]
pub struct RowSnapshot {
    pub cells: Vec<CellSnapshot>,
}

pub struct RenderState {
    snapshot: Vec<RowSnapshot>,
    cursor: RenderCursor,
    colors: RenderColors,
    palette: [RgbColor; 256],
    cols: u16,
    rows: u16,
    dirty: Dirty,
    dirty_rows: Vec<bool>,
}

impl Default for RenderState {
    fn default() -> Self {
        Self::new().unwrap_or_else(|_| Self {
            snapshot: Vec::new(),
            cursor: RenderCursor {
                viewport: None,
                visible: true,
                blinking: false,
                visual_style: CursorVisualStyle::Block,
            },
            colors: RenderColors {
                background: RgbColor::default(),
                foreground: RgbColor { r: 0xe5, g: 0xe5, b: 0xe5 },
                palette: xterm256_default(),
            },
            palette: xterm256_default(),
            cols: 80,
            rows: 24,
            dirty: Dirty::Full,
            dirty_rows: Vec::new(),
        })
    }
}

impl RenderState {
    pub fn new() -> Result<Self> {
        Ok(Self {
            snapshot: Vec::new(),
            cursor: RenderCursor {
                viewport: None,
                visible: true,
                blinking: false,
                visual_style: CursorVisualStyle::Block,
            },
            colors: RenderColors {
                background: RgbColor::default(),
                foreground: RgbColor { r: 0xe5, g: 0xe5, b: 0xe5 },
                palette: xterm256_default(),
            },
            palette: xterm256_default(),
            cols: 80,
            rows: 24,
            dirty: Dirty::Full,
            dirty_rows: Vec::new(),
        })
    }

    /// Take a snapshot of the terminal's renderable content.
    pub fn update(&mut self, terminal: &Terminal) -> Result<()> {
        use alacritty_terminal::grid::Dimensions as _;
        let grid = terminal.term.grid();
        self.cols = grid.columns() as u16;
        self.rows = grid.screen_lines() as u16;

        // Cursor.
        let cursor_point = grid.cursor.point;
        let wide_tail = cursor_point.line.0 >= 0
            && (cursor_point.line.0 as usize) < grid.screen_lines()
            && cursor_point.column.0 < grid.columns()
            && grid[Point { line: cursor_point.line, column: cursor_point.column }]
                .flags
                .contains(Flags::WIDE_CHAR_SPACER);
        self.cursor = RenderCursor {
            viewport: Some(CursorViewport {
                x: cursor_point.column.0 as u16,
                y: cursor_point.line.0.max(0) as u16,
                wide_tail,
            }),
            visible: terminal.term.mode().contains(TermMode::SHOW_CURSOR),
            blinking: terminal.term.cursor_style().blinking,
            visual_style: map_cursor_style(terminal.term.cursor_style().shape),
        };

        // Colors: default palette + any OSC 4/10/11 overrides.
        let mut palette = terminal.default_palette().unwrap_or_else(|_| xterm256_default());
        let colors_map = terminal.term.colors();
        for idx in 0..256usize {
            if let Some(rgb) = colors_map[idx] {
                palette[idx] = RgbColor { r: rgb.r, g: rgb.g, b: rgb.b };
            }
        }
        let foreground = colors_map[alacritty_terminal::vte::ansi::NamedColor::Foreground]
            .map(|rgb| RgbColor { r: rgb.r, g: rgb.g, b: rgb.b })
            .unwrap_or(RgbColor { r: 0xe5, g: 0xe5, b: 0xe5 });
        let background = colors_map[alacritty_terminal::vte::ansi::NamedColor::Background]
            .map(|rgb| RgbColor { r: rgb.r, g: rgb.g, b: rgb.b })
            .unwrap_or(RgbColor::default());
        self.palette = palette;
        self.colors = RenderColors { background, foreground, palette };

        self.dirty = Dirty::Full;

        // Snapshot the viewport rows in display order.
        let cols = grid.columns();
        let mut rows_out: Vec<RowSnapshot> = Vec::with_capacity(self.rows as usize);
        let mut current: Vec<CellSnapshot> = Vec::with_capacity(cols);
        for indexed in grid.display_iter() {
            let cell = indexed.cell;
            let grapheme = if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                String::new()
            } else {
                let mut s = String::new();
                s.push(cell.c);
                if let Some(zw) = cell.zerowidth() {
                    for &c in zw {
                        s.push(c);
                    }
                }
                s
            };
            let style = terminal_style(cell);
            let fg = color_to_cell_color(cell.fg).and_then(|c| resolve_color(c, &palette));
            let bg = color_to_cell_color(cell.bg).and_then(|c| resolve_color(c, &palette));
            let content = if cell.c == ' ' && cell.zerowidth().is_none() {
                None
            } else {
                color_to_cell_color(cell.bg)
            };
            current.push(CellSnapshot {
                grapheme,
                wide: Terminal::cell_wide(cell),
                style,
                has_hyperlink: cell.hyperlink().is_some(),
                palette_fg: fg,
                palette_bg: bg,
                content_bg: content,
            });
            if current.len() >= cols {
                rows_out.push(RowSnapshot { cells: std::mem::replace(
                    &mut current,
                    Vec::with_capacity(cols),
                ) });
            }
        }
        if !current.is_empty() {
            rows_out.push(RowSnapshot { cells: current });
        }
        self.snapshot = rows_out;
        self.dirty_rows = vec![true; self.snapshot.len()];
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
        self.dirty = Dirty::Clean;
        self.dirty_rows.iter_mut().for_each(|d| *d = false);
        Ok(())
    }
    pub fn cursor(&self) -> Result<RenderCursor> {
        Ok(self.cursor)
    }
    pub fn colors(&self) -> Result<RenderColors> {
        Ok(self.colors)
    }
    pub fn default_palette(&self) -> Result<[RgbColor; 256]> {
        Ok(self.palette)
    }

    pub fn populate_row_iterator<'a>(
        &'a mut self,
        _iterator: &'a mut RowIterator,
    ) -> Result<RowIter<'a>> {
        Ok(RowIter { state: self, row_idx: 0 })
    }

    fn line(&self, idx: usize) -> Option<&RowSnapshot> {
        self.snapshot.get(idx)
    }
}

fn map_cursor_style(shape: alacritty_terminal::vte::ansi::CursorShape) -> CursorVisualStyle {
    use alacritty_terminal::vte::ansi::CursorShape;
    match shape {
        CursorShape::Block => CursorVisualStyle::Block,
        CursorShape::Underline => CursorVisualStyle::Underline,
        CursorShape::Beam => CursorVisualStyle::Bar,
        CursorShape::HollowBlock => CursorVisualStyle::BlockHollow,
        CursorShape::Hidden => CursorVisualStyle::Bar,
    }
}

fn terminal_style(cell: &alacritty_terminal::term::cell::Cell) -> CellStyle {
    let mut style = CellStyle {
        fg_color: color_to_cell_color(cell.fg),
        bg_color: color_to_cell_color(cell.bg),
        underline_color: None,
        bold: cell.flags.contains(Flags::BOLD),
        italic: cell.flags.contains(Flags::ITALIC),
        faint: cell.flags.contains(Flags::DIM),
        blink: false,
        inverse: cell.flags.contains(Flags::INVERSE),
        invisible: cell.flags.contains(Flags::HIDDEN),
        strikethrough: cell.flags.contains(Flags::STRIKEOUT),
        overline: false,
        underline: 0,
        underlined: cell.flags.contains(Flags::UNDERLINE),
    };
    if style.underlined {
        style.underline = 1;
    }
    if cell.hyperlink().is_some() {
        style.underline = 1;
        style.underlined = true;
    }
    style
}

// ============================================================
// Row iteration over the snapshot
// ============================================================

/// Stateless handle kept by herdr across frames; all position lives in
/// `RowIter` after `populate_row_iterator`.
pub struct RowIterator {}

impl Default for RowIterator {
    fn default() -> Self {
        Self::new().unwrap_or(Self {})
    }
}

impl RowIterator {
    pub fn new() -> Result<Self> {
        Ok(Self {})
    }
}

pub struct RowIter<'a> {
    state: &'a mut RenderState,
    row_idx: usize,
}

impl RowIter<'_> {
    /// Advances a row cursor; rows are read in place, so this is not an Iterator.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> bool {
        if self.row_idx < self.state.rows as usize {
            self.row_idx += 1;
            true
        } else {
            false
        }
    }

    pub fn next_dirty(&mut self) -> Option<u16> {
        while self.row_idx < self.state.rows as usize {
            let idx = self.row_idx;
            self.row_idx += 1;
            if self.state.dirty_rows.get(idx).copied().unwrap_or(true) {
                return Some(idx as u16);
            }
        }
        None
    }

    pub fn dirty(&self) -> Result<bool> {
        Ok(self.state.dirty_rows.get(self.row_idx.saturating_sub(1)).copied().unwrap_or(false))
    }

    pub fn clear_dirty(&mut self) -> Result<()> {
        self.set_dirty(false)
    }

    pub fn set_dirty(&mut self, dirty: bool) -> Result<()> {
        let idx = self.row_idx.saturating_sub(1);
        if let Some(slot) = self.state.dirty_rows.get_mut(idx) {
            *slot = dirty;
        }
        Ok(())
    }

    /// herdr falls back when the render state carries its own selection; we
    /// never set one (herdr renders selection from its own state).
    pub fn selection(&self) -> Result<Option<RowSelection>> {
        Ok(None)
    }

    pub fn populate_cells<'b>(&'b mut self, cells: &'b mut RowCells) -> Result<RowCellIter<'b>> {
        cells.populate_from(self.state, self.row_idx.saturating_sub(1));
        Ok(RowCellIter { cells })
    }
}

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

    fn populate_from(&mut self, state: &RenderState, row_idx: usize) {
        self.snapshot = state
            .line(row_idx)
            .map(|row| row.cells.clone())
            .unwrap_or_default();
        self.row_idx = row_idx;
        self.cell_idx = 0;
    }
}

/// Cell iterator over one snapshot row (FFI-era name kept).
pub struct RowCellIter<'a> {
    cells: &'a mut RowCells,
}

impl RowCellIter<'_> {
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> bool {
        if self.cells.cell_idx < self.cells.snapshot.len() {
            self.cells.cell_idx += 1;
            true
        } else {
            false
        }
    }

    pub fn select(&mut self, x: u16) -> Result<()> {
        self.cells.cell_idx = x as usize + 1;
        Ok(())
    }

    fn current(&self) -> Option<&CellSnapshot> {
        self.cells.snapshot.get(self.cells.cell_idx.saturating_sub(1))
    }

    /// Whether the current cell was never written: no text, default style,
    /// narrow, no hyperlink. Replaces the style + text lookups for the blank
    /// cells that fill most wide panes.
    pub fn is_default_blank(&self) -> Result<bool> {
        Ok(self.current().is_none_or(|cell| {
            cell.grapheme.is_empty()
                || (cell.grapheme == " " && cell.style.is_default() && cell.wide == CellWide::Narrow)
        }))
    }

    pub fn basic_data(&self) -> Result<CellBasicData> {
        match self.current() {
            Some(cell) => Ok(CellBasicData {
                wide: cell.wide,
                has_hyperlink: cell.has_hyperlink,
                has_styling: !cell.style.is_default(),
                style: cell.style,
            }),
            None => Ok(CellBasicData::default()),
        }
    }

    pub fn wide(&self) -> Result<CellWide> {
        Ok(self.current().map(|c| c.wide).unwrap_or(CellWide::Narrow))
    }

    pub fn has_hyperlink(&self) -> Result<bool> {
        Ok(self.current().is_some_and(|c| c.has_hyperlink))
    }

    pub fn style(&self) -> Result<CellStyle> {
        Ok(self.current().map(|c| c.style).unwrap_or_default())
    }

    pub fn fg_color(&self) -> Result<Option<RgbColor>> {
        Ok(self.current().and_then(|c| c.palette_fg))
    }

    pub fn bg_color(&self) -> Result<Option<RgbColor>> {
        Ok(self.current().and_then(|c| c.palette_bg))
    }

    pub fn content_bg_color(&self) -> Result<Option<CellColor>> {
        Ok(self.current().and_then(|c| c.content_bg))
    }

    pub fn grapheme_text(&self) -> Result<String> {
        Ok(self.current().map(|c| c.grapheme.clone()).unwrap_or_default())
    }

    /// Fills `bytes` with the grapheme's UTF-8 and mirrors it decoded into
    /// `text` (the FFI era used the scratch to avoid a second allocation).
    pub fn grapheme_text_into(&self, bytes: &mut Vec<u8>, text: &mut String) -> Result<()> {
        bytes.clear();
        text.clear();
        if let Some(cell) = self.current() {
            bytes.extend_from_slice(cell.grapheme.as_bytes());
            *text = String::from_utf8_lossy(bytes).into_owned();
        }
        Ok(())
    }
}
