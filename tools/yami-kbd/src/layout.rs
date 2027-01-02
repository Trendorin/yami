#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    En,
    Ru,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Alpha,
    Symbols,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyAction {
    Char(char),
    Backspace,
    Enter,
    Space,
    Shift,
    ToggleLayout,
    ToggleMode,
    Hide,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyStyle {
    Normal,
    Modifier,
    Accent,
}

#[derive(Clone, Debug)]
pub struct KeyDef {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub label: String,
    pub action: KeyAction,
    pub style: KeyStyle,
    pub active: bool,
}

impl KeyDef {
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

fn upper_char(c: char) -> char {
    c.to_uppercase().next().unwrap_or(c)
}

fn push_char_row(
    keys: &mut Vec<KeyDef>,
    chars: &str,
    shift: bool,
    x0: i32,
    total_w: i32,
    y: i32,
    h: i32,
    gap: i32,
) {
    let n = chars.chars().count() as i32;
    if n == 0 {
        return;
    }
    let avail = total_w - gap * (n - 1);
    let base_w = avail / n;
    let rem = avail % n;
    let mut cx = x0;
    for (i, ch) in chars.chars().enumerate() {
        let w = base_w + if (i as i32) < rem { 1 } else { 0 };
        let out = if shift { upper_char(ch) } else { ch };
        keys.push(KeyDef {
            x: cx,
            y,
            w,
            h,
            label: out.to_string(),
            action: KeyAction::Char(out),
            style: KeyStyle::Normal,
            active: false,
        });
        cx += w + gap;
    }
}

pub fn build_keys(width: i32, height: i32, layout: Layout, mode: Mode, shift: bool, _lang: [u8; 2]) -> Vec<KeyDef> {
    let pad_x = 12;
    let pad_y = 10;
    let gap = 6;
    let inner_w = (width - pad_x * 2).max(100);
    let inner_h = (height - pad_y * 2).max(80);
    let rows = 4;
    let row_h = (inner_h - gap * (rows - 1)) / rows;
    let mut keys = Vec::with_capacity(56);

    match mode {
        Mode::Alpha => match layout {
            Layout::En => {
                push_char_row(&mut keys, "qwertyuiop", shift, pad_x, inner_w, pad_y, row_h, gap);
                let r2_pad = inner_w / 22;
                push_char_row(
                    &mut keys,
                    "asdfghjkl",
                    shift,
                    pad_x + r2_pad,
                    inner_w - r2_pad * 2,
                    pad_y + (row_h + gap),
                    row_h,
                    gap,
                );
                let y3 = pad_y + 2 * (row_h + gap);
                let side_w = (inner_w as f32 * 0.13) as i32;
                let mid_w = inner_w - side_w * 2 - gap * 2;
                keys.push(KeyDef {
                    x: pad_x,
                    y: y3,
                    w: side_w,
                    h: row_h,
                    label: "shift".to_string(),
                    action: KeyAction::Shift,
                    style: KeyStyle::Modifier,
                    active: shift,
                });
                push_char_row(&mut keys, "zxcvbnm", shift, pad_x + side_w + gap, mid_w, y3, row_h, gap);
                keys.push(KeyDef {
                    x: pad_x + side_w + gap + mid_w + gap,
                    y: y3,
                    w: side_w,
                    h: row_h,
                    label: "del".to_string(),
                    action: KeyAction::Backspace,
                    style: KeyStyle::Modifier,
                    active: false,
                });
            }
            Layout::Ru => {
                push_char_row(&mut keys, "йцукенгшщзхъ", shift, pad_x, inner_w, pad_y, row_h, gap);
                let r2_pad = inner_w / 28;
                push_char_row(
                    &mut keys,
                    "фывапролджэ",
                    shift,
                    pad_x + r2_pad,
                    inner_w - r2_pad * 2,
                    pad_y + (row_h + gap),
                    row_h,
                    gap,
                );
                let y3 = pad_y + 2 * (row_h + gap);
                let side_w = (inner_w as f32 * 0.12) as i32;
                let mid_w = inner_w - side_w * 2 - gap * 2;
                keys.push(KeyDef {
                    x: pad_x,
                    y: y3,
                    w: side_w,
                    h: row_h,
                    label: "shift".to_string(),
                    action: KeyAction::Shift,
                    style: KeyStyle::Modifier,
                    active: shift,
                });
                push_char_row(&mut keys, "ячсмитьбю", shift, pad_x + side_w + gap, mid_w, y3, row_h, gap);
                keys.push(KeyDef {
                    x: pad_x + side_w + gap + mid_w + gap,
                    y: y3,
                    w: side_w,
                    h: row_h,
                    label: "del".to_string(),
                    action: KeyAction::Backspace,
                    style: KeyStyle::Modifier,
                    active: false,
                });
            }
        },
        Mode::Symbols => {
            push_char_row(&mut keys, "1234567890", false, pad_x, inner_w, pad_y, row_h, gap);
            push_char_row(
                &mut keys,
                "!@#$%^&*()-_=+",
                false,
                pad_x,
                inner_w,
                pad_y + (row_h + gap),
                row_h,
                gap,
            );
            let y3 = pad_y + 2 * (row_h + gap);
            let del_w = (inner_w as f32 * 0.11) as i32;
            let sym_w = inner_w - del_w - gap;
            push_char_row(
                &mut keys,
                "[]{};:'\"<>?/\\|~",
                false,
                pad_x,
                sym_w,
                y3,
                row_h,
                gap,
            );
            keys.push(KeyDef {
                x: pad_x + sym_w + gap,
                y: y3,
                w: del_w,
                h: row_h,
                label: "del".to_string(),
                action: KeyAction::Backspace,
                style: KeyStyle::Modifier,
                active: false,
            });
        }
    }

    let y4 = pad_y + 3 * (row_h + gap);
    let w_lang = 92;
    let w_mode = 92;
    let w_punct = 68;
    let w_enter = 152;
    let w_hide = 92;
    let fixed = w_lang + w_mode + w_punct * 2 + w_enter + w_hide + gap * 6;
    let w_space = (inner_w - fixed).max(160);
    let mut cx = pad_x;

    let lang_label = match layout {
        Layout::En => "EN",
        Layout::Ru => "RU",
    };
    let mode_label = match mode {
        Mode::Alpha => "123",
        Mode::Symbols => "ABC",
    };

    let bottom: [(&str, i32, KeyAction, KeyStyle, bool); 7] = [
        (lang_label, w_lang, KeyAction::ToggleLayout, KeyStyle::Modifier, layout == Layout::Ru),
        (mode_label, w_mode, KeyAction::ToggleMode, KeyStyle::Modifier, mode == Mode::Symbols),
        (",", w_punct, KeyAction::Char(','), KeyStyle::Normal, false),
        ("space", w_space, KeyAction::Space, KeyStyle::Normal, false),
        (".", w_punct, KeyAction::Char('.'), KeyStyle::Normal, false),
        ("enter", w_enter, KeyAction::Enter, KeyStyle::Accent, false),
        ("", w_hide, KeyAction::Hide, KeyStyle::Modifier, false),
    ];

    for (lbl, w, action, style, active) in bottom {
        keys.push(KeyDef {
            x: cx,
            y: y4,
            w,
            h: row_h,
            label: lbl.to_string(),
            action,
            style,
            active,
        });
        cx += w + gap;
    }

    keys
}
