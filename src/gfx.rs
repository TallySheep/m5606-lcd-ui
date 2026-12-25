use crate::lcd::Framebuffer;

#[inline]
pub const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16) & 0xF8) << 8) | (((g as u16) & 0xFC) << 3) | ((b as u16) >> 3)
}

// Dark Geek Dashboard palette (aligned with m5606-webui dark theme)
pub const COL_BG: u16 = rgb565(0x0B, 0x11, 0x20);      // #0B1120
pub const COL_CARD: u16 = rgb565(0x13, 0x1C, 0x2E);    // #131C2E
pub const COL_CARD_ALT: u16 = rgb565(0x0F, 0x17, 0x2A);// #0F172A
pub const COL_BORDER: u16 = rgb565(0x24, 0x32, 0x4A);  // #24324A
pub const COL_TEXT: u16 = rgb565(0xE8, 0xF0, 0xFE);    // #E8F0FE
pub const COL_MUTED: u16 = rgb565(0x88, 0x99, 0xB4);   // #8899B4
pub const COL_DIM: u16 = rgb565(0x47, 0x55, 0x69);     // #475569
pub const COL_ACCENT: u16 = rgb565(0x3B, 0x82, 0xF6);  // #3B82F6
pub const COL_CYAN: u16 = rgb565(0x38, 0xBD, 0xF8);    // #38BDF8
pub const COL_OK: u16 = rgb565(0x22, 0xC5, 0x5E);      // #22C55E
pub const COL_WARN: u16 = rgb565(0xF5, 0x9E, 0x0B);    // #F59E0B
pub const COL_ERR: u16 = rgb565(0xEF, 0x44, 0x44);     // #EF4444
pub const COL_BAR_BG: u16 = rgb565(0x1E, 0x29, 0x3B);  // #1E293B
pub const COL_PILL_BG: u16 = rgb565(0x16, 0x2B, 0x4D); // soft blue pill

/// Standard crisp 5x7 column-major ASCII bitmap font (0x20..=0x7E).
/// Each glyph is 5 columns; bits 0..6 are rows top-to-bottom.
/// Generic 5x7 dot-matrix glyph data compiled for this project (not taken from vendor firmware or third-party fonts).
const FONT_5X7: [[u8; 5]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00], // ' '
    [0x00, 0x00, 0x5F, 0x00, 0x00], // '!'
    [0x00, 0x07, 0x00, 0x07, 0x00], // '"'
    [0x14, 0x7F, 0x14, 0x7F, 0x14], // '#'
    [0x24, 0x2A, 0x7F, 0x2A, 0x12], // '$'
    [0x23, 0x13, 0x08, 0x64, 0x62], // '%'
    [0x36, 0x49, 0x55, 0x22, 0x50], // '&'
    [0x00, 0x05, 0x03, 0x00, 0x00], // '\''
    [0x00, 0x1C, 0x22, 0x41, 0x00], // '('
    [0x00, 0x41, 0x22, 0x1C, 0x00], // ')'
    [0x14, 0x08, 0x3E, 0x08, 0x14], // '*'
    [0x08, 0x08, 0x3E, 0x08, 0x08], // '+'
    [0x00, 0x50, 0x30, 0x00, 0x00], // ','
    [0x08, 0x08, 0x08, 0x08, 0x08], // '-'
    [0x00, 0x60, 0x60, 0x00, 0x00], // '.'
    [0x20, 0x10, 0x08, 0x04, 0x02], // '/'
    [0x3E, 0x51, 0x49, 0x45, 0x3E], // '0'
    [0x00, 0x42, 0x7F, 0x40, 0x00], // '1'
    [0x42, 0x61, 0x51, 0x49, 0x46], // '2'
    [0x21, 0x41, 0x45, 0x4B, 0x31], // '3'
    [0x18, 0x14, 0x12, 0x7F, 0x10], // '4'
    [0x27, 0x45, 0x45, 0x45, 0x39], // '5'
    [0x3C, 0x4A, 0x49, 0x49, 0x30], // '6'
    [0x01, 0x71, 0x09, 0x05, 0x03], // '7'
    [0x36, 0x49, 0x49, 0x49, 0x36], // '8'
    [0x06, 0x49, 0x49, 0x29, 0x1E], // '9'
    [0x00, 0x36, 0x36, 0x00, 0x00], // ':'
    [0x00, 0x56, 0x36, 0x00, 0x00], // ';'
    [0x08, 0x14, 0x22, 0x41, 0x00], // '<'
    [0x14, 0x14, 0x14, 0x14, 0x14], // '='
    [0x00, 0x41, 0x22, 0x14, 0x08], // '>'
    [0x02, 0x01, 0x51, 0x09, 0x06], // '?'
    [0x32, 0x49, 0x79, 0x41, 0x3E], // '@'
    [0x7E, 0x11, 0x11, 0x11, 0x7E], // 'A'
    [0x7F, 0x49, 0x49, 0x49, 0x36], // 'B'
    [0x3E, 0x41, 0x41, 0x41, 0x22], // 'C'
    [0x7F, 0x41, 0x41, 0x22, 0x1C], // 'D'
    [0x7F, 0x49, 0x49, 0x49, 0x41], // 'E'
    [0x7F, 0x09, 0x09, 0x09, 0x01], // 'F'
    [0x3E, 0x41, 0x49, 0x49, 0x7A], // 'G'
    [0x7F, 0x08, 0x08, 0x08, 0x7F], // 'H'
    [0x00, 0x41, 0x7F, 0x41, 0x00], // 'I'
    [0x20, 0x40, 0x41, 0x3F, 0x01], // 'J'
    [0x7F, 0x08, 0x14, 0x22, 0x41], // 'K'
    [0x7F, 0x40, 0x40, 0x40, 0x40], // 'L'
    [0x7F, 0x02, 0x0C, 0x02, 0x7F], // 'M'
    [0x7F, 0x04, 0x08, 0x10, 0x7F], // 'N'
    [0x3E, 0x41, 0x41, 0x41, 0x3E], // 'O'
    [0x7F, 0x09, 0x09, 0x09, 0x06], // 'P'
    [0x3E, 0x41, 0x51, 0x21, 0x5E], // 'Q'
    [0x7F, 0x09, 0x19, 0x29, 0x46], // 'R'
    [0x46, 0x49, 0x49, 0x49, 0x31], // 'S'
    [0x01, 0x01, 0x7F, 0x01, 0x01], // 'T'
    [0x3F, 0x40, 0x40, 0x40, 0x3F], // 'U'
    [0x1F, 0x20, 0x40, 0x20, 0x1F], // 'V'
    [0x3F, 0x40, 0x38, 0x40, 0x3F], // 'W'
    [0x63, 0x14, 0x08, 0x14, 0x63], // 'X'
    [0x07, 0x08, 0x70, 0x08, 0x07], // 'Y'
    [0x61, 0x51, 0x49, 0x45, 0x43], // 'Z'
    [0x00, 0x7F, 0x41, 0x41, 0x00], // '['
    [0x02, 0x04, 0x08, 0x10, 0x20], // '\\'
    [0x00, 0x41, 0x41, 0x7F, 0x00], // ']'
    [0x04, 0x02, 0x01, 0x02, 0x04], // '^'
    [0x40, 0x40, 0x40, 0x40, 0x40], // '_'
    [0x00, 0x01, 0x02, 0x04, 0x00], // '`'
    [0x20, 0x54, 0x54, 0x54, 0x78], // 'a'
    [0x7F, 0x48, 0x44, 0x44, 0x38], // 'b'
    [0x38, 0x44, 0x44, 0x44, 0x20], // 'c'
    [0x38, 0x44, 0x44, 0x48, 0x7F], // 'd'
    [0x38, 0x54, 0x54, 0x54, 0x18], // 'e'
    [0x08, 0x7E, 0x09, 0x01, 0x02], // 'f'
    [0x0C, 0x52, 0x52, 0x52, 0x3E], // 'g'
    [0x7F, 0x08, 0x04, 0x04, 0x78], // 'h'
    [0x00, 0x44, 0x7D, 0x40, 0x00], // 'i'
    [0x20, 0x40, 0x44, 0x3D, 0x00], // 'j'
    [0x7F, 0x10, 0x28, 0x44, 0x00], // 'k'
    [0x00, 0x41, 0x7F, 0x40, 0x00], // 'l'
    [0x7C, 0x04, 0x18, 0x04, 0x78], // 'm'
    [0x7C, 0x08, 0x04, 0x04, 0x78], // 'n'
    [0x38, 0x44, 0x44, 0x44, 0x38], // 'o'
    [0x7C, 0x14, 0x14, 0x14, 0x08], // 'p'
    [0x08, 0x14, 0x14, 0x18, 0x7C], // 'q'
    [0x7C, 0x08, 0x04, 0x04, 0x08], // 'r'
    [0x48, 0x54, 0x54, 0x54, 0x20], // 's'
    [0x04, 0x3F, 0x44, 0x40, 0x20], // 't'
    [0x3C, 0x40, 0x40, 0x20, 0x7C], // 'u'
    [0x1C, 0x20, 0x40, 0x20, 0x1C], // 'v'
    [0x3C, 0x40, 0x30, 0x40, 0x3C], // 'w'
    [0x44, 0x28, 0x10, 0x28, 0x44], // 'x'
    [0x0C, 0x50, 0x50, 0x50, 0x3C], // 'y'
    [0x44, 0x64, 0x54, 0x4C, 0x44], // 'z'
    [0x00, 0x08, 0x36, 0x41, 0x00], // '{'
    [0x00, 0x00, 0x7F, 0x00, 0x00], // '|'
    [0x00, 0x41, 0x36, 0x08, 0x00], // '}'
    [0x08, 0x04, 0x08, 0x10, 0x08], // '~'
];

pub fn fill_rect(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, color: u16) {
    if w <= 0 || h <= 0 {
        return;
    }
    for dy in 0..h {
        for dx in 0..w {
            fb.set_pixel(x + dx, y + dy, color);
        }
    }
}

pub fn draw_hline(fb: &mut Framebuffer, x: i32, y: i32, w: i32, color: u16) {
    for dx in 0..w {
        fb.set_pixel(x + dx, y, color);
    }
}

pub fn draw_vline(fb: &mut Framebuffer, x: i32, y: i32, h: i32, color: u16) {
    for dy in 0..h {
        fb.set_pixel(x, y + dy, color);
    }
}

pub fn draw_rect(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, color: u16) {
    if w <= 0 || h <= 0 {
        return;
    }
    draw_hline(fb, x, y, w, color);
    draw_hline(fb, x, y + h - 1, w, color);
    draw_vline(fb, x, y, h, color);
    draw_vline(fb, x + w - 1, y, h, color);
}

/// Filled rounded rectangle (1px chamfered corners — ultra crisp at 128x160).
pub fn fill_round_rect(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, fill: u16, border: Option<u16>) {
    if w < 3 || h < 3 {
        fill_rect(fb, x, y, w, h, fill);
        return;
    }
    // Fill interior skipping 4 corner pixels
    draw_hline(fb, x + 1, y, w - 2, fill);
    draw_hline(fb, x + 1, y + h - 1, w - 2, fill);
    fill_rect(fb, x, y + 1, w, h - 2, fill);
    if let Some(bc) = border {
        draw_hline(fb, x + 1, y, w - 2, bc);
        draw_hline(fb, x + 1, y + h - 1, w - 2, bc);
        draw_vline(fb, x, y + 1, h - 2, bc);
        draw_vline(fb, x + w - 1, y + 1, h - 2, bc);
    }
}

/// Horizontal progress bar with rounded ends.
pub fn draw_bar(fb: &mut Framebuffer, x: i32, y: i32, w: i32, h: i32, pct: u8, fg: u16, bg: u16) {
    fill_round_rect(fb, x, y, w, h, bg, None);
    let pct = pct.min(100) as i32;
    let fw = (w * pct) / 100;
    if fw >= 2 {
        fill_round_rect(fb, x, y, fw, h, fg, None);
    } else if fw == 1 {
        draw_vline(fb, x, y + 1, (h - 2).max(1), fg);
    }
}

pub fn text_width(s: &str, scale: i32) -> i32 {
    let n = s.chars().count() as i32;
    if n == 0 {
        0
    } else {
        n * (6 * scale) - scale
    }
}

pub fn draw_char(fb: &mut Framebuffer, x: i32, y: i32, ch: char, color: u16, scale: i32) {
    let b = ch as u32;
    let idx = if (0x20..=0x7E).contains(&b) {
        (b - 0x20) as usize
    } else {
        (b'?' - 0x20) as usize
    };
    let glyph = &FONT_5X7[idx];
    for col in 0..5 {
        let bits = glyph[col];
        for row in 0..7 {
            if (bits & (1 << row)) != 0 {
                if scale == 1 {
                    fb.set_pixel(x + col as i32, y + row as i32, color);
                } else {
                    fill_rect(
                        fb,
                        x + (col as i32) * scale,
                        y + (row as i32) * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
    }
}

pub fn draw_text(fb: &mut Framebuffer, x: i32, y: i32, s: &str, color: u16, scale: i32) {
    let mut cx = x;
    let step = 6 * scale;
    for ch in s.chars() {
        draw_char(fb, cx, y, ch, color, scale);
        cx += step;
    }
}

pub fn draw_text_right(fb: &mut Framebuffer, right_x: i32, y: i32, s: &str, color: u16, scale: i32) {
    let w = text_width(s, scale);
    draw_text(fb, right_x - w, y, s, color, scale);
}

pub fn draw_text_center(fb: &mut Framebuffer, cx: i32, y: i32, s: &str, color: u16, scale: i32) {
    let w = text_width(s, scale);
    draw_text(fb, cx - w / 2, y, s, color, scale);
}

/// 4-bar cellular signal icon (11x9 px).
pub fn draw_signal_bars(fb: &mut Framebuffer, x: i32, y: i32, level: u8, active: u16, inactive: u16) {
    let heights = [3, 5, 7, 9];
    for (i, &h) in heights.iter().enumerate() {
        let col = if (i as u8) < level { active } else { inactive };
        fill_rect(fb, x + (i as i32) * 3, y + (9 - h), 2, h, col);
    }
}

/// Downward speed arrow (5x7 px).
pub fn draw_arrow_down(fb: &mut Framebuffer, x: i32, y: i32, color: u16) {
    draw_vline(fb, x + 2, y, 6, color);
    fb.set_pixel(x, y + 4, color);
    fb.set_pixel(x + 1, y + 5, color);
    fb.set_pixel(x + 2, y + 6, color);
    fb.set_pixel(x + 3, y + 5, color);
    fb.set_pixel(x + 4, y + 4, color);
}

/// Upward speed arrow (5x7 px).
pub fn draw_arrow_up(fb: &mut Framebuffer, x: i32, y: i32, color: u16) {
    draw_vline(fb, x + 2, y + 1, 6, color);
    fb.set_pixel(x, y + 2, color);
    fb.set_pixel(x + 1, y + 1, color);
    fb.set_pixel(x + 2, y, color);
    fb.set_pixel(x + 3, y + 1, color);
    fb.set_pixel(x + 4, y + 2, color);
}

/// Tiny SMS envelope icon (9x7 px).
pub fn draw_sms_icon(fb: &mut Framebuffer, x: i32, y: i32, color: u16) {
    draw_rect(fb, x, y, 9, 7, color);
    fb.set_pixel(x + 1, y + 1, color);
    fb.set_pixel(x + 2, y + 2, color);
    fb.set_pixel(x + 3, y + 3, color);
    fb.set_pixel(x + 4, y + 3, color);
    fb.set_pixel(x + 5, y + 3, color);
    fb.set_pixel(x + 6, y + 2, color);
    fb.set_pixel(x + 7, y + 1, color);
}

/// Truncate string with `..` if longer than `max_chars`.
pub fn trunc_str(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars <= 2 {
        s.chars().take(max_chars).collect()
    } else {
        let mut out: String = s.chars().take(max_chars - 2).collect();
        out.push_str("..");
        out
    }
}
