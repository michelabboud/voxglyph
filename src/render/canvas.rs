//! High-speed ANSI terminal encoders for ASCII, Half-Block HD (`▀`), and Braille (`⣿`).

use std::fmt::Write;

use super::{FrameBuffer, Pixel, RenderMode};

/// Perceptually balanced ASCII luminance ramp (dark -> bright).
pub const ASCII_RAMP: &[u8] = b" .,:;i1tfLCG08@";

/// Encode a framebuffer into individual ANSI terminal lines (without trailing newlines).
pub fn encode_lines(fb: &FrameBuffer, mode: RenderMode, truecolor: bool) -> Vec<String> {
    match mode {
        RenderMode::Ascii => encode_ascii_lines(fb, truecolor),
        RenderMode::HalfBlock => encode_half_block_lines(fb, truecolor),
        RenderMode::Braille => encode_braille_lines(fb, truecolor),
    }
}

/// Encode a framebuffer into a single multi-line ANSI string.
pub fn encode_frame(fb: &FrameBuffer, mode: RenderMode, truecolor: bool) -> String {
    encode_lines(fb, mode, truecolor).join("\n")
}

/// Encode a framebuffer as plain monochrome ASCII (no ANSI escape sequences).
pub fn encode_plain_ascii(fb: &FrameBuffer) -> String {
    encode_ascii_lines(fb, false).join("\n")
}

fn encode_ascii_lines(fb: &FrameBuffer, truecolor: bool) -> Vec<String> {
    let ramp_max = (ASCII_RAMP.len() - 1) as f32;
    let mut lines = Vec::with_capacity(fb.height);

    for y in 0..fb.height {
        let mut line = String::with_capacity(fb.width * if truecolor { 16 } else { 1 } + 8);
        let mut last_fg: Option<[u8; 3]> = None;

        for x in 0..fb.width {
            let p = fb.get(x, y);
            if !p.hit {
                if last_fg.is_some() {
                    line.push_str("\x1b[0m");
                    last_fg = None;
                }
                line.push(' ');
                continue;
            }

            let idx = (p.luma.clamp(0.0, 1.0) * ramp_max).round() as usize;
            let ch = ASCII_RAMP[idx.min(ASCII_RAMP.len() - 1)] as char;

            if truecolor && last_fg != Some(p.rgb) {
                let [r, g, b] = p.rgb;
                let _ = write!(line, "\x1b[38;2;{r};{g};{b}m");
                last_fg = Some(p.rgb);
            }
            line.push(ch);
        }

        if truecolor && last_fg.is_some() {
            line.push_str("\x1b[0m");
        }
        lines.push(line);
    }

    lines
}

fn encode_half_block_lines(fb: &FrameBuffer, truecolor: bool) -> Vec<String> {
    let rows = fb.height / 2;
    let mut lines = Vec::with_capacity(rows);

    for row in 0..rows {
        let y_top = row * 2;
        let y_bot = y_top + 1;
        let mut line = String::with_capacity(fb.width * 24 + 8);
        let mut last_fg: Option<[u8; 3]> = None;
        let mut last_bg: Option<[u8; 3]> = None;

        for x in 0..fb.width {
            let top = fb.get(x, y_top);
            let bot = fb.get(x, y_bot);

            if !truecolor {
                // Monochrome fallback using block density glyphs.
                let ch = match (top.hit && top.luma > 0.20, bot.hit && bot.luma > 0.20) {
                    (false, false) => ' ',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (true, true) => '█',
                };
                line.push(ch);
                continue;
            }

            if !top.hit && !bot.hit {
                if last_fg.is_some() || last_bg.is_some() {
                    line.push_str("\x1b[0m");
                    last_fg = None;
                    last_bg = None;
                }
                line.push(' ');
                continue;
            }

            let fg = top.rgb;
            let bg = bot.rgb;

            match (last_fg == Some(fg), last_bg == Some(bg)) {
                (true, true) => {}
                (false, false) => {
                    let _ = write!(
                        line,
                        "\x1b[38;2;{};{};{};48;2;{};{};{}m",
                        fg[0], fg[1], fg[2], bg[0], bg[1], bg[2]
                    );
                    last_fg = Some(fg);
                    last_bg = Some(bg);
                }
                (false, true) => {
                    let _ = write!(line, "\x1b[38;2;{};{};{}m", fg[0], fg[1], fg[2]);
                    last_fg = Some(fg);
                }
                (true, false) => {
                    let _ = write!(line, "\x1b[48;2;{};{};{}m", bg[0], bg[1], bg[2]);
                    last_bg = Some(bg);
                }
            }
            line.push('▀');
        }

        if truecolor && (last_fg.is_some() || last_bg.is_some()) {
            line.push_str("\x1b[0m");
        }
        lines.push(line);
    }

    lines
}

/// Braille dot bit mapping for a 2x4 sub-pixel cell:
/// (dx=0, dy=0) -> bit 0 (0x01)   (dx=1, dy=0) -> bit 3 (0x08)
/// (dx=0, dy=1) -> bit 1 (0x02)   (dx=1, dy=1) -> bit 4 (0x10)
/// (dx=0, dy=2) -> bit 2 (0x04)   (dx=1, dy=2) -> bit 5 (0x20)
/// (dx=0, dy=3) -> bit 6 (0x40)   (dx=1, dy=3) -> bit 7 (0x80)
const BRAILLE_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// Ordered Bayer 2x4 dither thresholds so Braille captures smooth 3D shading gradients.
const BRAILLE_DITHER: [[f32; 2]; 4] = [[0.14, 0.56], [0.76, 0.32], [0.24, 0.66], [0.86, 0.42]];

fn encode_braille_lines(fb: &FrameBuffer, truecolor: bool) -> Vec<String> {
    let cols = fb.width / 2;
    let rows = fb.height / 4;
    let mut lines = Vec::with_capacity(rows);

    for row in 0..rows {
        let base_y = row * 4;
        let mut line = String::with_capacity(cols * if truecolor { 18 } else { 3 } + 8);
        let mut last_fg: Option<[u8; 3]> = None;

        for col in 0..cols {
            let base_x = col * 2;
            let mut bits: u8 = 0;
            let mut r_acc: u32 = 0;
            let mut g_acc: u32 = 0;
            let mut b_acc: u32 = 0;
            let mut lit_count: u32 = 0;

            for dy in 0..4 {
                for dx in 0..2 {
                    let p: Pixel = fb.get(base_x + dx, base_y + dy);
                    if p.hit && p.luma >= BRAILLE_DITHER[dy][dx] * 0.82 {
                        bits |= BRAILLE_BITS[dy][dx];
                        r_acc += p.rgb[0] as u32;
                        g_acc += p.rgb[1] as u32;
                        b_acc += p.rgb[2] as u32;
                        lit_count += 1;
                    }
                }
            }

            if bits == 0 {
                if last_fg.is_some() {
                    line.push_str("\x1b[0m");
                    last_fg = None;
                }
                line.push(' ');
                continue;
            }

            if truecolor {
                let rgb = [
                    (r_acc / lit_count) as u8,
                    (g_acc / lit_count) as u8,
                    (b_acc / lit_count) as u8,
                ];
                if last_fg != Some(rgb) {
                    let _ = write!(line, "\x1b[38;2;{};{};{}m", rgb[0], rgb[1], rgb[2]);
                    last_fg = Some(rgb);
                }
            }

            let ch = char::from_u32(0x2800 + bits as u32).unwrap_or(' ');
            line.push(ch);
        }

        if truecolor && last_fg.is_some() {
            line.push_str("\x1b[0m");
        }
        lines.push(line);
    }

    lines
}
