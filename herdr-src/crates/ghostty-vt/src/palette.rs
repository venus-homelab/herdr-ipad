//! xterm-256 default palette + codepoint width helpers (replaces the
//! zig-implemented ghostty_color_palette_default and
//! ghostty_unicode_codepoint_width).

use crate::RgbColor;

/// Standard xterm 256-color palette (16 ANSI + 6x6x6 cube + grayscale).
pub fn xterm256_default() -> [RgbColor; 256] {
    let mut palette = [RgbColor { r: 0, g: 0, b: 0 }; 256];
    // Base 16: the classic VGA colors.
    const BASE16: [(u8, u8, u8); 16] = [
        (0x00, 0x00, 0x00),
        (0xcd, 0x00, 0x00),
        (0x00, 0xcd, 0x00),
        (0xcd, 0xcd, 0x00),
        (0x00, 0x00, 0xee),
        (0xcd, 0x00, 0xcd),
        (0x00, 0xcd, 0xcd),
        (0xe5, 0xe5, 0xe5),
        (0x7f, 0x7f, 0x7f),
        (0xff, 0x00, 0x00),
        (0x00, 0xff, 0x00),
        (0xff, 0xff, 0x00),
        (0x5c, 0x5c, 0xff),
        (0xff, 0x00, 0xff),
        (0x00, 0xff, 0xff),
        (0xff, 0xff, 0xff),
    ];
    for (i, (r, g, b)) in BASE16.iter().enumerate() {
        palette[i] = RgbColor { r: *r, g: *g, b: *b };
    }
    // 6x6x6 cube, indices 16..=231.
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let mut idx = 16usize;
    for r in LEVELS {
        for g in LEVELS {
            for b in LEVELS {
                palette[idx] = RgbColor { r, g, b };
                idx += 1;
            }
        }
    }
    // Grayscale ramp, indices 232..=255.
    for i in 0..24usize {
        let v = 8 + i as u8 * 10;
        palette[232 + i] = RgbColor { r: v, g: v, b: v };
    }
    palette
}

/// Wide-codepoint ranges (approximation of wcwidth, matching ghostty's
/// behaviour for the scripts that matter in terminal use: CJK, Hangul,
/// Kana, fullwidth forms, emoji).
fn codepoint_width_raw(cp: u32) -> u8 {
    if cp == 0 {
        return 0;
    }
    // Control characters have no width in the ghostty API (returns 0/1);
    // herdr maxes the result at 1 for layout.
    if cp < 0x20 || (0x7f..0xa0).contains(&cp) {
        return 0;
    }
    let wide = matches!(cp,
        0x1100..=0x115f        // Hangul Jamo init
        | 0x2e80..=0x303e      // CJK radicals, Kangxi, CJK symbols
        | 0x3041..=0x33ff      // Hiragana..CJK compatibility
        | 0x3400..=0x4dbf      // CJK ext A
        | 0x4e00..=0x9fff      // CJK unified
        | 0xa000..=0xa4cf      // Yi
        | 0xac00..=0xd7a3      // Hangul syllables
        | 0xf900..=0xfaff      // CJK compat ideographs
        | 0xfe10..=0xfe19      // Vertical forms
        | 0xfe30..=0xfe6f      // CJK compat forms
        | 0xff00..=0xff60      // Fullwidth forms
        | 0xffe0..=0xffe6
        | 0x16fe0..=0x16fe4
        | 0x17000..=0x18cd5    // Tangut
        | 0x1b000..=0x1b2fb
        | 0x1f004              // Mahjong
        | 0x1f0cf              // Playing cards
        | 0x1f18e
        | 0x1f191..=0x1f19a
        | 0x1f200..=0x1f320    // Enclosed ideographic supplement + emoji
        | 0x1f32d..=0x1f335
        | 0x1f337..=0x1f37c
        | 0x1f37e..=0x1f393
        | 0x1f3a0..=0x1f3ca
        | 0x1f3cf..=0x1f3d3
        | 0x1f3e0..=0x1f3f0
        | 0x1f3f4
        | 0x1f3f8..=0x1f43e
        | 0x1f440
        | 0x1f442..=0x1f4fc
        | 0x1f4ff..=0x1f53d
        | 0x1f54b..=0x1f54e
        | 0x1f550..=0x1f567
        | 0x1f57a
        | 0x1f595..=0x1f596
        | 0x1f5a4
        | 0x1f5fb..=0x1f64f
        | 0x1f680..=0x1f6c5
        | 0x1f6cc
        | 0x1f6d0..=0x1f6d2
        | 0x1f6d5..=0x1f6d7
        | 0x1f6dc..=0x1f6df
        | 0x1f6eb..=0x1f6ec
        | 0x1f6f4..=0x1f6fc
        | 0x1f7e0..=0x1f7eb
        | 0x1f90c..=0x1f9ff    // Supplemental symbols and pictographs
        | 0x1fa70..=0x1faff    // Symbols and pictographs extended-A
        | 0x20000..=0x2fffd    // CJK ext B..F
        | 0x30000..=0x3fffd
    );
    if wide {
        2
    } else {
        1
    }
}

/// Mirrors ghostty_unicode_codepoint_width: width of a single codepoint as a
/// display cell count (0 for combining/controls, 2 for wide).
pub fn unicode_codepoint_width(codepoint: u32) -> u8 {
    use unicode_width::UnicodeWidthChar;
    // unicode-width handles combining (0), wide (2) and neutral (1).
    let w = char::from_u32(codepoint)
        .and_then(|c| c.width())
        .unwrap_or(0) as u8;
    if w == 1 {
        // Widen the ranges the unicode-width classifies as ambiguous but
        // ghostty reports as wide.
        codepoint_width_raw(codepoint).max(w)
    } else {
        w
    }
}

/// Mirrors ghostty_unicode_grapheme_width: (consumed codepoints, width).
/// Without a grapheme-segmentation dependency this consumes exactly one
/// codepoint — herdr's callers pass pre-clustered graphemes from the
/// terminal grid, so single-codepoint consumption is the common case.
pub fn unicode_grapheme_width(codepoints: &[u32]) -> (usize, u8) {
    match codepoints.split_first() {
        Some((&first, _rest)) => (1, unicode_codepoint_width(first)),
        None => (0, 0),
    }
}
