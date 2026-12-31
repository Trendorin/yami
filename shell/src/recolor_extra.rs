// Дополнительные опциональные темы программ (recolor.rs): alacritty, fuzzel, tmux, nvim, zed,
// vscode, yazi, bat, discord, telegram, spicetify. Каждая строго по выбору в themeApps: отдельный
// файл темы рядом с конфигом (или готовая тема, которую пользователь сам выбирает в программе),
// а в чужой конфиг — максимум одна помеченная строка подключения, которая чисто уходит при выключении.

use crate::recolor::*;
use std::path::{Path, PathBuf};

const MARK_HASH: &str = "# yami: palette (settings → color → apps)";
const MARK_LINE_ALACRITTY: &str = "import = [\"~/.config/alacritty/yami-colors.toml\"]";
const MARK_LINE_FUZZEL: &str = "include=~/.config/fuzzel/yami-colors.ini";
const MARK_LINE_TMUX: &str = "source-file -q ~/.config/tmux/yami-colors.conf";

/// убрать помеченный блок подключения из текстового конфига, оставляя строки пользователя нетронутыми
pub fn detach_marked(text: &str, needle: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut skip_section = false;
    for l in lines_of(text) {
        let t = l.trim();
        if t == MARK_HASH {
            skip_section = true;
            continue;
        }
        if t == needle || t.contains(needle) {
            skip_section = false;
            continue;
        }
        if skip_section && t.starts_with('[') && t.ends_with(']') {
            continue;
        }
        skip_section = false;
        out.push(l);
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    if out.is_empty() { String::new() } else { out.join("\n") + "\n" }
}

fn attach_block(path: &Path, needle: &str, block: &str) -> Res {
    let cur = read_lossy(path).unwrap_or_default();
    if cur.lines().any(|l| l.contains(needle)) {
        return Ok(());
    }
    let clean = cur.trim_end_matches('\n');
    let next = if clean.is_empty() { format!("{block}\n") } else { format!("{clean}\n\n{block}\n") };
    write_keep(path, &next)
}

fn detach_file(path: &Path, needle: &str, extra: &Path) -> Res {
    let _ = std::fs::remove_file(extra);
    if path.exists() {
        let cur = read_lossy(path)?;
        if cur.contains(needle) || cur.contains(MARK_HASH) {
            let next = detach_marked(&cur, needle);
            write_keep(path, &next)?;
        }
    }
    Ok(())
}

/// rgba-строка `#rrggbbaa`
fn hex_a(hex: &str, alpha: f32) -> String {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{}{:02x}", hex.trim_end(), a)
}

fn rgb_csv(hex: &str) -> String {
    let (r, g, b) = rgb(hex);
    format!("{r}, {g}, {b}")
}

/// alacritty: ~/.config/alacritty/yami-colors.toml + строка import в alacritty.toml
pub fn alacritty(cx: &Cx, p: &P) -> Res {
    let dir = cx.cfg.join("alacritty");
    let cfg = dir.join("alacritty.toml");
    let col = dir.join("yami-colors.toml");
    if !cx.on("alacritty") {
        return detach_file(&cfg, "yami-colors.toml", &col);
    }
    if !which("alacritty") && !dir.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir)?;
    let body = format!(
        "# yami: written by {WHO}\n\
[colors.primary]\n\
background = \"{}\"\n\
foreground = \"{}\"\n\
\n\
[colors.cursor]\n\
text = \"{}\"\n\
cursor = \"{}\"\n\
\n\
[colors.selection]\n\
text = \"{}\"\n\
background = \"{}\"\n\
\n\
[colors.normal]\n\
black = \"{}\"\nred = \"{}\"\ngreen = \"{}\"\nyellow = \"{}\"\nblue = \"{}\"\nmagenta = \"{}\"\ncyan = \"{}\"\nwhite = \"{}\"\n\
\n\
[colors.bright]\n\
black = \"{}\"\nred = \"{}\"\ngreen = \"{}\"\nyellow = \"{}\"\nblue = \"{}\"\nmagenta = \"{}\"\ncyan = \"{}\"\nwhite = \"{}\"\n",
        p.g("bg"),
        p.g("text"),
        p.g("bg"),
        p.g("accent"),
        p.g("textHi"),
        p.g("selection"),
        p.g("color0"),
        p.g("color1"),
        p.g("color2"),
        p.g("color3"),
        p.g("color4"),
        p.g("color5"),
        p.g("color6"),
        p.g("color7"),
        p.g("color8"),
        p.g("color9"),
        p.g("color10"),
        p.g("color11"),
        p.g("color12"),
        p.g("color13"),
        p.g("color14"),
        p.g("color15"),
    );
    write(&col, &body)?;
    let line = if cx.cfg == cx.home.join(".config") {
        MARK_LINE_ALACRITTY.to_string()
    } else {
        format!("import = [\"{}\"]", col.display())
    };
    attach_block(&cfg, "yami-colors.toml", &format!("{MARK_HASH}\n[general]\n{line}"))
}

/// fuzzel: ~/.config/fuzzel/yami-colors.ini + include в fuzzel.ini
pub fn fuzzel(cx: &Cx, p: &P) -> Res {
    let dir = cx.cfg.join("fuzzel");
    let cfg = dir.join("fuzzel.ini");
    let col = dir.join("yami-colors.ini");
    if !cx.on("fuzzel") {
        return detach_file(&cfg, "yami-colors.ini", &col);
    }
    if !which("fuzzel") && !dir.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir)?;
    let h = |k: &str, a: &str| format!("{}{a}", p.g(k).trim_start_matches('#'));
    let body = format!(
        "# yami: written by {WHO}\n\
[colors]\n\
background={}\n\
text={}\n\
prompt={}\n\
placeholder={}\n\
input={}\n\
match={}\n\
selection={}\n\
selection-text={}\n\
selection-match={}\n\
border={}\n",
        h("panel", "f2"),
        h("text", "ff"),
        h("accent", "ff"),
        h("textFaint", "ff"),
        h("textHi", "ff"),
        h("bright", "ff"),
        h("selection", "ff"),
        h("textHi", "ff"),
        h("bright", "ff"),
        h("border", "ff"),
    );
    write(&col, &body)?;
    let line = if cx.cfg == cx.home.join(".config") {
        MARK_LINE_FUZZEL.to_string()
    } else {
        format!("include={}", col.display())
    };
    attach_block(&cfg, "yami-colors.ini", &format!("{MARK_HASH}\n[main]\n{line}"))
}

/// tmux: ~/.config/tmux/yami-colors.conf + source-file в tmux.conf
pub fn tmux(cx: &Cx, p: &P) -> Res {
    let dir = cx.cfg.join("tmux");
    let cfg = if dir.join("tmux.conf").exists() || !cx.home.join(".tmux.conf").exists() {
        dir.join("tmux.conf")
    } else {
        cx.home.join(".tmux.conf")
    };
    let col = dir.join("yami-colors.conf");
    if !cx.on("tmux") {
        let _ = detach_file(&dir.join("tmux.conf"), "yami-colors.conf", &col);
        let _ = detach_file(&cx.home.join(".tmux.conf"), "yami-colors.conf", &col);
        return Ok(());
    }
    if !which("tmux") && !dir.is_dir() && !cx.home.join(".tmux.conf").exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir)?;
    let body = format!(
        "# yami: written by {WHO}\n\
set -g status-style \"bg={},fg={}\"\n\
set -g window-status-style \"bg={},fg={}\"\n\
set -g window-status-current-style \"bg={},fg={},bold\"\n\
set -g pane-border-style \"fg={}\"\n\
set -g pane-active-border-style \"fg={}\"\n\
set -g message-style \"bg={},fg={}\"\n\
set -g mode-style \"bg={},fg={}\"\n",
        p.g("panel"),
        p.g("text"),
        p.g("panel"),
        p.g("textDim"),
        p.g("accent"),
        p.g("onAccent"),
        p.g("border"),
        p.g("accent"),
        p.g("surface"),
        p.g("textHi"),
        p.g("selection"),
        p.g("textHi"),
    );
    write(&col, &body)?;
    let line = if cx.cfg == cx.home.join(".config") {
        MARK_LINE_TMUX.to_string()
    } else {
        format!("source-file -q {}", col.display())
    };
    attach_block(&cfg, "yami-colors.conf", &format!("{MARK_HASH}\n{line}"))
}

/// Neovim: отдельный файл colors/yami.lua (:colorscheme yami), конфиг пользователя не трогаем
pub fn nvim(cx: &Cx, p: &P) -> Res {
    let dst = cx.cfg.join("nvim/colors/yami.lua");
    if !cx.on("nvim") {
        let _ = std::fs::remove_file(&dst);
        return Ok(());
    }
    if !which("nvim") && !cx.cfg.join("nvim").is_dir() {
        return Ok(());
    }
    let body = format!(
        "-- yami: written by {WHO} (:colorscheme yami)\n\
vim.cmd('highlight clear')\n\
if vim.fn.exists('syntax_on') == 1 then vim.cmd('syntax reset') end\n\
vim.g.colors_name = 'yami'\n\
vim.o.background = '{}'\n\
local hi = function(g, o) vim.api.nvim_set_hl(0, g, o) end\n\
hi('Normal',       {{ fg = '{}', bg = '{}' }})\n\
hi('NormalFloat',  {{ fg = '{}', bg = '{}' }})\n\
hi('FloatBorder',  {{ fg = '{}', bg = '{}' }})\n\
hi('CursorLine',   {{ bg = '{}' }})\n\
hi('Visual',       {{ bg = '{}' }})\n\
hi('LineNr',       {{ fg = '{}' }})\n\
hi('CursorLineNr', {{ fg = '{}', bold = true }})\n\
hi('StatusLine',   {{ fg = '{}', bg = '{}' }})\n\
hi('StatusLineNC', {{ fg = '{}', bg = '{}' }})\n\
hi('Comment',      {{ fg = '{}', italic = true }})\n\
hi('Keyword',      {{ fg = '{}' }})\n\
hi('Statement',    {{ fg = '{}' }})\n\
hi('String',       {{ fg = '{}' }})\n\
hi('Function',     {{ fg = '{}' }})\n\
hi('Type',         {{ fg = '{}' }})\n\
hi('Number',       {{ fg = '{}' }})\n\
hi('Constant',     {{ fg = '{}' }})\n\
hi('DiagnosticError', {{ fg = '{}' }})\n\
hi('DiagnosticWarn',  {{ fg = '{}' }})\n\
hi('DiagnosticOk',    {{ fg = '{}' }})\n",
        if p.light() { "light" } else { "dark" },
        p.g("text"),
        p.g("bg"),
        p.g("text"),
        p.g("panel"),
        p.g("border"),
        p.g("panel"),
        p.g("surface"),
        p.g("selection"),
        p.g("textFaint"),
        p.g("accent"),
        p.g("text"),
        p.g("panel"),
        p.g("textDim"),
        p.g("bg"),
        p.g("textFaint"),
        p.g("accent"),
        p.g("accent"),
        p.g("color2"),
        p.g("color4"),
        p.g("color3"),
        p.g("bright"),
        p.g("color5"),
        p.g("accent"),
        p.g("warn"),
        p.g("ok"),
    );
    write(&dst, &body)
}

fn zed_theme(p: &P) -> serde_json::Value {
    let mut style = serde_json::Map::new();
    for (k, v) in [
        ("background", p.g("bg")),
        ("surface.background", p.g("panel")),
        ("elevated_surface.background", p.g("surface")),
        ("editor.background", p.g("bg")),
        ("editor.foreground", p.g("text")),
        ("editor.gutter.background", p.g("bg")),
        ("editor.active_line.background", p.g("surface")),
        ("editor.line_number", p.g("textFaint")),
        ("editor.active_line_number", p.g("accent")),
        ("border", p.g("border")),
        ("border.focused", p.g("accent")),
        ("panel.background", p.g("panel")),
        ("tab_bar.background", p.g("panel")),
        ("tab.active_background", p.g("bg")),
        ("tab.inactive_background", p.g("panel")),
        ("status_bar.background", p.g("panel")),
        ("title_bar.background", p.g("panel")),
        ("text", p.g("text")),
        ("text.muted", p.g("textDim")),
        ("text.accent", p.g("accent")),
        ("element.selected", p.g("selection")),
        ("element.hover", p.g("surfaceHi")),
        ("terminal.background", p.g("bg")),
        ("terminal.foreground", p.g("text")),
    ] {
        style.insert(k.into(), serde_json::Value::String(v.into()));
    }
    let mut syntax = serde_json::Map::new();
    for (k, v) in [
        ("comment", p.g("textFaint")),
        ("keyword", p.g("accent")),
        ("string", p.g("color2")),
        ("function", p.g("color4")),
        ("type", p.g("color3")),
        ("number", p.g("bright")),
        ("constant", p.g("color5")),
    ] {
        syntax.insert(k.into(), serde_json::json!({ "color": v }));
    }
    style.insert("syntax".into(), serde_json::Value::Object(syntax));
    serde_json::json!({
        "$schema": "https://zed.dev/schema/themes/v0.2.0.json",
        "name": "YAMI",
        "author": WHO,
        "themes": [{
            "name": "YAMI",
            "appearance": if p.light() { "light" } else { "dark" },
            "style": style,
        }]
    })
}

/// слияние объектов: ключи из generated обновляют base, чужие ключи и поля остаются
fn merge_json_value(base: &mut serde_json::Value, generated: &serde_json::Value) {
    match (base, generated) {
        (serde_json::Value::Object(b), serde_json::Value::Object(g)) => {
            for (k, v) in g {
                match b.get_mut(k) {
                    Some(bv) if bv.is_object() && v.is_object() => merge_json_value(bv, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, g) => *b = g.clone(),
    }
}

/// тема yami вливается в существующий JSON: свои ключи Zed и правки человека (включая
/// вложенные поля вроде syntax.*.font_style, background.appearance, players) остаются
fn merge_zed_theme(existing: &serde_json::Value, generated: &serde_json::Value) -> serde_json::Value {
    let Some(base) = existing.as_object() else { return generated.clone() };
    let mut out = base.clone();
    if let Some(gen) = generated.as_object() {
        for (k, v) in gen {
            if k == "themes" {
                continue;
            }
            match out.get_mut(k) {
                Some(bv) if bv.is_object() && v.is_object() => merge_json_value(bv, v),
                _ => {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
    }
    let gen_themes = generated.get("themes").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    match out.get_mut("themes").and_then(|t| t.as_array_mut()) {
        Some(list) => {
            for g in &gen_themes {
                let name = g.get("name").and_then(|n| n.as_str());
                let found = name.and_then(|n| list.iter_mut().find(|e| e.get("name").and_then(|x| x.as_str()) == Some(n)));
                if let Some(e) = found {
                    merge_json_value(e, g);
                } else {
                    list.push(g.clone());
                }
            }
        }
        None => {
            out.insert("themes".into(), serde_json::Value::Array(gen_themes));
        }
    }
    serde_json::Value::Object(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ZedPlan {
    Write(String),
    BackupAndSkip,
    Skip,
}

fn zed_plan(existing: Option<&str>, generated: &serde_json::Value) -> ZedPlan {
    let Some(old) = existing else {
        return ZedPlan::Write(serde_json::to_string_pretty(generated).unwrap_or_default() + "\n");
    };
    let Ok(old_val) = serde_json::from_str::<serde_json::Value>(old) else {
        // нечитаемый JSON не ломаем: копия рядом, файл остаётся как есть
        return ZedPlan::BackupAndSkip;
    };
    if !old_val.is_object() {
        // валидный, но не объект (массив/строка/null) тоже не во что сливать — не заменяем
        return ZedPlan::BackupAndSkip;
    }
    let merged = merge_zed_theme(&old_val, generated);
    let next = serde_json::to_string_pretty(&merged).unwrap_or_default() + "\n";
    if next == old {
        ZedPlan::Skip
    } else {
        ZedPlan::Write(next)
    }
}

/// копия перед правкой/удалением: если последняя наша копия уже совпадает с файлом,
/// вторую такую же не плодим (повторный запуск на том же негодном JSON)
fn zed_backup(dst: &Path, old: &str) -> Result<(), String> {
    if crate::compcfg::latest_backup(dst).and_then(|b| std::fs::read(b).ok()).is_some_and(|b| b == old.as_bytes()) {
        return Ok(());
    }
    crate::compcfg::backup(dst, old).map(|_| ())
}

/// удалить файл можно только после успешной копии
fn remove_with_backup(path: &Path) -> Result<(), String> {
    match std::fs::read(path) {
        Ok(bytes) => {
            let old = String::from_utf8_lossy(&bytes).into_owned();
            zed_backup(path, &old)?;
            std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Zed: отдельный файл themes/yami.json — выбирается в самом Zed, settings.json не трогаем.
/// В существующий файл тема вливается, а не перезаписывается целиком: свои поля Zed/человека
/// остаются. Прежний файл при изменении — в *.bak-yami-*.
pub fn zed(cx: &Cx, p: &P) -> Res {
    let dst = cx.cfg.join("zed/themes/yami.json");
    if !cx.on("zed") {
        remove_with_backup(&dst).map_err(std::io::Error::other)?;
        return Ok(());
    }
    if !which("zed") && !which("zeditor") && !cx.cfg.join("zed").is_dir() {
        return Ok(());
    }
    let generated = zed_theme(p);
    let existing = match std::fs::read(&dst) {
        Ok(b) => Some(String::from_utf8_lossy(&b).into_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    match zed_plan(existing.as_deref(), &generated) {
        ZedPlan::Skip => Ok(()),
        ZedPlan::BackupAndSkip => {
            let old = existing.as_deref().unwrap_or("");
            zed_backup(&dst, old).map_err(std::io::Error::other)?;
            Ok(())
        }
        ZedPlan::Write(next) => {
            if let Some(old) = existing.as_deref() {
                zed_backup(&dst, old).map_err(std::io::Error::other)?;
            }
            write(&dst, &next)
        }
    }
}

/// VS Code / VSCodium: локальное расширение-тема yami-theme; settings.json пользователя не трогаем
pub fn vscode(cx: &Cx, p: &P) -> Res {
    let roots = [cx.home.join(".vscode/extensions"), cx.home.join(".vscode-oss/extensions"), cx.home.join(".config/VSCodium/extensions")];
    if !cx.on("vscode") {
        for r in &roots {
            let _ = std::fs::remove_dir_all(r.join("yami-theme"));
        }
        return Ok(());
    }
    let pkg = serde_json::json!({
        "name": "yami-theme",
        "displayName": "YAMI",
        "version": "1.0.0",
        "publisher": "yami",
        "engines": { "vscode": "^1.70.0" },
        "contributes": {
            "themes": [{
                "label": "YAMI",
                "uiTheme": if p.light() { "vs" } else { "vs-dark" },
                "path": "./yami-color-theme.json"
            }]
        }
    });
    let mut colors = serde_json::Map::new();
    let sel_a = hex_a(p.g("selection"), 0.85);
    for (k, v) in [
        ("editor.background", p.g("bg")),
        ("editor.foreground", p.g("text")),
        ("editor.lineHighlightBackground", p.g("surface")),
        ("editor.selectionBackground", sel_a.as_str()),
        ("editorCursor.foreground", p.g("accent")),
        ("sideBar.background", p.g("panel")),
        ("sideBar.foreground", p.g("text")),
        ("sideBar.border", p.g("border")),
        ("activityBar.background", p.g("panel")),
        ("activityBar.foreground", p.g("accent")),
        ("statusBar.background", p.g("panel")),
        ("statusBar.foreground", p.g("text")),
        ("titleBar.activeBackground", p.g("panel")),
        ("titleBar.activeForeground", p.g("text")),
        ("panel.background", p.g("panel")),
        ("panel.border", p.g("border")),
        ("tab.activeBackground", p.g("bg")),
        ("tab.inactiveBackground", p.g("panel")),
        ("tab.activeBorderTop", p.g("accent")),
        ("focusBorder", p.g("accent")),
        ("button.background", p.g("accent")),
        ("button.foreground", p.g("onAccent")),
        ("list.activeSelectionBackground", p.g("selection")),
        ("list.hoverBackground", p.g("surfaceHi")),
    ] {
        colors.insert(k.into(), serde_json::Value::String(v.into()));
    }
    let theme = serde_json::json!({
        "name": "YAMI",
        "type": if p.light() { "light" } else { "dark" },
        "colors": colors,
        "tokenColors": [
            { "scope": "comment", "settings": { "foreground": p.g("textFaint") } },
            { "scope": ["keyword", "storage"], "settings": { "foreground": p.g("accent") } },
            { "scope": "string", "settings": { "foreground": p.g("color2") } },
            { "scope": "entity.name.function", "settings": { "foreground": p.g("color4") } },
            { "scope": "entity.name.type", "settings": { "foreground": p.g("color3") } },
            { "scope": "constant.numeric", "settings": { "foreground": p.g("bright") } }
        ]
    });
    let pkg_s = serde_json::to_string_pretty(&pkg).unwrap_or_default() + "\n";
    let theme_s = serde_json::to_string_pretty(&theme).unwrap_or_default() + "\n";
    for r in &roots {
        if r.parent().is_some_and(Path::is_dir) {
            let dir = r.join("yami-theme");
            write(&dir.join("package.json"), &pkg_s)?;
            write(&dir.join("yami-color-theme.json"), &theme_s)?;
        }
    }
    Ok(())
}

/// Yazi: отдельный флейвор flavors/yami.yazi/flavor.toml — пользователь подключает сам в theme.toml
pub fn yazi(cx: &Cx, p: &P) -> Res {
    let dir = cx.cfg.join("yazi/flavors/yami.yazi");
    if !cx.on("yazi") {
        let _ = std::fs::remove_dir_all(&dir);
        return Ok(());
    }
    if !which("yazi") && !cx.cfg.join("yazi").is_dir() {
        return Ok(());
    }
    let body = format!(
        "# yami: written by {WHO} (theme.toml: [flavor] dark = \"yami\")\n\
[mgr]\n\
cwd = {{ fg = \"{}\" }}\n\
hovered = {{ bg = \"{}\", fg = \"{}\" }}\n\
preview_hovered = {{ underline = true }}\n\
border_style = {{ fg = \"{}\" }}\n\
[status]\n\
overall = {{ bg = \"{}\", fg = \"{}\" }}\n\
[mode]\n\
normal_main = {{ bg = \"{}\", fg = \"{}\", bold = true }}\n\
select_main = {{ bg = \"{}\", fg = \"{}\", bold = true }}\n\
[input]\n\
border = {{ fg = \"{}\" }}\n",
        p.g("accent"),
        p.g("selection"),
        p.g("textHi"),
        p.g("border"),
        p.g("panel"),
        p.g("text"),
        p.g("accent"),
        p.g("onAccent"),
        p.g("bright"),
        p.g("onAccent"),
        p.g("accent"),
    );
    write(&dir.join("flavor.toml"), &body)
}

/// bat: отдельная тема ~/.config/bat/themes/yami.tmTheme (bat --theme=yami)
pub fn bat(cx: &Cx, p: &P) -> Res {
    let dst = cx.cfg.join("bat/themes/yami.tmTheme");
    if !cx.on("bat") {
        let _ = std::fs::remove_file(&dst);
        return Ok(());
    }
    if !which("bat") && !which("batcat") && !cx.cfg.join("bat").is_dir() {
        return Ok(());
    }
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\"><dict>\n\
<key>name</key><string>yami</string>\n\
<key>settings</key><array>\n\
<dict><key>settings</key><dict>\n\
<key>background</key><string>{}</string>\n\
<key>foreground</key><string>{}</string>\n\
<key>caret</key><string>{}</string>\n\
<key>selection</key><string>{}</string>\n\
</dict></dict>\n\
<dict><key>scope</key><string>comment</string><key>settings</key><dict><key>foreground</key><string>{}</string></dict></dict>\n\
<dict><key>scope</key><string>keyword</string><key>settings</key><dict><key>foreground</key><string>{}</string></dict></dict>\n\
<dict><key>scope</key><string>string</string><key>settings</key><dict><key>foreground</key><string>{}</string></dict></dict>\n\
<dict><key>scope</key><string>entity.name.function</string><key>settings</key><dict><key>foreground</key><string>{}</string></dict></dict>\n\
<dict><key>scope</key><string>constant.numeric</string><key>settings</key><dict><key>foreground</key><string>{}</string></dict></dict>\n\
</array></dict></plist>\n",
        p.g("bg"),
        p.g("text"),
        p.g("accent"),
        p.g("selection"),
        p.g("textFaint"),
        p.g("accent"),
        p.g("color2"),
        p.g("color4"),
        p.g("bright"),
    );
    write(&dst, &body)
}

fn discord_theme_dirs(cx: &Cx) -> Vec<PathBuf> {
    let mut dirs = vec![
        cx.cfg.join("Vencord/themes"),
        cx.cfg.join("vesktop/themes"),
        cx.cfg.join("equibop/themes"),
        cx.cfg.join("BetterDiscord/themes"),
    ];
    dirs.retain(|d| d.parent().is_some_and(Path::is_dir));
    dirs
}

/// Discord (Vencord, Vesktop, Equibop, BetterDiscord): тема yami.theme.css — включается в клиенте
pub fn discord(cx: &Cx, p: &P) -> Res {
    if !cx.on("discord") {
        for d in discord_theme_dirs(cx) {
            let _ = std::fs::remove_file(d.join("yami.theme.css"));
        }
        return Ok(());
    }
    let dirs = discord_theme_dirs(cx);
    if dirs.is_empty() {
        return Ok(());
    }
    let css = format!(
        "/**\n * @name YAMI\n * @description Generated by {WHO}\n * @author yami\n * @version 1.0\n */\n\
:root {{\n\
  --background-primary: {};\n\
  --background-secondary: {};\n\
  --background-secondary-alt: {};\n\
  --background-tertiary: {};\n\
  --background-floating: {};\n\
  --channeltextarea-background: {};\n\
  --text-normal: {};\n\
  --text-muted: {};\n\
  --brand-experiment: {};\n\
  --brand-experiment-500: {};\n\
  --brand-experiment-560: {};\n\
  --yami-accent-rgb: {};\n\
}}\n",
        p.g("bg"),
        p.g("panel"),
        p.g("surface"),
        p.g("bg"),
        p.g("panel"),
        p.g("codeBg"),
        p.g("text"),
        p.g("textDim"),
        p.g("accent"),
        p.g("accent"),
        p.g("bright"),
        rgb_csv(p.g("accent")),
    );
    for d in dirs {
        write(&d.join("yami.theme.css"), &css)?;
    }
    Ok(())
}

/// Telegram Desktop: палитра ~/.local/share/yami/yami.tdesktop-palette (открывается в Telegram)
pub fn telegram(cx: &Cx, p: &P) -> Res {
    let dst = cx.data.join("yami/yami.tdesktop-palette");
    if !cx.on("telegram") {
        let _ = std::fs::remove_file(&dst);
        return Ok(());
    }
    let body = format!(
        "// yami: written by {WHO}\n\
windowBg: {};\n\
windowFg: {};\n\
windowBgOver: {};\n\
windowBgRipple: {};\n\
windowFgOver: {};\n\
windowSubTextFg: {};\n\
windowBoldFg: {};\n\
windowBgActive: {};\n\
windowFgActive: {};\n\
windowActiveTextFg: {};\n\
activeButtonBg: {};\n\
activeButtonFg: {};\n\
dialogsBg: {};\n\
dialogsBgActive: {};\n\
historyComposeAreaBg: {};\n\
msgInBg: {};\n\
msgOutBg: {};\n",
        p.g("bg"),
        p.g("text"),
        p.g("surface"),
        p.g("surfaceHi"),
        p.g("textHi"),
        p.g("textDim"),
        p.g("textHi"),
        p.g("accent"),
        p.g("onAccent"),
        p.g("bright"),
        p.g("accent"),
        p.g("onAccent"),
        p.g("panel"),
        p.g("selection"),
        p.g("panel"),
        p.g("surface"),
        p.g("selection"),
    );
    write(&dst, &body)
}

/// Spotify (Spicetify): папка темы ~/.config/spicetify/Themes/yami/color.ini (без правки конфига)
pub fn spicetify(cx: &Cx, p: &P) -> Res {
    let dir = cx.cfg.join("spicetify/Themes/yami");
    if !cx.on("spicetify") {
        let _ = std::fs::remove_dir_all(&dir);
        return Ok(());
    }
    if !which("spicetify") && !cx.cfg.join("spicetify").is_dir() {
        return Ok(());
    }
    let h = |k: &str| p.g(k).trim_start_matches('#');
    let body = format!(
        "; yami: written by {WHO} (spicetify config current_theme yami)\n\
[base]\n\
text               = {}\n\
subtext            = {}\n\
main               = {}\n\
sidebar            = {}\n\
player             = {}\n\
card               = {}\n\
shadow             = 000000\n\
selected-row       = {}\n\
button             = {}\n\
button-active      = {}\n\
button-disabled    = {}\n\
tab-active         = {}\n\
notification       = {}\n\
notification-error = {}\n\
misc               = {}\n",
        h("text"),
        h("textDim"),
        h("bg"),
        h("panel"),
        h("panel"),
        h("surface"),
        h("selection"),
        h("accent"),
        h("bright"),
        h("dim"),
        h("surfaceHi"),
        h("ok"),
        h("accent"),
        h("border"),
    );
    write(&dir.join("color.ini"), &body)
}

pub fn apply(cx: &Cx, p: &P) -> Res {
    for step in [alacritty, fuzzel, tmux, nvim, zed, vscode, yazi, bat, discord, telegram, spicetify] {
        let _ = step(cx, p);
    }
    Ok(())
}

pub fn revert(cx: &Cx) {
    let _ = detach_file(&cx.cfg.join("alacritty/alacritty.toml"), "yami-colors.toml", &cx.cfg.join("alacritty/yami-colors.toml"));
    let _ = detach_file(&cx.cfg.join("fuzzel/fuzzel.ini"), "yami-colors.ini", &cx.cfg.join("fuzzel/yami-colors.ini"));
    let _ = detach_file(&cx.cfg.join("tmux/tmux.conf"), "yami-colors.conf", &cx.cfg.join("tmux/yami-colors.conf"));
    let _ = detach_file(&cx.home.join(".tmux.conf"), "yami-colors.conf", &cx.cfg.join("tmux/yami-colors.conf"));
    let _ = std::fs::remove_file(cx.cfg.join("nvim/colors/yami.lua"));
    let _ = remove_with_backup(&cx.cfg.join("zed/themes/yami.json"));
    for r in [cx.home.join(".vscode/extensions"), cx.home.join(".vscode-oss/extensions"), cx.home.join(".config/VSCodium/extensions")] {
        let _ = std::fs::remove_dir_all(r.join("yami-theme"));
    }
    let _ = std::fs::remove_dir_all(cx.cfg.join("yazi/flavors/yami.yazi"));
    let _ = std::fs::remove_file(cx.cfg.join("bat/themes/yami.tmTheme"));
    for d in discord_theme_dirs(cx) {
        let _ = std::fs::remove_file(d.join("yami.theme.css"));
    }
    let _ = std::fs::remove_file(cx.data.join("yami/yami.tdesktop-palette"));
    let _ = std::fs::remove_dir_all(cx.cfg.join("spicetify/Themes/yami"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detach_marked_keeps_user_config_intact() {
        let orig = "[window]\nopacity = 0.9\n\n# yami: palette (settings → color → apps)\n[general]\nimport = [\"~/.config/alacritty/yami-colors.toml\"]\n";
        assert_eq!(detach_marked(orig, "yami-colors.toml"), "[window]\nopacity = 0.9\n");
    }

    #[test]
    fn zed_merge_preserves_user_fields_and_updates_palette() {
        let p = derive("#c4161c", 1.0, false);
        let gen = zed_theme(&p);
        let user = serde_json::json!({
            "$schema": "old",
            "name": "YAMI",
            "author": "old",
            "my_top": {"keep": true},
            "themes": [{
                "name": "YAMI",
                "appearance": "dark",
                "style": {
                    "background": "#000000",
                    "background.appearance": "transparent",
                    "border.variant": "#123456",
                    "syntax": {
                        "comment": {"color": "#000000", "font_style": "italic"},
                        "comment.doc": {"color": "#abcdef"}
                    },
                    "players": [{"cursor": "#ffffff"}]
                },
                "my_theme_key": 1
            }, {
                "name": "Other",
                "appearance": "light",
                "style": {"background": "#ffffff"}
            }]
        });
        let old_text = serde_json::to_string_pretty(&user).unwrap() + "\n";
        let ZedPlan::Write(next) = zed_plan(Some(&old_text), &gen) else { panic!("expected write") };
        let v: serde_json::Value = serde_json::from_str(&next).unwrap();
        assert_eq!(v["my_top"]["keep"], true);
        let th = &v["themes"][0];
        assert_eq!(th["my_theme_key"], 1);
        assert_eq!(th["appearance"], "dark");
        let st = &th["style"];
        assert_eq!(st["background"], p.g("bg"));
        assert_eq!(st["border.focused"], p.g("accent"));
        assert_eq!(st["background.appearance"], "transparent");
        assert_eq!(st["border.variant"], "#123456");
        assert_eq!(st["syntax"]["comment"]["color"], p.g("textFaint"));
        assert_eq!(st["syntax"]["comment"]["font_style"], "italic");
        assert_eq!(st["syntax"]["comment.doc"]["color"], "#abcdef");
        assert_eq!(st["players"][0]["cursor"], "#ffffff");
        assert_eq!(v["themes"][1]["name"], "Other");
        assert_eq!(v["themes"][1]["style"]["background"], "#ffffff");
        // повторный прогон — без изменений
        assert_eq!(zed_plan(Some(&next), &gen), ZedPlan::Skip);
        // битый JSON и валидный не-объект не перезаписываются, а откладываются копией
        assert_eq!(zed_plan(Some("{not json"), &gen), ZedPlan::BackupAndSkip);
        assert_eq!(zed_plan(Some("[]"), &gen), ZedPlan::BackupAndSkip);
        assert_eq!(zed_plan(Some("\"text\""), &gen), ZedPlan::BackupAndSkip);
        assert_eq!(zed_plan(Some("null"), &gen), ZedPlan::BackupAndSkip);
        assert!(matches!(zed_plan(None, &gen), ZedPlan::Write(_)));
    }

    #[test]
    fn zed_backup_dedupes_and_removal_keeps_a_copy() {
        let d = std::env::temp_dir().join(format!("yami-zed-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let dir = d.join("themes");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("yami.json");
        let backups = || -> Vec<PathBuf> {
            let pref = "yami.json.bak-yami-";
            let mut v: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(pref))).collect();
            v.sort();
            v
        };
        let bad = "{not json\n";
        std::fs::write(&f, bad).unwrap();
        // повторный запуск на том же битом файле не плодит одинаковые копии
        zed_backup(&f, bad).unwrap();
        zed_backup(&f, bad).unwrap();
        assert_eq!(backups().len(), 1);
        zed_backup(&f, "{other").unwrap();
        assert_eq!(backups().len(), 2);
        // выключение/откат удаляет только после успешной копии
        remove_with_backup(&f).unwrap();
        assert!(!f.exists());
        assert!(backups().iter().any(|b| std::fs::read_to_string(b).unwrap() == bad));
        remove_with_backup(&f).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
