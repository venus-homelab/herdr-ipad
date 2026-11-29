//! Compatibility shim for the FFI-era `crate::ghostty::ffi` surface herdr
//! already consumes (pane/input.rs). Pure-Rust: these were bindgen-generated
//! C enums before the alacritty_terminal rewrite; now they are plain integer
//! aliases with the same constant names. Values are internal to this crate —
//! herdr only constructs them and hands them back to the encoders here.

pub type GhosttyKey = u32;
pub type GhosttyKeyAction = u8;
pub type GhosttyMouseAction = u8;
pub type GhosttyMouseButton = u8;
pub type GhosttyMouseFormat = u8;

// Key actions
pub const GhosttyKeyAction_GHOSTTY_KEY_ACTION_PRESS: GhosttyKeyAction = 0;
pub const GhosttyKeyAction_GHOSTTY_KEY_ACTION_RELEASE: GhosttyKeyAction = 1;
pub const GhosttyKeyAction_GHOSTTY_KEY_ACTION_REPEAT: GhosttyKeyAction = 2;

// Mouse actions
pub const GhosttyMouseAction_GHOSTTY_MOUSE_ACTION_PRESS: GhosttyMouseAction = 0;
pub const GhosttyMouseAction_GHOSTTY_MOUSE_ACTION_RELEASE: GhosttyMouseAction = 1;
pub const GhosttyMouseAction_GHOSTTY_MOUSE_ACTION_MOTION: GhosttyMouseAction = 2;

// Mouse buttons (FOUR..SEVEN are the wheel directions, xterm convention)
pub const GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_LEFT: GhosttyMouseButton = 0;
pub const GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_RIGHT: GhosttyMouseButton = 1;
pub const GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_MIDDLE: GhosttyMouseButton = 2;
pub const GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_FOUR: GhosttyMouseButton = 3;
pub const GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_FIVE: GhosttyMouseButton = 4;
pub const GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_SIX: GhosttyMouseButton = 5;
pub const GhosttyMouseButton_GHOSTTY_MOUSE_BUTTON_SEVEN: GhosttyMouseButton = 6;

// Mouse encoding formats
pub const GhosttyMouseFormat_GHOSTTY_MOUSE_FORMAT_SGR: GhosttyMouseFormat = 0;
pub const GhosttyMouseFormat_GHOSTTY_MOUSE_FORMAT_SGR_PIXELS: GhosttyMouseFormat = 1;

// Physical keys. Grouped so the encoders can match on ranges where useful.
pub const GhosttyKey_GHOSTTY_KEY_UNIDENTIFIED: GhosttyKey = 0;
pub const GhosttyKey_GHOSTTY_KEY_A: GhosttyKey = 1;
pub const GhosttyKey_GHOSTTY_KEY_B: GhosttyKey = 2;
pub const GhosttyKey_GHOSTTY_KEY_C: GhosttyKey = 3;
pub const GhosttyKey_GHOSTTY_KEY_D: GhosttyKey = 4;
pub const GhosttyKey_GHOSTTY_KEY_E: GhosttyKey = 5;
pub const GhosttyKey_GHOSTTY_KEY_F: GhosttyKey = 6;
pub const GhosttyKey_GHOSTTY_KEY_G: GhosttyKey = 7;
pub const GhosttyKey_GHOSTTY_KEY_H: GhosttyKey = 8;
pub const GhosttyKey_GHOSTTY_KEY_I: GhosttyKey = 9;
pub const GhosttyKey_GHOSTTY_KEY_J: GhosttyKey = 10;
pub const GhosttyKey_GHOSTTY_KEY_K: GhosttyKey = 11;
pub const GhosttyKey_GHOSTTY_KEY_L: GhosttyKey = 12;
pub const GhosttyKey_GHOSTTY_KEY_M: GhosttyKey = 13;
pub const GhosttyKey_GHOSTTY_KEY_N: GhosttyKey = 14;
pub const GhosttyKey_GHOSTTY_KEY_O: GhosttyKey = 15;
pub const GhosttyKey_GHOSTTY_KEY_P: GhosttyKey = 16;
pub const GhosttyKey_GHOSTTY_KEY_Q: GhosttyKey = 17;
pub const GhosttyKey_GHOSTTY_KEY_R: GhosttyKey = 18;
pub const GhosttyKey_GHOSTTY_KEY_S: GhosttyKey = 19;
pub const GhosttyKey_GHOSTTY_KEY_T: GhosttyKey = 20;
pub const GhosttyKey_GHOSTTY_KEY_U: GhosttyKey = 21;
pub const GhosttyKey_GHOSTTY_KEY_V: GhosttyKey = 22;
pub const GhosttyKey_GHOSTTY_KEY_W: GhosttyKey = 23;
pub const GhosttyKey_GHOSTTY_KEY_X: GhosttyKey = 24;
pub const GhosttyKey_GHOSTTY_KEY_Y: GhosttyKey = 25;
pub const GhosttyKey_GHOSTTY_KEY_Z: GhosttyKey = 26;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_0: GhosttyKey = 30;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_1: GhosttyKey = 31;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_2: GhosttyKey = 32;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_3: GhosttyKey = 33;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_4: GhosttyKey = 34;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_5: GhosttyKey = 35;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_6: GhosttyKey = 36;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_7: GhosttyKey = 37;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_8: GhosttyKey = 38;
pub const GhosttyKey_GHOSTTY_KEY_DIGIT_9: GhosttyKey = 39;
pub const GhosttyKey_GHOSTTY_KEY_SHIFT_LEFT: GhosttyKey = 41;
pub const GhosttyKey_GHOSTTY_KEY_SHIFT_RIGHT: GhosttyKey = 42;
pub const GhosttyKey_GHOSTTY_KEY_CONTROL_LEFT: GhosttyKey = 43;
pub const GhosttyKey_GHOSTTY_KEY_CONTROL_RIGHT: GhosttyKey = 44;
pub const GhosttyKey_GHOSTTY_KEY_ALT_LEFT: GhosttyKey = 45;
pub const GhosttyKey_GHOSTTY_KEY_ALT_RIGHT: GhosttyKey = 46;
pub const GhosttyKey_GHOSTTY_KEY_META_LEFT: GhosttyKey = 47;
pub const GhosttyKey_GHOSTTY_KEY_META_RIGHT: GhosttyKey = 48;
pub const GhosttyKey_GHOSTTY_KEY_ARROW_LEFT: GhosttyKey = 50;
pub const GhosttyKey_GHOSTTY_KEY_ARROW_RIGHT: GhosttyKey = 51;
pub const GhosttyKey_GHOSTTY_KEY_ARROW_UP: GhosttyKey = 52;
pub const GhosttyKey_GHOSTTY_KEY_ARROW_DOWN: GhosttyKey = 53;
pub const GhosttyKey_GHOSTTY_KEY_HOME: GhosttyKey = 54;
pub const GhosttyKey_GHOSTTY_KEY_END: GhosttyKey = 55;
pub const GhosttyKey_GHOSTTY_KEY_PAGE_UP: GhosttyKey = 56;
pub const GhosttyKey_GHOSTTY_KEY_PAGE_DOWN: GhosttyKey = 57;
pub const GhosttyKey_GHOSTTY_KEY_INSERT: GhosttyKey = 58;
pub const GhosttyKey_GHOSTTY_KEY_DELETE: GhosttyKey = 59;
pub const GhosttyKey_GHOSTTY_KEY_BACKSPACE: GhosttyKey = 60;
pub const GhosttyKey_GHOSTTY_KEY_TAB: GhosttyKey = 61;
pub const GhosttyKey_GHOSTTY_KEY_ENTER: GhosttyKey = 62;
pub const GhosttyKey_GHOSTTY_KEY_ESCAPE: GhosttyKey = 63;
pub const GhosttyKey_GHOSTTY_KEY_F1: GhosttyKey = 64;
pub const GhosttyKey_GHOSTTY_KEY_F2: GhosttyKey = 65;
pub const GhosttyKey_GHOSTTY_KEY_F3: GhosttyKey = 66;
pub const GhosttyKey_GHOSTTY_KEY_F4: GhosttyKey = 67;
pub const GhosttyKey_GHOSTTY_KEY_F5: GhosttyKey = 68;
pub const GhosttyKey_GHOSTTY_KEY_F6: GhosttyKey = 69;
pub const GhosttyKey_GHOSTTY_KEY_F7: GhosttyKey = 70;
pub const GhosttyKey_GHOSTTY_KEY_F8: GhosttyKey = 71;
pub const GhosttyKey_GHOSTTY_KEY_F9: GhosttyKey = 72;
pub const GhosttyKey_GHOSTTY_KEY_F10: GhosttyKey = 73;
pub const GhosttyKey_GHOSTTY_KEY_F11: GhosttyKey = 74;
pub const GhosttyKey_GHOSTTY_KEY_F12: GhosttyKey = 75;
pub const GhosttyKey_GHOSTTY_KEY_F13: GhosttyKey = 76;
pub const GhosttyKey_GHOSTTY_KEY_F14: GhosttyKey = 77;
pub const GhosttyKey_GHOSTTY_KEY_F15: GhosttyKey = 78;
pub const GhosttyKey_GHOSTTY_KEY_F16: GhosttyKey = 79;
pub const GhosttyKey_GHOSTTY_KEY_F17: GhosttyKey = 80;
pub const GhosttyKey_GHOSTTY_KEY_F18: GhosttyKey = 81;
pub const GhosttyKey_GHOSTTY_KEY_F19: GhosttyKey = 82;
pub const GhosttyKey_GHOSTTY_KEY_F20: GhosttyKey = 83;
pub const GhosttyKey_GHOSTTY_KEY_F21: GhosttyKey = 84;
pub const GhosttyKey_GHOSTTY_KEY_F22: GhosttyKey = 85;
pub const GhosttyKey_GHOSTTY_KEY_F23: GhosttyKey = 86;
pub const GhosttyKey_GHOSTTY_KEY_F24: GhosttyKey = 87;
pub const GhosttyKey_GHOSTTY_KEY_F25: GhosttyKey = 88;
pub const GhosttyKey_GHOSTTY_KEY_SPACE: GhosttyKey = 100;
pub const GhosttyKey_GHOSTTY_KEY_MINUS: GhosttyKey = 101;
pub const GhosttyKey_GHOSTTY_KEY_EQUAL: GhosttyKey = 102;
pub const GhosttyKey_GHOSTTY_KEY_BRACKET_LEFT: GhosttyKey = 103;
pub const GhosttyKey_GHOSTTY_KEY_BRACKET_RIGHT: GhosttyKey = 104;
pub const GhosttyKey_GHOSTTY_KEY_BACKSLASH: GhosttyKey = 105;
pub const GhosttyKey_GHOSTTY_KEY_SEMICOLON: GhosttyKey = 106;
pub const GhosttyKey_GHOSTTY_KEY_QUOTE: GhosttyKey = 107;
pub const GhosttyKey_GHOSTTY_KEY_BACKQUOTE: GhosttyKey = 108;
pub const GhosttyKey_GHOSTTY_KEY_COMMA: GhosttyKey = 109;
pub const GhosttyKey_GHOSTTY_KEY_PERIOD: GhosttyKey = 110;
pub const GhosttyKey_GHOSTTY_KEY_SLASH: GhosttyKey = 111;
pub const GhosttyKey_GHOSTTY_KEY_CAPS_LOCK: GhosttyKey = 120;
pub const GhosttyKey_GHOSTTY_KEY_SCROLL_LOCK: GhosttyKey = 121;
pub const GhosttyKey_GHOSTTY_KEY_NUM_LOCK: GhosttyKey = 122;
pub const GhosttyKey_GHOSTTY_KEY_PRINT_SCREEN: GhosttyKey = 123;
pub const GhosttyKey_GHOSTTY_KEY_PAUSE: GhosttyKey = 124;
pub const GhosttyKey_GHOSTTY_KEY_CONTEXT_MENU: GhosttyKey = 125;
pub const GhosttyKey_GHOSTTY_KEY_NUMPAD_BEGIN: GhosttyKey = 126;
pub const GhosttyKey_GHOSTTY_KEY_MEDIA_PLAY_PAUSE: GhosttyKey = 130;
pub const GhosttyKey_GHOSTTY_KEY_MEDIA_STOP: GhosttyKey = 131;
pub const GhosttyKey_GHOSTTY_KEY_MEDIA_TRACK_NEXT: GhosttyKey = 132;
pub const GhosttyKey_GHOSTTY_KEY_MEDIA_TRACK_PREVIOUS: GhosttyKey = 133;
pub const GhosttyKey_GHOSTTY_KEY_AUDIO_VOLUME_UP: GhosttyKey = 134;
pub const GhosttyKey_GHOSTTY_KEY_AUDIO_VOLUME_DOWN: GhosttyKey = 135;
pub const GhosttyKey_GHOSTTY_KEY_AUDIO_VOLUME_MUTE: GhosttyKey = 136;
