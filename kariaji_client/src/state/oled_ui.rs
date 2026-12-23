use embedded_graphics::{
    mono_font::{MonoTextStyle, iso_8859_2},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Alignment, Baseline, Text},
};

use crate::services::OledDisplay;

const DISPLAY_WIDTH: i32 = 128;
const DISPLAY_HEIGHT: i32 = 64;
const MAX_COLS: usize = 21;
const MAX_LINES: usize = 6;
const LINE_HEIGHT: i32 = 10;

/// Sample Hungarian messages shown sequentially on the OLED after the box is opened
/// each time an RFID card is scanned. Replace these strings with final game content later.
pub const RFID_MESSAGES: &[&str] = &[
    "1. minta üzenet: Sikeresen kinyitottad a dobozt!",
    "2. minta üzenet: Árvíztűrő tükörfúrógép teszt.",
    "3. minta üzenet: Érintsd újra a kártyát a következőhöz.",
    "4. minta üzenet: Őszi úton űrrepülő száll.",
    "5. minta üzenet: Vége a mintalistának, elölről indul!",
];

/// Draws the encryption code as large as possible on the 128x64 OLED.
/// Uses custom thick 7-segment digits for up to 8 ASCII digits, with a font fallback otherwise.
pub fn draw_encryption_code(display: &mut OledDisplay, code: &str) {
    display.clear();
    let trimmed = code.trim();

    if !trimmed.is_empty()
        && trimmed.len() <= 8
        && trimmed.bytes().all(|b| b.is_ascii_digit())
    {
        draw_large_digits(display, trimmed);
        return;
    }

    let font = if trimmed.chars().count() <= 12 {
        &iso_8859_2::FONT_10X20
    } else {
        &iso_8859_2::FONT_6X10
    };
    let style = MonoTextStyle::new(font, BinaryColor::On);
    let _ = Text::with_alignment(
        trimmed,
        Point::new(DISPLAY_WIDTH / 2, DISPLAY_HEIGHT / 2),
        style,
        Alignment::Center,
    )
    .draw(display);
}

/// Draws word-wrapped Hungarian text (with ISO-8859-2 accents) onto the 128x64 OLED.
pub fn draw_wrapped_message(display: &mut OledDisplay, text: &str) {
    display.clear();
    let style = MonoTextStyle::new(&iso_8859_2::FONT_6X10, BinaryColor::On);

    for (row, line) in wrap_text(text, MAX_COLS, MAX_LINES).iter().enumerate() {
        let y = 2 + (row as i32) * LINE_HEIGHT;
        let _ = Text::with_baseline(line, Point::new(1, y), style, Baseline::Top).draw(display);
    }
}

fn draw_large_digits(display: &mut OledDisplay, digits: &str) {
    let count = digits.len() as i32;
    let gap = if count <= 4 { 4 } else { 3 };
    let margin_x = 2;
    let available_w = DISPLAY_WIDTH - 2 * margin_x - (count - 1) * gap;
    let digit_w = (available_w / count).max(6);
    let digit_h = (digit_w * 3).clamp(20, 52);
    let stroke = (digit_w / 4).clamp(2, 4);

    let total_w = count * digit_w + (count - 1) * gap;
    let start_x = (DISPLAY_WIDTH - total_w) / 2;
    let start_y = (DISPLAY_HEIGHT - digit_h) / 2;

    for (i, ch) in digits.bytes().enumerate() {
        let x = start_x + (i as i32) * (digit_w + gap);
        let mask = segment_mask(ch - b'0');
        draw_seven_segment(display, x, start_y, digit_w, digit_h, stroke, mask);
    }
}

// Segment bit order: A(top), B(top-right), C(bottom-right), D(bottom), E(bottom-left), F(top-left), G(middle)
fn segment_mask(digit: u8) -> u8 {
    match digit {
        0 => 0b011_1111,
        1 => 0b000_0110,
        2 => 0b101_1011,
        3 => 0b100_1111,
        4 => 0b110_0110,
        5 => 0b110_1101,
        6 => 0b111_1101,
        7 => 0b000_0111,
        8 => 0b111_1111,
        9 => 0b110_1111,
        _ => 0,
    }
}

fn draw_seven_segment(
    display: &mut OledDisplay,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    t: i32,
    mask: u8,
) {
    let fill = PrimitiveStyle::with_fill(BinaryColor::On);
    let mid_y = y + (h - t) / 2;
    let top_h = (mid_y - y) + t;
    let bot_h = (y + h) - mid_y;
    let right_x = x + w - t;

    let mut rect = |rx: i32, ry: i32, rw: u32, rh: u32| {
        let _ = Rectangle::new(Point::new(rx, ry), Size::new(rw, rh))
            .into_styled(fill)
            .draw(display);
    };

    if mask & (1 << 0) != 0 {
        rect(x, y, w as u32, t as u32); // A
    }
    if mask & (1 << 1) != 0 {
        rect(right_x, y, t as u32, top_h as u32); // B
    }
    if mask & (1 << 2) != 0 {
        rect(right_x, mid_y, t as u32, bot_h as u32); // C
    }
    if mask & (1 << 3) != 0 {
        rect(x, y + h - t, w as u32, t as u32); // D
    }
    if mask & (1 << 4) != 0 {
        rect(x, mid_y, t as u32, bot_h as u32); // E
    }
    if mask & (1 << 5) != 0 {
        rect(x, y, t as u32, top_h as u32); // F
    }
    if mask & (1 << 6) != 0 {
        rect(x, mid_y, w as u32, t as u32); // G
    }
}

fn wrap_text(text: &str, max_cols: usize, max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();

    for paragraph in text.split('\n') {
        if lines.len() >= max_lines {
            break;
        }

        let mut current = String::new();
        let mut current_len = 0usize;

        for word in paragraph.split_whitespace() {
            let word_len = word.chars().count();

            if current_len == 0 {
                if word_len <= max_cols {
                    current.push_str(word);
                    current_len = word_len;
                } else {
                    for chunk in split_chars(word, max_cols) {
                        if lines.len() >= max_lines {
                            break;
                        }
                        if chunk.chars().count() < max_cols {
                            current = chunk;
                            current_len = current.chars().count();
                        } else {
                            lines.push(chunk);
                        }
                    }
                }
            } else if current_len + 1 + word_len <= max_cols {
                current.push(' ');
                current.push_str(word);
                current_len += 1 + word_len;
            } else {
                lines.push(std::mem::take(&mut current));
                current_len = 0;
                if lines.len() >= max_lines {
                    break;
                }
                if word_len <= max_cols {
                    current.push_str(word);
                    current_len = word_len;
                } else {
                    for chunk in split_chars(word, max_cols) {
                        if lines.len() >= max_lines {
                            break;
                        }
                        if chunk.chars().count() < max_cols {
                            current = chunk;
                            current_len = current.chars().count();
                        } else {
                            lines.push(chunk);
                        }
                    }
                }
            }
        }

        if lines.len() < max_lines && (current_len > 0 || paragraph.trim().is_empty()) {
            lines.push(current);
        }
    }

    lines
}

fn split_chars(word: &str, max_cols: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut buf = String::new();
    let mut count = 0usize;

    for ch in word.chars() {
        buf.push(ch);
        count += 1;
        if count >= max_cols {
            chunks.push(std::mem::take(&mut buf));
            count = 0;
        }
    }

    if !buf.is_empty() {
        chunks.push(buf);
    }
    chunks
}

