use std::collections::HashMap;
use std::ffi::CString;
use std::fs::File;
use std::io::Write;
use std::os::fd::FromRawFd;

pub const KEY_BACKSPACE: u32 = 14;
pub const KEY_ENTER: u32 = 28;
pub const KEY_SPACE: u32 = 57;

const EN_PAIRS: &[(char, char, u32)] = &[
    ('q', 'Q', 16),
    ('w', 'W', 17),
    ('e', 'E', 18),
    ('r', 'R', 19),
    ('t', 'T', 20),
    ('y', 'Y', 21),
    ('u', 'U', 22),
    ('i', 'I', 23),
    ('o', 'O', 24),
    ('p', 'P', 25),
    ('a', 'A', 30),
    ('s', 'S', 31),
    ('d', 'D', 32),
    ('f', 'F', 33),
    ('g', 'G', 34),
    ('h', 'H', 35),
    ('j', 'J', 36),
    ('k', 'K', 37),
    ('l', 'L', 38),
    ('z', 'Z', 44),
    ('x', 'X', 45),
    ('c', 'C', 46),
    ('v', 'V', 47),
    ('b', 'B', 48),
    ('n', 'N', 49),
    ('m', 'M', 50),
];

const EXTRA_CHARS: &str = "йцукенгшщзхъфывапролджэячсмитьбю.ЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮ0123456789!@#$%^&*()-_=+[]{};:'\",<>?/\\|~";

pub struct Keymap {
    by_char: HashMap<char, (u32, bool)>,
    pub text: String,
}

fn keysym_for(c: char) -> String {
    match c {
        ' ' => "space".to_string(),
        '\n' => "Return".to_string(),
        '!' => "exclam".to_string(),
        '@' => "at".to_string(),
        '#' => "numbersign".to_string(),
        '$' => "dollar".to_string(),
        '%' => "percent".to_string(),
        '^' => "asciicircum".to_string(),
        '&' => "ampersand".to_string(),
        '*' => "asterisk".to_string(),
        '(' => "parenleft".to_string(),
        ')' => "parenright".to_string(),
        '-' => "minus".to_string(),
        '_' => "underscore".to_string(),
        '=' => "equal".to_string(),
        '+' => "plus".to_string(),
        '[' => "bracketleft".to_string(),
        ']' => "bracketright".to_string(),
        '{' => "braceleft".to_string(),
        '}' => "braceright".to_string(),
        ';' => "semicolon".to_string(),
        ':' => "colon".to_string(),
        '\'' => "apostrophe".to_string(),
        '"' => "quotedbl".to_string(),
        ',' => "comma".to_string(),
        '.' => "period".to_string(),
        '<' => "less".to_string(),
        '>' => "greater".to_string(),
        '?' => "question".to_string(),
        '/' => "slash".to_string(),
        '\\' => "backslash".to_string(),
        '|' => "bar".to_string(),
        '~' => "asciitilde".to_string(),
        ch if ch.is_ascii_alphanumeric() => ch.to_string(),
        ch => format!("U{:04X}", ch as u32),
    }
}

impl Keymap {
    pub fn build() -> Self {
        let mut by_char = HashMap::new();
        let mut kc = String::new();
        let mut syms = String::new();

        kc.push_str("    minimum = 8;\n    maximum = 255;\n");
        kc.push_str(&format!("    <K{KEY_BACKSPACE}> = {};\n", KEY_BACKSPACE + 8));
        kc.push_str(&format!("    <K{KEY_ENTER}> = {};\n", KEY_ENTER + 8));
        kc.push_str(&format!("    <K{KEY_SPACE}> = {};\n", KEY_SPACE + 8));
        kc.push_str("    <LFSH> = 50;\n");

        syms.push_str(&format!("    key <K{KEY_BACKSPACE}> {{ [ BackSpace ] }};\n"));
        syms.push_str(&format!("    key <K{KEY_ENTER}> {{ [ Return ] }};\n"));
        syms.push_str(&format!("    key <K{KEY_SPACE}> {{ [ space ] }};\n"));
        syms.push_str("    key <LFSH> { [ Shift_L ] };\n");
        syms.push_str("    modifier_map Shift { <LFSH> };\n");

        for &(lo, hi, code) in EN_PAIRS {
            by_char.insert(lo, (code, false));
            by_char.insert(hi, (code, true));
            kc.push_str(&format!("    <K{code}> = {};\n", code + 8));
            syms.push_str(&format!(
                "    key <K{code}> {{ [ {}, {} ] }};\n",
                keysym_for(lo),
                keysym_for(hi)
            ));
        }

        let mut next_code: u32 = 88;
        for ch in EXTRA_CHARS.chars() {
            if by_char.contains_key(&ch) {
                continue;
            }
            while matches!(next_code, 96..=119 | 125..=130) {
                next_code += 1;
            }
            if next_code > 246 {
                break;
            }
            let code = next_code;
            next_code += 1;
            by_char.insert(ch, (code, false));
            kc.push_str(&format!("    <K{code}> = {};\n", code + 8));
            syms.push_str(&format!("    key <K{code}> {{ [ {} ] }};\n", keysym_for(ch)));
        }

        let text = format!(
            "xkb_keymap {{\n\
xkb_keycodes \"yami_kbd\" {{\n{kc}}};\n\
xkb_types \"complete\" {{ include \"complete\" }};\n\
xkb_compatibility \"complete\" {{ include \"complete\" }};\n\
xkb_symbols \"yami_kbd\" {{\n    name[Group1]=\"yami-kbd\";\n{syms}}};\n\
}};\n\0"
        );

        Self { by_char, text }
    }

    pub fn lookup(&self, ch: char) -> Option<(u32, bool)> {
        self.by_char.get(&ch).copied()
    }

    pub fn to_memfd(&self) -> Option<(File, u32)> {
        let name = CString::new("yami-kbd-keymap").ok()?;
        let fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return None;
        }
        let mut file = unsafe { File::from_raw_fd(fd) };
        let bytes = self.text.as_bytes();
        file.write_all(bytes).ok()?;
        let len = bytes.len() as u32;
        Some((file, len))
    }
}
