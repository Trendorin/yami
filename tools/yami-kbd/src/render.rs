use std::env;
use std::fs;
use std::path::PathBuf;

use ab_glyph::{Font, FontArc, PxScale, ScaleFont};

use crate::layout::{KeyAction, KeyDef, KeyStyle};
use crate::theme::{Color, Theme};

pub struct Renderer {
    pixel_font: Option<FontArc>,
    smooth_font: Option<FontArc>,
}

fn load_first(candidates: Vec<PathBuf>) -> Option<FontArc> {
    for path in candidates {
        if let Ok(bytes) = fs::read(path) {
            if let Ok(font) = FontArc::try_from_vec(bytes) {
                return Some(font);
            }
        }
    }
    None
}

impl Renderer {
    pub fn new() -> Self {
        let mut px = Vec::new();
        let mut sm = Vec::new();
        if let Some(home) = env::var_os("HOME") {
            let h = PathBuf::from(home);
            px.push(h.join(".local/share/fonts/yami/Tiny5.ttf"));
            px.push(h.join(".local/share/fonts/yami/TerminessNerdFontMono-Regular.ttf"));
            sm.push(h.join(".local/share/fonts/yami/TerminessNerdFontMono-Regular.ttf"));
        }
        px.push(PathBuf::from("/usr/share/fonts/yami/Tiny5.ttf"));
        px.push(PathBuf::from("/tmp/yami-build/fonts/Tiny5.ttf"));
        sm.push(PathBuf::from("/usr/share/fonts/yami/TerminessNerdFontMono-Regular.ttf"));
        sm.push(PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"));
        sm.push(PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"));
        let pixel_font = load_first(px);
        let smooth_font = load_first(sm);
        Self { pixel_font, smooth_font }
    }

    pub fn draw(
        &self,
        buf: &mut [u8],
        width: i32,
        height: i32,
        theme: &Theme,
        keys: &[KeyDef],
        pressed: Option<usize>,
    ) {
        if width <= 0 || height <= 0 {
            return;
        }
        fill_rect(buf, width, height, 0, 0, width, height, theme.panel);
        fill_rect(buf, width, height, 0, 0, width, 2, theme.border);
        fill_rect(buf, width, height, 0, 0, width / 5, 2, theme.accent);

        for (idx, k) in keys.iter().enumerate() {
            let is_pressed = pressed == Some(idx);
            let (bg, border, fg) = if is_pressed {
                (theme.accent, theme.accent, theme.on_accent)
            } else if k.style == KeyStyle::Accent {
                (theme.accent, theme.accent, theme.on_accent)
            } else if k.active {
                (theme.surface_hi, theme.accent, theme.text)
            } else if k.style == KeyStyle::Modifier {
                (theme.bg, theme.border, theme.text_dim)
            } else {
                (theme.surface, theme.border, theme.text)
            };

            fill_rect(buf, width, height, k.x, k.y, k.w, k.h, bg);
            stroke_rect(buf, width, height, k.x, k.y, k.w, k.h, border);

            if k.action == KeyAction::Hide {
                draw_hide_icon(buf, width, height, k, fg, theme.pixel);
            } else {
                let size = if k.label.chars().count() > 2 {
                    (k.h as f32 * 0.34).clamp(13.0, 20.0)
                } else {
                    (k.h as f32 * 0.44).clamp(16.0, 26.0)
                };
                self.draw_text_centered(buf, width, height, k, &k.label, size, fg, theme.pixel);
            }
        }
    }

    fn draw_text_centered(
        &self,
        buf: &mut [u8],
        width: i32,
        height: i32,
        k: &KeyDef,
        text: &str,
        px: f32,
        color: Color,
        pixel: bool,
    ) {
        let font_opt = if pixel {
            self.pixel_font.as_ref().or(self.smooth_font.as_ref())
        } else {
            self.smooth_font.as_ref().or(self.pixel_font.as_ref())
        };
        let Some(font) = font_opt else {
            return;
        };
        let scale = PxScale::from(px);
        let scaled = font.as_scaled(scale);
        let mut total_w = 0.0f32;
        for ch in text.chars() {
            total_w += scaled.h_advance(font.glyph_id(ch));
        }
        let ascent = scaled.ascent();
        let descent = scaled.descent();
        let text_h = ascent - descent;
        let start_x = k.x as f32 + (k.w as f32 - total_w) * 0.5;
        let baseline_y = k.y as f32 + (k.h as f32 - text_h) * 0.5 + ascent;

        let mut pen_x = start_x;
        for ch in text.chars() {
            let gid = font.glyph_id(ch);
            let adv = scaled.h_advance(gid);
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(pen_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let x = bounds.min.x as i32 + gx as i32;
                    let y = bounds.min.y as i32 + gy as i32;
                    if x >= 0 && y >= 0 && x < width && y < height {
                        blend_px(buf, width, x, y, color, cov);
                    }
                });
            }
            pen_x += adv;
        }
    }
}

fn fill_rect(buf: &mut [u8], cw: i32, ch: i32, x: i32, y: i32, w: i32, h: i32, c: Color) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(cw);
    let y1 = (y + h).min(ch);
    let px = c.to_argb_bytes();
    for py in y0..y1 {
        let row = (py * cw) as usize * 4;
        for px_i in x0..x1 {
            let off = row + px_i as usize * 4;
            if off + 4 <= buf.len() {
                buf[off..off + 4].copy_from_slice(&px);
            }
        }
    }
}

fn stroke_rect(buf: &mut [u8], cw: i32, ch: i32, x: i32, y: i32, w: i32, h: i32, c: Color) {
    if w <= 0 || h <= 0 {
        return;
    }
    fill_rect(buf, cw, ch, x, y, w, 1, c);
    fill_rect(buf, cw, ch, x, y + h - 1, w, 1, c);
    fill_rect(buf, cw, ch, x, y, 1, h, c);
    fill_rect(buf, cw, ch, x + w - 1, y, 1, h, c);
}

fn draw_hide_icon(buf: &mut [u8], cw: i32, ch: i32, k: &KeyDef, c: Color, pixel: bool) {
    let cx = k.x + k.w / 2;
    let cy = k.y + k.h / 2;
    if pixel {
        let s = 2;
        let kw = 11 * s;
        let kh = 7 * s;
        let kx = cx - kw / 2;
        let ky = cy - 6 * s;
        fill_rect(buf, cw, ch, kx, ky, kw, s, c);
        fill_rect(buf, cw, ch, kx, ky + kh - s, kw, s, c);
        fill_rect(buf, cw, ch, kx, ky, s, kh, c);
        fill_rect(buf, cw, ch, kx + kw - s, ky, s, kh, c);
        for dx in [2, 4, 6, 8] {
            fill_rect(buf, cw, ch, kx + dx * s, ky + 2 * s, s, s, c);
        }
        fill_rect(buf, cw, ch, kx + 3 * s, ky + 4 * s, 5 * s, s, c);
        let vy = ky + kh + 2 * s;
        fill_rect(buf, cw, ch, cx - 3 * s, vy, s, s, c);
        fill_rect(buf, cw, ch, cx + 2 * s, vy, s, s, c);
        fill_rect(buf, cw, ch, cx - 2 * s, vy + s, s, s, c);
        fill_rect(buf, cw, ch, cx + s, vy + s, s, s, c);
        fill_rect(buf, cw, ch, cx - s, vy + 2 * s, 2 * s, s, c);
    } else {
        let kw = 24;
        let kh = 14;
        let kx = cx - kw / 2;
        let ky = cy - 12;
        stroke_rect(buf, cw, ch, kx, ky, kw, kh, c);
        stroke_rect(buf, cw, ch, kx, ky + 1, kw, kh - 2, c);
        for dx in [4, 9, 14, 18] {
            fill_rect(buf, cw, ch, kx + dx, ky + 4, 2, 2, c);
        }
        fill_rect(buf, cw, ch, kx + 6, ky + 9, 12, 2, c);
        let vy = ky + kh + 4;
        draw_line(buf, cw, ch, (cx - 5) as f32, vy as f32, cx as f32, (vy + 5) as f32, c, 1.8);
        draw_line(buf, cw, ch, (cx + 5) as f32, vy as f32, cx as f32, (vy + 5) as f32, c, 1.8);
    }
}

fn draw_line(buf: &mut [u8], cw: i32, ch: i32, x0: f32, y0: f32, x1: f32, y1: f32, c: Color, thick: f32) {
    let min_x = (x0.min(x1) - thick).floor().max(0.0) as i32;
    let max_x = (x0.max(x1) + thick).ceil().min((cw - 1) as f32) as i32;
    let min_y = (y0.min(y1) - thick).floor().max(0.0) as i32;
    let max_y = (y0.max(y1) + thick).ceil().min((ch - 1) as f32) as i32;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len_sq = (dx * dx + dy * dy).max(0.0001);
    let half = thick * 0.5;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let t = (((px as f32 - x0) * dx + (py as f32 - y0) * dy) / len_sq).clamp(0.0, 1.0);
            let qx = x0 + t * dx;
            let qy = y0 + t * dy;
            let d = ((px as f32 - qx).powi(2) + (py as f32 - qy).powi(2)).sqrt();
            let cov = (half + 0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_px(buf, cw, px, py, c, cov);
            }
        }
    }
}

fn blend_px(buf: &mut [u8], cw: i32, x: i32, y: i32, c: Color, cov: f32) {
    let a = cov.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let off = (y * cw + x) as usize * 4;
    if off + 4 > buf.len() {
        return;
    }
    let inv = 1.0 - a;
    buf[off] = (buf[off] as f32 * inv + c.b as f32 * a).round() as u8;
    buf[off + 1] = (buf[off + 1] as f32 * inv + c.g as f32 * a).round() as u8;
    buf[off + 2] = (buf[off + 2] as f32 * inv + c.r as f32 * a).round() as u8;
    buf[off + 3] = 255;
}
