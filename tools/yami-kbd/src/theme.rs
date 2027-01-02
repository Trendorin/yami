use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let h = s.trim().strip_prefix('#').unwrap_or(s.trim());
        if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        Some(Self::rgb(r, g, b))
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let u = t.clamp(0.0, 1.0);
        let r = (self.r as f32 * (1.0 - u) + other.r as f32 * u).round() as u8;
        let g = (self.g as f32 * (1.0 - u) + other.g as f32 * u).round() as u8;
        let b = (self.b as f32 * (1.0 - u) + other.b as f32 * u).round() as u8;
        Self::rgb(r, g, b)
    }

    pub fn to_argb_bytes(self) -> [u8; 4] {
        [self.b, self.g, self.r, self.a]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub accent: Color,
    pub bg: Color,
    pub panel: Color,
    pub surface: Color,
    pub surface_hi: Color,
    pub border: Color,
    pub text: Color,
    pub text_dim: Color,
    pub on_accent: Color,
    pub pixel: bool,
    pub lang: [u8; 2],
}

impl Default for Theme {
    fn default() -> Self {
        let accent = Color::rgb(0xc4, 0x16, 0x1c);
        let bg = Color::rgb(0x0f, 0x08, 0x08);
        let panel = Color::rgb(0x18, 0x0d, 0x0d);
        let surface = Color::rgb(0x24, 0x13, 0x14);
        let border = Color::rgb(0x4c, 0x10, 0x12);
        let text = Color::rgb(0xe9, 0xdb, 0xda);
        Self {
            accent,
            bg,
            panel,
            surface,
            surface_hi: surface.mix(text, 0.12),
            border,
            text,
            text_dim: text.mix(bg, 0.45),
            on_accent: Color::rgb(0xff, 0xff, 0xff),
            pixel: true,
            lang: *b"ru",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileStamp {
    modified: Option<SystemTime>,
    len: u64,
    ino: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeStamp {
    palette: Option<FileStamp>,
    shell: Option<FileStamp>,
}

fn file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    Some(FileStamp {
        modified: meta.modified().ok(),
        len: meta.len(),
        ino: meta.ino(),
    })
}

fn shell_config_path() -> Option<PathBuf> {
    let cfg = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(cfg.join("yami/shell.json"))
}

fn shell_prefs() -> (bool, [u8; 2]) {
    let mut pixel = true;
    let mut lang = *b"ru";
    if let Some(path) = shell_config_path() {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(p) = val.get("preset").and_then(|v| v.as_str()) {
                    pixel = p != "plain";
                }
                if let Some(l) = val.get("lang").and_then(|v| v.as_str()) {
                    let b = l.as_bytes();
                    if b.len() >= 2 {
                        lang = [b[0].to_ascii_lowercase(), b[1].to_ascii_lowercase()];
                    }
                }
            }
        }
    }
    (pixel, lang)
}

pub fn theme_stamp() -> ThemeStamp {
    ThemeStamp {
        palette: palette_path().as_deref().and_then(file_stamp),
        shell: shell_config_path().as_deref().and_then(file_stamp),
    }
}

fn palette_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(base.join("yami/palette.json"))
}

fn parse_map(raw: &str) -> HashMap<String, Color> {
    let mut map = HashMap::new();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
        if let Some(obj) = val.as_object() {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    if let Some(c) = Color::from_hex(s) {
                        map.insert(k.clone(), c);
                    }
                }
            }
            if !map.is_empty() {
                return map;
            }
        }
    }
    for line in raw.lines() {
        let trimmed = line.trim();
        let parts = trimmed
            .split_once('=')
            .or_else(|| trimmed.split_once(':'));
        if let Some((k, v)) = parts {
            let key = k.trim();
            let tok = v.split_whitespace().next().unwrap_or("");
            if let Some(c) = Color::from_hex(tok) {
                map.insert(key.to_string(), c);
            }
        }
    }
    map
}

fn from_map(map: &HashMap<String, Color>) -> Theme {
    let d = Theme::default();
    let accent = *map.get("accent").unwrap_or(&d.accent);
    let bg = *map.get("bg").unwrap_or(&d.bg);
    let panel = *map.get("panel").unwrap_or(&d.panel);
    let surface = *map.get("surface").unwrap_or(&d.surface);
    let border = *map.get("border").unwrap_or(&d.border);
    let text = *map.get("text").unwrap_or(&d.text);
    let surface_hi = map
        .get("surfaceHi")
        .copied()
        .unwrap_or_else(|| surface.mix(accent, 0.24));
    let text_dim = map
        .get("textDim")
        .copied()
        .unwrap_or_else(|| text.mix(bg, 0.45));
    let lum = (0.299 * accent.r as f32 + 0.587 * accent.g as f32 + 0.114 * accent.b as f32) / 255.0;
    let on_accent = map.get("onAccent").copied().unwrap_or_else(|| {
        if lum > 0.62 {
            Color::rgb(0x0b, 0x09, 0x09)
        } else {
            Color::rgb(0xff, 0xff, 0xff)
        }
    });
    let (pixel, lang) = shell_prefs();
    Theme {
        accent,
        bg,
        panel,
        surface,
        surface_hi,
        border,
        text,
        text_dim,
        on_accent,
        pixel,
        lang,
    }
}

pub fn load_theme() -> Theme {
    if let Some(path) = palette_path() {
        if let Ok(raw) = fs::read_to_string(path) {
            let map = parse_map(&raw);
            if !map.is_empty() {
                return from_map(&map);
            }
        }
    }
    if let Ok(out) = Command::new("yami").args(["palette", "show"]).output() {
        if out.status.success() {
            let raw = String::from_utf8_lossy(&out.stdout);
            let map = parse_map(&raw);
            if !map.is_empty() {
                return from_map(&map);
            }
        }
    }
    let (pixel, lang) = shell_prefs();
    let mut t = Theme::default();
    t.pixel = pixel;
    t.lang = lang;
    t
}
