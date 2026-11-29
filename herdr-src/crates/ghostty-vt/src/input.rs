//! Key/mouse event types and encoders. Replaces the zig libghostty
//! KeyEncoder/MouseEncoder: legacy xterm encoding plus a basic kitty
//! keyboard-protocol (CSI u) encoding subset driven by the terminal's
//! mode bits.

use crate::ffi as gffi;
use crate::{Error, Terminal};

/// Snapshot of the terminal state the encoders need. Captured by
/// `set_from_terminal` so the encoder holds no borrow.
#[derive(Debug, Clone, Copy, Default)]
pub struct EncoderModes {
    pub application_cursor: bool,
    pub bracketed_paste: bool,
    pub sgr_mouse: bool,
    pub sgr_pixels: bool,
    pub utf8_mouse: bool,
    pub mouse_click: bool,
    pub mouse_motion: bool,
    pub mouse_drag: bool,
    pub modify_other_keys: bool,
    pub kitty_flags: u8,
}

impl EncoderModes {
    pub fn from_terminal(terminal: &Terminal) -> Self {
        let m = terminal.mode_snapshot();
        let kitty_flags = terminal.kitty_keyboard_flags().unwrap_or(0);
        Self {
            application_cursor: m.app_cursor,
            bracketed_paste: m.bracketed_paste,
            sgr_mouse: m.sgr_mouse,
            sgr_pixels: m.sgr_pixels,
            utf8_mouse: m.utf8_mouse,
            mouse_click: m.mouse_click,
            mouse_motion: m.mouse_motion,
            mouse_drag: m.mouse_drag,
            modify_other_keys: false,
            kitty_flags,
        }
    }
}

// ============================================================
// Keyboard
// ============================================================

#[derive(Debug, Clone, Default)]
pub struct KeyEvent {
    pub(crate) action: gffi::GhosttyKeyAction,
    pub(crate) key: gffi::GhosttyKey,
    pub(crate) mods: u16,
    pub(crate) consumed_mods: u16,
    pub(crate) unshifted_codepoint: u32,
    pub(crate) composing: bool,
    pub(crate) utf8: String,
}

impl KeyEvent {
    pub fn new() -> Result<Self, Error> {
        Ok(Self::default())
    }

    pub fn set_action(&mut self, action: gffi::GhosttyKeyAction) {
        self.action = action;
    }

    pub fn set_key(&mut self, key: gffi::GhosttyKey) {
        self.key = key;
    }

    pub fn set_mods(&mut self, mods: u16) {
        self.mods = mods;
    }

    pub fn set_utf8(&mut self, text: &str) {
        self.utf8 = text.to_owned();
    }

    pub fn set_unshifted_codepoint(&mut self, codepoint: u32) {
        self.unshifted_codepoint = codepoint;
    }

    pub fn set_consumed_mods(&mut self, mods: u16) {
        self.consumed_mods = mods;
    }

    pub fn set_composing(&mut self, composing: bool) {
        self.composing = composing;
    }
}

const MOD_SHIFT: u16 = crate::MOD_SHIFT;
const MOD_ALT: u16 = crate::MOD_ALT;
const MOD_CTRL: u16 = crate::MOD_CTRL;
const MOD_SUPER: u16 = crate::MOD_SUPER;

/// kitty modifier param = 1 + bitfield (shift1 | alt2 | ctrl4 | super8).
fn kitty_mods(mods: u16) -> u16 {
    let mut m = 0u16;
    if mods & MOD_SHIFT != 0 {
        m |= 1;
    }
    if mods & MOD_ALT != 0 {
        m |= 2;
    }
    if mods & MOD_CTRL != 0 {
        m |= 4;
    }
    if mods & MOD_SUPER != 0 {
        m |= 8;
    }
    1 + m
}

/// xterm CSI modifier param (same bit layout).
fn csi_mods(mods: u16) -> u16 {
    kitty_mods(mods)
}

fn ctrl_map_char(c: char) -> Option<u8> {
    let lc = c.to_ascii_lowercase();
    let b = match lc {
        'a'..='z' => lc as u8 - b'a' + 1,
        '@' => 0,
        '[' | '{' => 27,
        '\\' | '|' => 28,
        ']' | '}' => 29,
        '^' | '~' => 30,
        '_' | '/' => 31,
        '?' => 0x7f,
        ' ' => 0,
        _ => return None,
    };
    Some(b)
}

// kitty functional key codes (CSI u encoding).
fn kitty_functional_code(key: gffi::GhosttyKey) -> Option<u32> {
    use gffi::*;
    let code = match key {
        GhosttyKey_GHOSTTY_KEY_ESCAPE => 27,
        GhosttyKey_GHOSTTY_KEY_ENTER => 13,
        GhosttyKey_GHOSTTY_KEY_TAB => 9,
        GhosttyKey_GHOSTTY_KEY_BACKSPACE => 8,
        GhosttyKey_GHOSTTY_KEY_INSERT => 57348,
        GhosttyKey_GHOSTTY_KEY_DELETE => 57349,
        GhosttyKey_GHOSTTY_KEY_ARROW_LEFT => 57350,
        GhosttyKey_GHOSTTY_KEY_ARROW_RIGHT => 57351,
        GhosttyKey_GHOSTTY_KEY_ARROW_UP => 57352,
        GhosttyKey_GHOSTTY_KEY_ARROW_DOWN => 57353,
        GhosttyKey_GHOSTTY_KEY_PAGE_UP => 57354,
        GhosttyKey_GHOSTTY_KEY_PAGE_DOWN => 57355,
        GhosttyKey_GHOSTTY_KEY_HOME => 57356,
        GhosttyKey_GHOSTTY_KEY_END => 57357,
        GhosttyKey_GHOSTTY_KEY_CAPS_LOCK => 57358,
        GhosttyKey_GHOSTTY_KEY_SCROLL_LOCK => 57359,
        GhosttyKey_GHOSTTY_KEY_NUM_LOCK => 57360,
        GhosttyKey_GHOSTTY_KEY_PRINT_SCREEN => 57361,
        GhosttyKey_GHOSTTY_KEY_PAUSE => 57362,
        GhosttyKey_GHOSTTY_KEY_CONTEXT_MENU => 57363,
        GhosttyKey_GHOSTTY_KEY_F1 => 57364,
        GhosttyKey_GHOSTTY_KEY_F2 => 57365,
        GhosttyKey_GHOSTTY_KEY_F3 => 57366,
        GhosttyKey_GHOSTTY_KEY_F4 => 57367,
        GhosttyKey_GHOSTTY_KEY_F5 => 57368,
        GhosttyKey_GHOSTTY_KEY_F6 => 57369,
        GhosttyKey_GHOSTTY_KEY_F7 => 57370,
        GhosttyKey_GHOSTTY_KEY_F8 => 57371,
        GhosttyKey_GHOSTTY_KEY_F9 => 57372,
        GhosttyKey_GHOSTTY_KEY_F10 => 57373,
        GhosttyKey_GHOSTTY_KEY_F11 => 57374,
        GhosttyKey_GHOSTTY_KEY_F12 => 57375,
        GhosttyKey_GHOSTTY_KEY_MEDIA_PLAY_PAUSE
        | GhosttyKey_GHOSTTY_KEY_MEDIA_STOP
        | GhosttyKey_GHOSTTY_KEY_MEDIA_TRACK_NEXT
        | GhosttyKey_GHOSTTY_KEY_MEDIA_TRACK_PREVIOUS
        | GhosttyKey_GHOSTTY_KEY_AUDIO_VOLUME_UP
        | GhosttyKey_GHOSTTY_KEY_AUDIO_VOLUME_DOWN
        | GhosttyKey_GHOSTTY_KEY_AUDIO_VOLUME_MUTE => 57428, // KEYCODE_MEDIA group base
        _ => return None,
    };
    Some(code)
}

/// CSI-u primary code: the unicode codepoint of the key on a US layout.
fn kitty_primary_code(event: &KeyEvent) -> Option<u32> {
    use gffi::*;
    if let Some(code) = kitty_functional_code(event.key) {
        return Some(code);
    }
    if event.key >= GhosttyKey_GHOSTTY_KEY_A && event.key <= GhosttyKey_GHOSTTY_KEY_Z {
        return Some(u32::from(b'a') + (event.key - GhosttyKey_GHOSTTY_KEY_A));
    }
    if event.key >= GhosttyKey_GHOSTTY_KEY_DIGIT_0 && event.key <= GhosttyKey_GHOSTTY_KEY_DIGIT_9 {
        return Some(u32::from(b'0') + (event.key - GhosttyKey_GHOSTTY_KEY_DIGIT_0));
    }
    // Punctuation keys: US layout unshifted codepoints.
    let punct = match event.key {
        GhosttyKey_GHOSTTY_KEY_SPACE => ' ',
        GhosttyKey_GHOSTTY_KEY_MINUS => '-',
        GhosttyKey_GHOSTTY_KEY_EQUAL => '=',
        GhosttyKey_GHOSTTY_KEY_BRACKET_LEFT => '[',
        GhosttyKey_GHOSTTY_KEY_BRACKET_RIGHT => ']',
        GhosttyKey_GHOSTTY_KEY_BACKSLASH => '\\',
        GhosttyKey_GHOSTTY_KEY_SEMICOLON => ';',
        GhosttyKey_GHOSTTY_KEY_QUOTE => '\'',
        GhosttyKey_GHOSTTY_KEY_BACKQUOTE => '`',
        GhosttyKey_GHOSTTY_KEY_COMMA => ',',
        GhosttyKey_GHOSTTY_KEY_PERIOD => '.',
        GhosttyKey_GHOSTTY_KEY_SLASH => '/',
        _ => return None,
    };
    Some(punct as u32)
}

pub struct KeyEncoder {
    modes: EncoderModes,
    #[allow(dead_code)]
    macos_option_as_alt: bool,
}

impl KeyEncoder {
    pub fn new() -> Result<Self, Error> {
        Ok(Self { modes: EncoderModes::default(), macos_option_as_alt: false })
    }

    pub fn set_from_terminal(&mut self, terminal: &Terminal) {
        self.modes = EncoderModes::from_terminal(terminal);
    }

    pub fn set_macos_option_as_alt(&mut self, enabled: bool) {
        self.macos_option_as_alt = enabled;
    }

    pub fn encode(&mut self, event: &KeyEvent) -> Result<Vec<u8>, Error> {
        let kitty = self.modes.kitty_flags != 0;
        if kitty {
            self.encode_kitty(event)
        } else {
            self.encode_legacy(event)
        }
    }

    /// Kitty keyboard protocol (CSI u). Functional subset: primary code +
    /// modifier + event-type + text fields; alternate key fields omitted.
    fn encode_kitty(&mut self, event: &KeyEvent) -> Result<Vec<u8>, Error> {
        use gffi::*;
        if event.composing {
            return Ok(Vec::new());
        }
        let flags = self.modes.kitty_flags;
        let report_events = flags & 0x2 != 0; // REPORT_EVENT_TYPES
        if event.action != GhosttyKeyAction_GHOSTTY_KEY_ACTION_PRESS && !report_events {
            return Ok(Vec::new());
        }
        let Some(code) = kitty_primary_code(event) else {
            return Ok(Vec::new());
        };
        // Plain keys with no modifiers and no release keep legacy encoding
        // even under the protocol (kitty spec: unchanged keys stay legacy).
        if code < 0x20 || (0x20..0x40).contains(&code) || code >= 57344 {
            // functional / C0: always CSI u when disambiguate is on
        } else if event.mods & (MOD_CTRL | MOD_ALT | MOD_SUPER) == 0
            && event.action == GhosttyKeyAction_GHOSTTY_KEY_ACTION_PRESS
            && (flags & 0x8) == 0
        {
            // not "report all keys": plain printable stays legacy
            return self.encode_legacy(event);
        }

        let mut s = format!("\x1b[{}", code);
        // Shifted key field (report_alternate): US shifted layout char.
        let shifted = (event.mods & MOD_SHIFT != 0)
            .then(|| event.utf8.chars().next())
            .flatten()
            .filter(|_| code < 0x80)
            .map(|c| c as u32);
        let mods = kitty_mods(event.mods);
        let event_type = match event.action {
            GhosttyKeyAction_GHOSTTY_KEY_ACTION_RELEASE => Some(3),
            GhosttyKeyAction_GHOSTTY_KEY_ACTION_REPEAT => Some(2),
            _ => None,
        };
        let assoc_text = (flags & 0x10 != 0 && !event.utf8.is_empty())
            .then(|| event.utf8.clone());
        match (shifted, mods != 1 || event_type.is_some(), &assoc_text) {
            _ if assoc_text.is_some() || event_type.is_some() => {
                s.push(';');
                s.push_str(&shifted.map(|c| c.to_string()).unwrap_or_default());
                s.push(';');
                s.push_str(&mods.to_string());
                s.push(';');
                s.push_str(&event_type.map(|t| t.to_string()).unwrap_or_default());
                s.push(';');
                // Text field: base64 if it contains ';' or control chars.
                if let Some(text) = assoc_text {
                    if text.bytes().any(|b| b < 0x20 || b == b';' || b == 0x7f) {
                        use base64::Engine;
                        s.push_str(&base64::engine::general_purpose::STANDARD.encode(text.as_bytes()));
                    } else {
                        s.push_str(&text);
                    }
                }
            }
            (_, true, _) => {
                s.push(';');
                s.push_str(&shifted.map(|c| c.to_string()).unwrap_or_default());
                s.push(';');
                s.push_str(&mods.to_string());
            }
            (_, false, _) => {}
        }
        s.push('u');
        Ok(s.into_bytes())
    }

    /// Legacy xterm encoding.
    fn encode_legacy(&mut self, event: &KeyEvent) -> Result<Vec<u8>, Error> {
        use gffi::*;
        // Legacy protocols carry press only.
        if event.action != GhosttyKeyAction_GHOSTTY_KEY_ACTION_PRESS {
            return Ok(Vec::new());
        }
        if event.composing {
            return Ok(Vec::new());
        }
        let mods = event.mods;
        let alt = mods & MOD_ALT != 0;
        let ctrl = mods & MOD_CTRL != 0;
        let shift = mods & MOD_SHIFT != 0;

        // Text-bearing keys.
        if !event.utf8.is_empty() {
            let mut out = Vec::new();
            let text = event.utf8.clone();
            if ctrl {
                if let Some(c) = text.chars().next() {
                    if let Some(b) = ctrl_map_char(c) {
                        if alt {
                            out.push(0x1b);
                        }
                        out.push(b);
                        return Ok(out);
                    }
                }
            }
            if alt {
                out.push(0x1b);
            }
            out.extend_from_slice(text.as_bytes());
            return Ok(out);
        }

        // Special keys.
        let key = event.key;
        let csi_mod = csi_mods(mods);
        let with_mods = mods & (MOD_SHIFT | MOD_ALT | MOD_CTRL | MOD_SUPER) != 0;
        let seq: Vec<u8> = match key {
            GhosttyKey_GHOSTTY_KEY_ARROW_UP
            | GhosttyKey_GHOSTTY_KEY_ARROW_DOWN
            | GhosttyKey_GHOSTTY_KEY_ARROW_LEFT
            | GhosttyKey_GHOSTTY_KEY_ARROW_RIGHT
            | GhosttyKey_GHOSTTY_KEY_HOME
            | GhosttyKey_GHOSTTY_KEY_END => {
                let (plain_app, plain, final_byte) = match key {
                    GhosttyKey_GHOSTTY_KEY_ARROW_UP => ("\x1bOA", "\x1b[A", b'A'),
                    GhosttyKey_GHOSTTY_KEY_ARROW_DOWN => ("\x1bOB", "\x1b[B", b'B'),
                    GhosttyKey_GHOSTTY_KEY_ARROW_RIGHT => ("\x1bOC", "\x1b[C", b'C'),
                    GhosttyKey_GHOSTTY_KEY_ARROW_LEFT => ("\x1bOD", "\x1b[D", b'D'),
                    GhosttyKey_GHOSTTY_KEY_HOME => ("\x1bOH", "\x1b[H", b'H'),
                    _ => ("\x1bOF", "\x1b[F", b'F'),
                };
                if with_mods {
                    format!("\x1b[1;{}{}", csi_mod, final_byte as char).into_bytes()
                } else if self.modes.application_cursor {
                    plain_app.as_bytes().to_vec()
                } else {
                    plain.as_bytes().to_vec()
                }
            }
            GhosttyKey_GHOSTTY_KEY_PAGE_UP if !with_mods => b"\x1b[5~".to_vec(),
            GhosttyKey_GHOSTTY_KEY_PAGE_DOWN if !with_mods => b"\x1b[6~".to_vec(),
            GhosttyKey_GHOSTTY_KEY_INSERT if !with_mods => b"\x1b[2~".to_vec(),
            GhosttyKey_GHOSTTY_KEY_DELETE if !with_mods => b"\x1b[3~".to_vec(),
            GhosttyKey_GHOSTTY_KEY_PAGE_UP
            | GhosttyKey_GHOSTTY_KEY_PAGE_DOWN
            | GhosttyKey_GHOSTTY_KEY_INSERT
            | GhosttyKey_GHOSTTY_KEY_DELETE => {
                let base = match key {
                    GhosttyKey_GHOSTTY_KEY_PAGE_UP => 5,
                    GhosttyKey_GHOSTTY_KEY_PAGE_DOWN => 6,
                    GhosttyKey_GHOSTTY_KEY_INSERT => 2,
                    _ => 3,
                };
                format!("\x1b[{};{}~", base, csi_mod).into_bytes()
            }
            GhosttyKey_GHOSTTY_KEY_F1
            | GhosttyKey_GHOSTTY_KEY_F2
            | GhosttyKey_GHOSTTY_KEY_F3
            | GhosttyKey_GHOSTTY_KEY_F4 => {
                let f = match key {
                    GhosttyKey_GHOSTTY_KEY_F1 => b'P',
                    GhosttyKey_GHOSTTY_KEY_F2 => b'Q',
                    GhosttyKey_GHOSTTY_KEY_F3 => b'R',
                    _ => b'S',
                };
                if with_mods {
                    format!("\x1b[1;{}{}", csi_mod, f as char).into_bytes()
                } else {
                    // F1-F4 are SS3 in xterm regardless of DECCKM.
                    format!("\x1bO{}", f as char).into_bytes()
                }
            }
            GhosttyKey_GHOSTTY_KEY_TAB => {
                if shift {
                    b"\x1b[Z".to_vec()
                } else {
                    b"\t".to_vec()
                }
            }
            GhosttyKey_GHOSTTY_KEY_BACKSPACE => {
                if alt {
                    b"\x1b\x7f".to_vec()
                } else if ctrl {
                    b"\x08".to_vec()
                } else {
                    b"\x7f".to_vec()
                }
            }
            GhosttyKey_GHOSTTY_KEY_ENTER => {
                if alt {
                    b"\x1b\r".to_vec()
                } else {
                    b"\r".to_vec()
                }
            }
            GhosttyKey_GHOSTTY_KEY_ESCAPE => b"\x1b".to_vec(),
            _ if (GhosttyKey_GHOSTTY_KEY_F5..=GhosttyKey_GHOSTTY_KEY_F20).contains(&key) => {
                let base: u8 = match key {
                    GhosttyKey_GHOSTTY_KEY_F5 => 15,
                    GhosttyKey_GHOSTTY_KEY_F6 => 17,
                    GhosttyKey_GHOSTTY_KEY_F7 => 18,
                    GhosttyKey_GHOSTTY_KEY_F8 => 19,
                    GhosttyKey_GHOSTTY_KEY_F9 => 20,
                    GhosttyKey_GHOSTTY_KEY_F10 => 21,
                    GhosttyKey_GHOSTTY_KEY_F11 => 23,
                    GhosttyKey_GHOSTTY_KEY_F12 => 24,
                    GhosttyKey_GHOSTTY_KEY_F13 => 25,
                    GhosttyKey_GHOSTTY_KEY_F14 => 26,
                    GhosttyKey_GHOSTTY_KEY_F15 => 28,
                    GhosttyKey_GHOSTTY_KEY_F16 => 29,
                    GhosttyKey_GHOSTTY_KEY_F17 => 31,
                    GhosttyKey_GHOSTTY_KEY_F18 => 32,
                    GhosttyKey_GHOSTTY_KEY_F19 => 33,
                    _ => 34,
                };
                if with_mods {
                    format!("\x1b[{};{}~", base, csi_mod).into_bytes()
                } else {
                    format!("\x1b[{}~", base).into_bytes()
                }
            }
            _ => Vec::new(),
        };
        Ok(seq)
    }
}

unsafe impl Send for KeyEncoder {}

// ============================================================
// Mouse
// ============================================================

#[derive(Debug, Clone, Copy, Default)]
pub struct MouseEvent {
    pub(crate) action: gffi::GhosttyMouseAction,
    pub(crate) button: Option<gffi::GhosttyMouseButton>,
    pub(crate) mods: u16,
    pub(crate) x: f32,
    pub(crate) y: f32,
}

impl MouseEvent {
    pub fn new() -> Result<Self, Error> {
        Ok(Self::default())
    }

    pub fn set_action(&mut self, action: gffi::GhosttyMouseAction) {
        self.action = action;
    }

    pub fn set_button(&mut self, button: gffi::GhosttyMouseButton) {
        self.button = Some(button);
    }

    pub fn clear_button(&mut self) {
        self.button = None;
    }

    pub fn set_mods(&mut self, mods: u16) {
        self.mods = mods;
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }
}

pub struct MouseEncoder {
    modes: EncoderModes,
    format: gffi::GhosttyMouseFormat,
    screen_width: u32,
    screen_height: u32,
    cell_width: u32,
    cell_height: u32,
}

impl MouseEncoder {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            modes: EncoderModes::default(),
            format: gffi::GhosttyMouseFormat_GHOSTTY_MOUSE_FORMAT_SGR,
            screen_width: 0,
            screen_height: 0,
            cell_width: 0,
            cell_height: 0,
        })
    }

    pub fn set_from_terminal(&mut self, terminal: &Terminal) {
        self.modes = EncoderModes::from_terminal(terminal);
    }

    pub fn set_size(
        &mut self,
        screen_width: u32,
        screen_height: u32,
        cell_width: u32,
        cell_height: u32,
    ) {
        self.screen_width = screen_width;
        self.screen_height = screen_height;
        self.cell_width = cell_width;
        self.cell_height = cell_height;
    }

    pub fn set_format(&mut self, format: gffi::GhosttyMouseFormat) {
        self.format = format;
    }

    pub fn encode(&mut self, event: &MouseEvent) -> Result<Vec<u8>, Error> {
        use gffi::*;
        if !(self.modes.mouse_click || self.modes.mouse_drag || self.modes.mouse_motion) {
            return Ok(Vec::new());
        }
        // Wheel buttons encode as 64..=67 in SGR.
        let wheel = |b: GhosttyMouseButton| b >= GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_FOUR;
        let button_code = |b: GhosttyMouseButton| -> u8 {
            if wheel(b) {
                64 + (b - GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_FOUR)
            } else {
                b
            }
        };

        let mut b: u8 = match event.action {
            GhosttyMouseAction_GHOSTTY_MOUSE_ACTION_MOTION => {
                match event.button {
                    Some(btn) => button_code(btn) | 32,
                    None => 35, // 3 | 32: motion with no button
                }
            }
            _ => match event.button {
                Some(btn) => button_code(btn),
                None => 3,
            },
        };
        // Modifier bits (xterm): shift 4, alt 8, ctrl 16.
        if event.mods & MOD_SHIFT != 0 {
            b |= 4;
        }
        if event.mods & MOD_ALT != 0 {
            b |= 8;
        }
        if event.mods & MOD_CTRL != 0 {
            b |= 16;
        }

        let pixels = self.format == GhosttyMouseFormat_GHOSTTY_MOUSE_FORMAT_SGR_PIXELS
            && self.cell_width > 0
            && self.cell_height > 0;
        let (col, row) = if pixels {
            let px = (event.x * self.cell_width as f32).round() as i32;
            let py = (event.y * self.cell_height as f32).round() as i32;
            let px = px.clamp(0, self.screen_width.saturating_sub(1) as i32);
            let py = py.clamp(0, self.screen_height.saturating_sub(1) as i32);
            (px + 1, py + 1)
        } else {
            (event.x as i32 + 1, event.y as i32 + 1)
        };

        // SGR mouse: CSI < b ; col ; row M/m. Release uses 'm'.
        let suffix = if event.action == GhosttyMouseAction_GHOSTTY_MOUSE_ACTION_RELEASE {
            'm'
        } else {
            'M'
        };
        Ok(format!("\x1b[<{};{};{}{}", b, col, row, suffix).into_bytes())
    }
}

unsafe impl Send for MouseEncoder {}
