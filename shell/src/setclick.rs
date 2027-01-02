// Настройки: что делает щелчок (Act::S…) — меняет Settings и применяет (settings_changed);
// вкладкам со своими файлами — их обработчики (обои, клавиши, обновления).

use crate::app::{App, Msg, SKind};
use crate::config::Widget;
use crate::settings::cycle;
use crate::theme::{parse_hex, PRESETS};
use crate::ui::Act;
use crate::widgets::{self, ALIGNS, ANIMS, CLOCK_STYLES, COLORS, PLATE_SHADOWS, PLATE_SHAPES, PLATE_TONES, SIZES, SOURCES};

impl App {
    /// клики внутри настроек; true — обработано
    pub fn settings_click(&mut self, a: &Act) -> bool {
        if self.welcome_click(a) || self.anim_click(a) {
            return true;
        }
        if let Act::SCycle(k) = a {
            if self.cut_click(k) {
                return true;
            }
        }
        let s = &mut self.st.set;
        match a {
            Act::WPlain(plain) => {
                if (s.preset == "plain") != *plain {
                    self.settings_click(&Act::SCycle("preset"));
                }
            }
            Act::STab(id) => {
                let id = crate::settings::find(id).map_or(*id, |t| t.id);
                self.st.stab = id;
                self.st.sglow = None;
                self.search_close();
                self.st.field_focus = None;
                self.st.dial_pick = None;
                self.st.wifi_target.clear();
                self.st.wifi_pass.wipe();
                self.keys_capture(None);
                self.tab_probe();
            }
            Act::SHit(tab, y) => {
                self.settings_click(&Act::STab(tab));
                crate::setsearch::go(&mut self.st, tab, *y);
            }
            Act::News(a) => self.news_click(*a),
            Act::Logs(a) => self.logs_click(*a),
            Act::FPick(id) => self.dial_pick(*id),
            Act::FSet(n) => self.dial_set(n.clone()),
            Act::FStyle(d) => self.dial_style(*d),
            Act::FAdd => {
                let to = self.st.dial_pick.as_ref().map(|p| p.target);
                self.font_add(to);
            }
            Act::FGet => self.font_get(),
            Act::FAsk(n) => self.st.font_ask = n.clone(),
            Act::FDel(n) => self.font_del(n),
            Act::FClose => self.dial_close(),
            Act::SSetAsk(n) => self.st.sets_ask = (!n.is_empty()).then(|| n.clone()),
            Act::SSetDel(n) => self.sets_del(n),
            Act::SIconTone(n) => {
                s.icon_tint = n != "own";
                if s.icon_tint {
                    s.icon_tone = n.clone();
                }
                self.settings_changed();
                self.sets_redraw();
            }
            Act::SPreset(i) => {
                s.palette = PRESETS[*i].id.into();
                s.accent.clear();
                // цвет выбран руками: обои его больше не перекрашивают
                s.wall_accent = false;
                self.st.hex.set(&format!("#{:06x}", PRESETS[*i].accent));
                self.settings_changed();
            }
            Act::SWs(k, d) => self.ws_set(k, *d),
            Act::SWsComp(k) => self.ws_comp(k),
            Act::SNum(k, d) if k.starts_with("font_") => self.font_step(k, *d),
            Act::SNum(k, d) => {
                s.step_num(k, *d);
                self.settings_changed();
                // отступы уведомлений и OSD: поверхность создаётся заново на новом месте
                match *k {
                    "notif_offset" => self.renew_notif(SKind::Notifs),
                    "osd_offset" => self.renew_notif(SKind::Osd),
                    _ => {}
                }
            }
            Act::STplToggle(i) => {
                if let Some(f) = self.st.restyle.tpls.get(*i).map(|t| t.file.clone()) {
                    match s.templates_off.iter().position(|x| *x == f) {
                        Some(k) => drop(s.templates_off.remove(k)),
                        None => s.templates_off.push(f),
                    }
                    // recolor читает настройки с диска
                    self.save_now();
                    self.templates_run(None);
                }
            }
            Act::SCtlTile(k) => {
                let l = &mut self.st.set.control_tiles;
                if let Some(i) = l.iter().position(|x| x == k) {
                    l.remove(i);
                } else if l.len() < crate::control::MAX {
                    l.push(k.to_string());
                }
                self.settings_changed();
            }
            Act::STplAdd(i) => {
                if crate::catalog::add(*i) {
                    self.templates_run(None);
                }
            }
            Act::STplForce(i) => {
                if let Some(f) = self.st.restyle.tpls.get(*i).map(|t| t.file.clone()) {
                    self.templates_run(Some(f));
                }
            }
            Act::SThemeApp(id) => {
                let on = !s.theme_enabled(id);
                s.set_theme_app(id, on);
                self.settings_changed();
                if matches!(*id, "kitty" | "fastfetch") {
                    self.terminal_recolor(id);
                } else {
                    self.theme_rerun();
                }
                return true;
            }
            // части yami-agents: их файл настроек, не настройки шелла
            Act::SBool(k) if matches!(*k, "agent_polkit" | "agent_cast" | "agent_keys" | "automount" | "automount_open") => {
                crate::agents::AgentsCfg::flip(k);
                self.portals_sync();
                self.dirty(&SKind::Modal);
            }
            Act::KeysForget(app) => {
                crate::agents::keys_forget(app);
                self.dirty(&SKind::Modal);
            }
            Act::SBool(k @ ("rec_cursor" | "rec_now" | "rec_frame")) => self.rec_bool(k),
            Act::SBool(k) if k.starts_with("shot_") => {
                // настройки скриншотов — файл yami-shot, а не настройки шелла
                self.st.shot_cfg.fresh();
                let c = &mut self.st.shot_cfg;
                match *k {
                    "shot_copy" => c.copy = !c.copy,
                    "shot_save" => c.save = !c.save,
                    "shot_loupe" => c.loupe = !c.loupe,
                    "shot_notify" => c.notify = !c.notify,
                    _ => {}
                }
                c.save();
                self.dirty(&SKind::Modal);
            }
            Act::SBool(k) => {
                match *k {
                    "animations" => s.animations = !s.animations,
                    "lite" => s.lite = !s.lite,
                    "anim_close" => s.anim_close = !s.anim_close,
                    "theme_wave" => s.theme_wave = !s.theme_wave,
                    "scanlines" => s.scanlines = !s.scanlines,
                    "lock_sleep" => s.lock_sleep = !s.lock_sleep,
                    "finger_lock" => s.finger_lock = !s.finger_lock,
                    "auto_rotate" => s.auto_rotate = !s.auto_rotate,
                    "osd_bright" => s.osd_bright = !s.osd_bright,
                    "osd_volume" => s.osd_volume = !s.osd_volume,
                    "osd_layout" => s.osd_layout = !s.osd_layout,
                    "osd_curtain" => s.osd_curtain = !s.osd_curtain,
                    "icon_pixel" => s.icon_pixel = !s.icon_pixel,
                    "icon_shade" => s.icon_shade = !s.icon_shade,
                    "stacking" => {
                        s.stacking = !s.stacking;
                        let on = s.stacking;
                        self.st.niri.set_stacking(on);
                        self.sync_titles();
                    }
                    "titlebars" => {
                        s.titlebars = !s.titlebars;
                        self.sync_titles();
                    }
                    "title_left" => {
                        s.title_left = !s.title_left;
                        self.dirty_where(|k| matches!(k, SKind::Title(_)));
                    }
                    "desk_icons" => {
                        s.desk_icons = !s.desk_icons;
                        self.sync_desktop();
                    }
                    "title_snap" => s.title_snap = !s.title_snap,
                    "desk_single_click" => s.desk_single_click = !s.desk_single_click,
                    "desk_label_bg" => {
                        s.desk_label_bg = !s.desk_label_bg;
                        self.dirty(&SKind::Desktop);
                    }
                    "desk_hidden" | "desk_home" | "desk_trash" => {
                        match *k {
                            "desk_hidden" => s.desk_hidden = !s.desk_hidden,
                            "desk_home" => s.desk_home = !s.desk_home,
                            _ => s.desk_trash = !s.desk_trash,
                        }
                        self.desktop_reload();
                    }
                    "wall_kanji" => s.wall_kanji = !s.wall_kanji,
                    "cut_on" => {
                        s.cut_on = !s.cut_on;
                        self.settings_changed();
                        self.sync_cut();
                        self.dirty(&SKind::Modal);
                        return true;
                    }
                    "cut_auto" => {
                        s.cut_auto = !s.cut_auto;
                        self.settings_changed();
                        self.apply_cut(false);
                        self.dirty(&SKind::Modal);
                        return true;
                    }
                    "theme_gtk4" => {
                        s.theme_gtk4 = !s.theme_gtk4;
                        self.theme_rerun();
                        self.dirty(&SKind::Modal);
                        return true;
                    }
                    "wall_skwd" | "wall_skwd_colors" => {
                        if *k == "wall_skwd" {
                            s.wall_skwd = !s.wall_skwd;
                        } else {
                            s.wall_skwd_colors = !s.wall_skwd_colors;
                        }
                        self.settings_changed();
                        // сразу, не ждать тика: обои и палитра skwd-wall
                        self.skwd_tick();
                        self.skwd_colors();
                        self.dirty(&SKind::Modal);
                        return true;
                    }
                    "bar_float" => s.bar_float = !s.bar_float,
                    "bar_islands" => {
                        s.bar_islands = !s.bar_islands;
                        if s.bar_islands {
                            s.bar_split = false;
                        }
                    }
                    "bar_split" => {
                        s.bar_split = !s.bar_split;
                        if s.bar_split {
                            s.bar_islands = false;
                        }
                    }
                    "widget_contrast" => s.widget_contrast = !s.widget_contrast,
                    "blur_shell" => s.blur_shell = !s.blur_shell,
                    "blur_term" => s.blur_term = !s.blur_term,
                    "clock_seconds" => s.clock_seconds = !s.clock_seconds,
                    "clock_12" => s.clock_12 = !s.clock_12,
                    "vol_boost" => s.vol_boost = !s.vol_boost,
                    "tray_pixel" => s.tray_pixel = !s.tray_pixel,
                    "bat_hide_full" => s.bat_hide_full = !s.bat_hide_full,
                    "bar_osk" => s.bar_osk = !s.bar_osk,
                    "privacy_mic" => s.privacy_mic = !s.privacy_mic,
                    "privacy_cam" => s.privacy_cam = !s.privacy_cam,
                    "rec_bar" => s.rec_bar = !s.rec_bar,
                    "shelf_on" => s.shelf_on = !s.shelf_on,
                    "shelf_now" => s.shelf_now = !s.shelf_now,
                    "shelf_strip" => s.shelf_strip = !s.shelf_strip,
                    "shelf_mute" => s.shelf_mute = !s.shelf_mute,
                    "shelf_anon" => s.shelf_anon = !s.shelf_anon,
                    "shelf_trash" => s.shelf_trash = !s.shelf_trash,
                    "shelf_copy" => s.shelf_copy = !s.shelf_copy,
                    "shelf_keep" => s.shelf_keep = !s.shelf_keep,

                    "shelf_notify" => s.shelf_notify = !s.shelf_notify,
                    "privacy_screen" => s.privacy_screen = !s.privacy_screen,
                    "clock_date" => s.clock_date = !s.clock_date,
                    "dnd" => s.dnd = !s.dnd,
                    "float_media" => s.float_media = !s.float_media,
                    "focus_follows_mouse" => s.focus_follows_mouse = !s.focus_follows_mouse,
                    "edge_scroll" => s.edge_scroll = !s.edge_scroll,
                    "touchpad_tap" => s.touchpad_tap = !s.touchpad_tap,
                    "touchpad_natural" => s.touchpad_natural = !s.touchpad_natural,
                    "touchpad_dwt" => s.touchpad_dwt = !s.touchpad_dwt,
                    "touchpad_drag" => s.touchpad_drag = !s.touchpad_drag,
                    "touchpad_middle" => s.touchpad_middle = !s.touchpad_middle,
                    "pointer_natural" => s.pointer_natural = !s.pointer_natural,
                    "pointer_left" => s.pointer_left = !s.pointer_left,
                    "dock" => s.dock = !s.dock,
                    "dock_bounce" => s.dock_bounce = !s.dock_bounce,
                    "dock_locked" => s.dock_locked = !s.dock_locked,
                    "launcher_grid" => s.launcher_grid = !s.launcher_grid,
                    "launcher_sub" => s.launcher_sub = !s.launcher_sub,
                    "launcher_match" => s.launcher_match = !s.launcher_match,
                    "launcher_marks" => s.launcher_marks = !s.launcher_marks,
                    "launcher_nums" => s.launcher_nums = !s.launcher_nums,
                    "launcher_hint" => s.launcher_hint = !s.launcher_hint,
                    "launcher_focus" => s.launcher_focus = !s.launcher_focus,
                    "dock_running" => s.dock_running = !s.dock_running,
                    "dock_labels" => s.dock_labels = !s.dock_labels,
                    "dock_launcher" => s.dock_launcher = !s.dock_launcher,
                    "dock_trash" => s.dock_trash = !s.dock_trash,
                    "dock_sep" => s.dock_sep = !s.dock_sep,
                    "dock_badges" => s.dock_badges = !s.dock_badges,
                    "dock_fill" => s.dock_fill = !s.dock_fill,
                    "dock_urgent" => s.dock_urgent = !s.dock_urgent,
                    "dock_border" => s.dock_border = !s.dock_border,
                    "dock_shadow" => s.dock_shadow = !s.dock_shadow,
                    "dock_blur" => s.dock_blur = !s.dock_blur,
                    "float_pip" => s.float_pip = !s.float_pip,
                    "game_fullscreen" => s.game_fullscreen = !s.game_fullscreen,
                    "game_vrr" => s.game_vrr = !s.game_vrr,
                    "game_tearing" => s.game_tearing = !s.game_tearing,
                    "game_cache" => s.game_cache = !s.game_cache,
                    "game_dnd" => s.game_dnd = !s.game_dnd,
                    "game_profile" => {
                        s.game_profile = !s.game_profile;
                        self.game_profile_sync();
                    }
                    "game_ntsync" => s.game_ntsync = !s.game_ntsync,
                    "game_gamemode" => s.game_gamemode = !s.game_gamemode,
                    "night" => s.night = !s.night,
                    "niri_look" => s.niri_look = !s.niri_look,
                    "niri_keys" => s.niri_keys = !s.niri_keys,
                    "niri_rules" => s.niri_rules = !s.niri_rules,
                    "niri_colors" => s.niri_colors = !s.niri_colors,
                    "niri_screens" => s.niri_screens = !s.niri_screens,
                    "session_restore" => s.session_restore = !s.session_restore,
                    "update_check" => s.update_check = !s.update_check,
                    "update_auto_rollback" => s.update_auto_rollback = !s.update_auto_rollback,
                    "show_all_tabs" => s.show_all_tabs = !s.show_all_tabs,
                    k if s.music.toggle(k) => {
                        self.music_changed();
                        return true;
                    }
                    k if crate::login::toggle(s, k) => {}
                    k if crate::agents::toggle(s, k) => {
                        // тексты из сети включили: «не нашлось» для текущего трека — искать заново
                        if k == "lyrics_net" {
                            self.st.lyrics = Default::default();
                            self.lyrics_want();
                        } else if k == "media_art_net" {
                            self.st.art.retain(|_, v| v.is_some());
                            self.media_pick_sync();
                        }
                    }
                    "browser_menus" | "browser_font" => {
                        if *k == "browser_menus" {
                            s.browser_menus = !s.browser_menus;
                        } else {
                            s.browser_font = !s.browser_font;
                        }
                        self.settings_changed();
                        self.apply_fonts();
                        self.dirty(&SKind::Modal);
                        return true;
                    }
                    _ => {}
                }
                self.settings_changed();
                // превью наборов — в новом виде значков
                if matches!(*k, "icon_pixel" | "icon_shade") {
                    self.sets_redraw();
                }
            }
            Act::SIconSet(i) => {
                let Some(name) = self.st.sets.as_ref().and_then(|x| x.icons.get(*i)).map(|c| c.name.clone()) else { return true };
                s.icon_theme = name;
                self.icons_apply();
            }
            Act::SCursorSet(i) => {
                let Some(name) = self.st.sets.as_ref().and_then(|x| x.cursors.get(*i)).map(|c| c.name.clone()) else { return true };
                s.cursor = name;
                self.settings_changed();
                self.apply_cursor();
            }
            Act::SPlace(k, v) if k.starts_with("mus_") => {
                if *k == "mus_viz" {
                    s.media_viz = v.to_string();
                } else {
                    s.music.pick(k, v);
                }
                self.music_changed();
            }
            Act::SPlace(k, v) => {
                match *k {
                    "bar_pos" => s.bar_pos = v.to_string(),
                    "notif_pos" => s.notif_pos = v.to_string(),
                    "osd_pos" => s.osd_pos = v.to_string(),
                    _ => return true,
                }
                self.settings_changed();
                match *k {
                    "notif_pos" => {
                        self.renew_notif(SKind::Notifs);
                        self.notif_preview();
                    }
                    "osd_pos" => {
                        self.renew_notif(SKind::Osd);
                        self.show_osd("volume");
                    }
                    _ => {}
                }
            }
            Act::SCycle(k) => match *k {
                "cpu_style" => {
                    s.cpu_style = cycle(&[("gauge", ""), ("graph", ""), ("number", "")], &s.cpu_style).into();
                    self.settings_changed();
                }
                "notif_pos" => {
                    s.notif_pos = cycle(crate::notif::POS, &s.notif_pos).into();
                    self.settings_changed();
                    self.renew_notif(SKind::Notifs);
                }
                "osd_pos" => {
                    s.osd_pos = cycle(crate::notif::OSD_POS, &s.osd_pos).into();
                    self.settings_changed();
                    self.renew_notif(SKind::Osd);
                }
                "shot_confirm" => {
                    self.st.shot_cfg.fresh();
                    let c = &mut self.st.shot_cfg;
                    c.confirm = if c.confirm == "instant" { "space" } else { "instant" }.into();
                    c.save();
                    self.dirty(&SKind::Modal);
                }
                "media_view" => self.media_view_next(),
                "media_viz" => {
                    let mut l = crate::viz::STYLES.to_vec();
                    l.push(("off", "выкл"));
                    s.media_viz = cycle(&l, &s.media_viz).into();
                    self.media_sync();
                }
                k if s.music.cycle(k) => {
                    // строже или свободнее — этот же трек ищется заново
                    if k == "mus_lyr_match" && self.st.lyrics.lines.is_empty() {
                        self.st.lyrics = Default::default();
                    }
                    self.music_changed();
                }
                "tray_mode" => {
                    s.tray_mode = if s.tray_mode == "arrow" { "icons" } else { "arrow" }.into();
                    self.settings_changed();
                }
                "temp_style" => {
                    s.temp_style = if s.temp_style == "compact" { "full" } else { "compact" }.into();
                    self.settings_changed();
                }
                "theme_rerun" => self.theme_rerun(),
                "theme_revert" => self.theme_revert(),
                "restyle_none" => {
                    self.st.set.theme_apps.clear();
                    self.st.set.cursor = "system".into();
                    self.settings_changed();
                    self.theme_rerun();
                }
                "restyle_basic" => {
                    self.st.set.theme_apps = vec!["gtk".into(), "qt".into(), "kitty".into()];
                    self.settings_changed();
                    self.theme_rerun();
                }
                "restyle_all" => {
                    self.st.set.theme_apps = crate::config::THEME_APPS.iter().map(|a| a.0.to_string()).collect();
                    self.settings_changed();
                    self.theme_rerun();
                }
                "open_confd" => {
                    let d = crate::config::conf_dir();
                    let _ = std::fs::create_dir_all(&d);
                    App::open_dir(d.display().to_string());
                }
                "templates_open" => {
                    let d = crate::config::config_dir().join("yami/templates");
                    crate::prefs::templates_example(&d);
                    App::open_dir(d.display().to_string());
                }
                "scripts_open" => {
                    let d = crate::config::config_dir().join("yami/scripts");
                    let _ = std::fs::create_dir_all(&d);
                    App::open_dir(d.display().to_string());
                }
                "theme_save" => self.theme_do("save", 0),
                "icon_edge" => {
                    s.icon_edge = cycle(&[("soft", ""), ("dark", ""), ("none", "")], &s.icon_edge).into();
                    self.settings_changed();
                    self.sets_redraw();
                }
                "icon_cell" => {
                    s.icon_cell = (s.icon_cell + 1) % 5;
                    self.settings_changed();
                    self.sets_redraw();
                }
                "bar_center_align" => {
                    s.bar_center_align = if s.bar_center_align == "after-left" { "center" } else { "after-left" }.into();
                    self.settings_changed();
                }
                "bar_pos" => {
                    s.bar_pos = cycle(crate::bar::EDGES, &s.bar_pos).into();
                    self.settings_changed();
                }
                "bar_sep" => {
                    s.bar_sep = cycle(&[("dots", ""), ("line", ""), ("blocks", ""), ("gap", "")], &s.bar_sep).into();
                    self.settings_changed();
                }
                "bar_sep_color" => {
                    s.bar_sep_color = cycle(&[("border", ""), ("accent", ""), ("dim", "")], &s.bar_sep_color).into();
                    self.settings_changed();
                }
                "festive" => {
                    s.festive = cycle(crate::festive::MODES, &s.festive).into();
                    self.settings_changed();
                }
                "reveal" => {
                    s.reveal = cycle(&crate::config::REVEALS.map(|r| (r, "")), &s.reveal).into();
                    self.settings_changed();
                }
                // стиль тянет за собой всё, что без него выглядит чужим: значки, шрифты, курсор, проявление
                "preset" => {
                    let was = (s.font_ui.clone(), s.cursor.clone());
                    s.set_plain(s.preset != "plain");
                    self.look_pending.0 |= was.0 != s.font_ui;
                    self.look_pending.1 |= was.1 != s.cursor;
                    self.settings_changed();
                    self.look_apply();
                }
                "corners" => {
                    s.corners = cycle(&[("", ""), ("notch", ""), ("round", ""), ("square", "")], &s.corners).into();
                    self.settings_changed();
                }
                "style_icons" => {
                    s.style_icons = cycle(&[("", ""), ("pixel", ""), ("line", "")], &s.style_icons).into();
                    self.settings_changed();
                }
                "style_stroke" => {
                    s.style_stroke = cycle(&[("", ""), ("bold", ""), ("thin", "")], &s.style_stroke).into();
                    self.settings_changed();
                }
                "style_gauges" => {
                    s.style_gauges = cycle(&[("", ""), ("cells", ""), ("solid", "")], &s.style_gauges).into();
                    self.settings_changed();
                }
                "settings_size" => {
                    (s.settings_w, s.settings_h) = (0, 0);
                    self.settings_changed();
                    self.modal_usual();
                }
                "style_bevel" => {
                    s.style_bevel = cycle(&[("", ""), ("on", ""), ("off", "")], &s.style_bevel).into();
                    self.settings_changed();
                }
                "touchpad_click_method" => {
                    s.touchpad_click_method = cycle(crate::config::TOUCHPAD_CLICK_METHODS, &s.touchpad_click_method).into();
                    self.settings_changed();
                }
                "touchpad_scroll_method" => {
                    s.touchpad_scroll_method = cycle(crate::config::TOUCHPAD_SCROLL_METHODS, &s.touchpad_scroll_method).into();
                    self.settings_changed();
                }
                "shadow" => {
                    s.shadow = cycle(&[("", ""), ("hard", ""), ("soft", ""), ("none", "")], &s.shadow).into();
                    self.settings_changed();
                }
                "radius" => {
                    s.radius = match s.radius {
                        -1 => 0,
                        0 => 4,
                        4 => 6,
                        6 => 8,
                        8 => 12,
                        12 => 16,
                        _ => -1,
                    };
                    self.settings_changed();
                }
                "open_setup" => self.welcome_open("modules"),
                "open_welcome" => self.welcome_open("hello"),
                "hex_apply" => self.apply_hex(),
                "theme_dark" | "theme_light" => {
                    s.light = *k == "theme_light";
                    self.settings_changed();
                }
                "kitty_own" | "kitty_palette" | "kitty_pixel" => {
                    s.set_theme_app("kitty", *k != "kitty_own");
                    if *k != "kitty_own" {
                        s.kitty_pixel = *k == "kitty_pixel";
                    }
                    self.settings_changed();
                    self.terminal_recolor("kitty");
                }
                "fetch_own" | "fetch_mini" | "fetch_full" => {
                    s.set_theme_app("fastfetch", *k != "fetch_own");
                    if *k != "fetch_own" {
                        s.fetch_full = *k == "fetch_full";
                    }
                    self.settings_changed();
                    self.terminal_recolor("fastfetch");
                }
                "fetch_spin" => {
                    s.fetch_spin = !s.fetch_spin;
                    self.settings_changed();
                    self.terminal_recolor("fastfetch");
                }
                "fetch_preview" => self.fastfetch_preview(),
                "fetch_main" => {
                    match crate::recolor_apps::fastfetch_take(&crate::config::config_dir().join("fastfetch")) {
                        Ok(()) => self.toast_note("fastfetch", &crate::tf!("твой конфиг отложен: {}", "your config is kept as {}", "o seu ficou em {}", crate::recolor_apps::FETCH_KEPT)),
                        Err(e) => self.toast_note("fastfetch", &e.to_string()),
                    }
                    self.terminal_recolor("fastfetch");
                }
                "lang" => {
                    s.lang = yami_px::i18n::next(&s.lang).into();
                    self.settings_changed();
                }
                "wall_apply" => {
                    let p = self.st.wall_field.text.clone();
                    if !self.wall_dir_typed(&p) {
                        self.set_wall(&p);
                    }
                }
                "curtain_style" => {
                    s.curtain_style = crate::curtain::next_style(&s.curtain_style).into();
                    self.settings_changed();
                }
                "shot_colors" => {
                    self.st.shot_cfg.fresh();
                    self.st.shot_cfg.colors.clear();
                    self.st.shot_cfg.save();
                    self.dirty(&SKind::Modal);
                }
                "shot_delay" => {
                    self.st.shot_cfg.fresh();
                    let c = &mut self.st.shot_cfg;
                    c.delay = match c.delay {
                        3 => 5,
                        5 => 10,
                        _ => 3,
                    };
                    c.save();
                    self.dirty(&SKind::Modal);
                }
                "set_add" => self.sets_add(),
                "cursor_size" => {
                    s.cursor_size = match s.cursor_size {
                        24 => 32,
                        32 => 48,
                        48 => 64,
                        _ => 24,
                    };
                    self.settings_changed();
                    self.apply_cursor();
                }
                "kb_apply" => {
                    self.st.set.kb_layout = self.st.keys.lay.text.trim().to_string();
                    self.st.keys.lay.clear();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                "kb_switch" => {
                    let sw = crate::keys::SWITCHES;
                    let i = sw.iter().position(|x| x.0 == self.st.set.kb_switch).map(|i| (i + 1) % sw.len()).unwrap_or(0);
                    self.st.set.kb_switch = sw[i].0.to_string();
                    self.settings_changed();
                }
                "weather_apply" => {
                    // город сменился: старый ответ не показывать, спросить сразу
                    self.st.set.weather_city = self.st.weather_field.text.trim().chars().take(64).collect();
                    self.st.field_focus = None;
                    self.weather_reset();
                }
                "ph_addr_apply" => self.phone_field_apply("ph_addr_apply"),
                "ph_dir_pick" => self.phone_dir_pick(),
                "weather_units" => {
                    self.st.set.weather_units = if self.st.set.weather_units == "f" { "c" } else { "f" }.into();
                    self.weather_reset();
                }
                "title_off_reset" => self.st.set.title_off = crate::config::TITLE_OFF.into(),
                "title_style" => {
                    self.st.set.title_style = match self.st.set.title_style.as_str() {
                        "classic" => "compact",
                        "compact" => "accent",
                        _ => "classic",
                    }
                    .into();
                    self.sync_titles();
                    self.dirty_where(|k| matches!(k, SKind::Title(_)));
                }
                "desk_align" => {
                    self.st.set.desk_align = match self.st.set.desk_align.as_str() {
                        "left" => "right",
                        "right" => "top",
                        _ => "left",
                    }
                    .into();
                    self.desktop_relayout();
                    self.dirty(&SKind::Desktop);
                }
                "desk_sort" => {
                    self.st.set.desk_sort = match self.st.set.desk_sort.as_str() {
                        "name" => "kind",
                        "kind" => "mtime",
                        "mtime" => "size",
                        _ => "name",
                    }
                    .into();
                    self.desktop_reload();
                }
                "geo_apply" => {
                    let g = self.st.geo_field.text.trim().to_string();
                    // пусто — по часам; иначе только верные координаты
                    if g.is_empty() || crate::night::geo(&g).is_some() {
                        self.st.set.night_geo = g;
                        self.st.field_focus = None;
                        self.settings_changed();
                    }
                }
                "game_apply" => {
                    let p = self.st.game_field.text.trim().to_string();
                    self.st.set.game_apps = p;
                    self.st.set.sanitize();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                "float_apply" => {
                    let p = self.st.float_field.text.trim().to_string();
                    self.st.set.float_apps = p;
                    self.st.set.sanitize();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                k if self.win_look_cycle(k) => {}
                k if k.starts_with("shelf_") && self.shelf_cycle(k) => {}
                k if k.starts_with("launcher_") && self.launcher_cycle(k) => {}
                "cast_apply" => {
                    let p = self.st.cast_field.text.trim().to_string();
                    self.st.set.cast_hide = p;
                    self.st.set.sanitize();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                "shot_dir_apply" => {
                    let p = self.st.shot_field.text.trim().to_string();
                    self.st.shot_cfg.fresh();
                    self.st.shot_cfg.dir = p;
                    self.st.shot_cfg.save();
                    self.st.field_focus = None;
                    self.dirty(&SKind::Modal);
                }
                "do_lock" => {
                    self.close_modal();
                    self.lock_now();
                }
                "reload" => self.ipc("reload"),
                k if self.update_cycle(k) || self.agents_cycle(k) || self.login_cycle(k) => {}
                "niri_connect" | "niri_disconnect" => {
                    // niri validate — отдельный процесс: не на нити Wayland
                    let on = *k == "niri_connect";
                    self.save_now();
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let r = if on { crate::compcfg::link(crate::compcfg::Mode::Auto) } else { crate::compcfg::unlink() };
                        let _ = tx.send(Msg::NiriLink(crate::compcfg::status(), r.unwrap_or_else(|e| e)));
                    });
                }
                "open_config" => {
                    // на диске должно быть то, что сейчас в настройках (не теряя неизвестные ключи)
                    self.save_now();
                    // настройки — слой над окнами: редактор открылся бы под ними (#8)
                    self.close_modal();
                    App::spawn(&["xdg-open".into(), crate::config::settings_path().display().to_string()]);
                }
                _ => {}
            },
            Act::STheme(i) => self.theme_do("apply", *i),
            Act::SThemeDel(i) => self.theme_do("remove", *i),
            Act::SModDel(si, i) => {
                let l = s.side_mut(*si);
                if *i < l.len() {
                    l.remove(*i);
                }
                self.settings_changed();
            }
            Act::SModNew(m) => {
                // клик (не перетаскивание): в привычное место
                let m = m.to_string();
                let m = &m;
                if m == "tasks" {
                    s.bar_center.push(m.clone());
                } else if matches!(m.as_str(), "launcher" | "workspaces" | "mode") {
                    s.bar_left.push(m.clone());
                } else {
                    // справа — перед настройками и питанием
                    let at = s.bar_right.iter().position(|x| x == "settings" || x == "power").unwrap_or(s.bar_right.len());
                    s.bar_right.insert(at, m.clone());
                }
                self.settings_changed();
            }
            Act::SWidgetSel(id) => self.st.sel_widget = *id,
            Act::SWidgetAdd(k) => {
                if s.widgets.len() >= 32 {
                    return true;
                }
                let id = s.next_widget_id();
                let mut w = Widget::new(id, k);
                if *k == "net" {
                    w.style = "line".into();
                }
                if *k == "viz" {
                    w.style = "flame".into();
                }
                // скрипт — первый из папки модулей
                if *k == "script" {
                    w.source = crate::plugins::scripts().into_iter().next().unwrap_or_default();
                }
                s.widgets.push(w);
                self.st.sel_widget = id;
                self.settings_changed();
            }
            Act::SWidgetDel(id) => {
                s.widgets.retain(|w| w.id != *id);
                self.st.sel_widget = self.st.set.widgets.first().map(|w| w.id).unwrap_or(0);
                self.settings_changed();
            }
            Act::SWidgetOpt(id, key) => {
                if let Some(w) = s.widget_mut(*id) {
                    let (k, v) = match *key {
                        "source" if w.kind == "script" => {
                            let v = crate::plugins::scripts();
                            ("source", v.iter().position(|n| *n == w.source).map(|i| v[(i + 1) % v.len()].clone()).or_else(|| v.first().cloned()).unwrap_or_default())
                        }
                        "source" => ("source", cycle(SOURCES, &w.source).to_string()),
                        "style" => ("style", cycle(widgets::styles(&w.kind), &w.style).to_string()),
                        "layout" => ("layout", cycle(widgets::layouts(&w.kind), widgets::layout(w)).to_string()),
                        "cover" => ("cover", cycle(widgets::COVERS, &w.cover).to_string()),
                        "anim" => ("anim", cycle(ANIMS, &w.anim).to_string()),
                        "size" => ("size", cycle(SIZES, &w.size).to_string()),
                        "color" => ("color", cycle(COLORS, &w.color).to_string()),
                        "align" => ("align", cycle(ALIGNS, &w.align).to_string()),
                        "clock_style" => ("clock_style", cycle(CLOCK_STYLES, &w.clock_style).to_string()),
                        "plate_shape" => ("plate_shape", cycle(PLATE_SHAPES, &w.plate_shape).to_string()),
                        "plate_tone" => ("plate_tone", cycle(PLATE_TONES, &w.plate_tone).to_string()),
                        "plate_shadow" => ("plate_shadow", cycle(PLATE_SHADOWS, &w.plate_shadow).to_string()),
                        "depth_behind" => ("depth_behind", if w.depth_behind { "0".into() } else { "1".into() }),
                        "opacity" => {
                            let next = if w.opacity >= 0.9 { "0.5" } else if w.opacity <= 0.6 { "0.75" } else { "1.0" };
                            ("opacity", next.into())
                        }
                        "w_plus" => ("w_delta", "32".into()),
                        "w_minus" => ("w_delta", "-32".into()),
                        "h_plus" => ("h_delta", "24".into()),
                        "h_minus" => ("h_delta", "-24".into()),
                        other => (other, String::new()),
                    };
                    widgets::set_opt(w, k, &v);
                }
                self.settings_changed();
            }
            Act::SEdit => {
                self.close_all();
                self.set_editing(true);
            }
            Act::SResetPos => {
                let id = self.st.sel_widget;
                if let Some(w) = self.st.set.widget_mut(id) {
                    w.x = -1;
                    w.y = -1;
                }
                self.settings_changed();
            }
            Act::RecDir => self.rec_dir_apply(),
            Act::SPick(key, v) if self.rec_pick(key, v) => {}
            Act::SPick(key, v) => self.dock_pick(key, v),
            Act::DockPin(id, _) => {
                if self.st.set.dock_locked {
                    return true;
                }
                let id = id.clone();
                self.st.set.dock_pins.retain(|p| *p != id);
                self.settings_changed();
            }
            Act::Flow(op, i) => self.flow_click(op, *i),
            Act::SField(k) => {
                if *k != "flow" {
                    self.flow_commit();
                }
                self.st.field_focus = Some(k);
                if *k == "float_apps" && self.st.float_field.text.is_empty() {
                    let p = self.st.set.float_apps.clone();
                    self.st.float_field.set(&p);
                }
                if *k == "cast_hide" && self.st.cast_field.text.is_empty() {
                    let p = self.st.set.cast_hide.clone();
                    self.st.cast_field.set(&p);
                }
                if *k == "solid_apps" && self.st.solid_field.text.is_empty() {
                    let p = self.st.set.solid_apps.clone();
                    self.st.solid_field.set(&p);
                }
                if *k == "win_hex" && self.st.win_hex.text.is_empty() && self.st.set.win_frame_color.starts_with('#') {
                    let p = self.st.set.win_frame_color.clone();
                    self.st.win_hex.set(&p);
                }
                if *k == "kb_layout" && self.st.keys.lay.text.is_empty() {
                    let p = self.st.set.kb_layout.clone();
                    self.st.keys.lay.set(&p);
                }
                if k.starts_with("ph_") {
                    let c = &self.st.phone.cfg;
                    let cur = match *k {
                        "ph_name" => c["name"].as_str().unwrap_or("").to_string(),
                        "ph_dir" => c["downloadDir"].as_str().unwrap_or("").to_string(),
                        "ph_mute" => c["muteApps"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
                        _ => String::new(),
                    };
                    if let Some(f) = crate::phonetab::field(&mut self.st, k).filter(|f| f.text.is_empty()) {
                        f.set(&cur);
                    }
                }
                if *k == "ws_labels" && self.st.bar_ed.labels.text.is_empty() {
                    let k = crate::workspaces::key(self.st.niri.comp);
                    let k = if self.st.bar_ed.comp.is_empty() { k } else { self.st.bar_ed.comp };
                    let cur = crate::workspaces::cfg(&self.st.set, k).labels.join(" ");
                    self.st.bar_ed.labels.set(&cur);
                }
                if *k == "weather_city" && self.st.weather_field.text.is_empty() {
                    let p = crate::weather::display_city(&self.st.set.weather_city);
                    self.st.weather_field.set(&p);
                }
                if *k == "night_geo" && self.st.geo_field.text.is_empty() {
                    let p = self.st.set.night_geo.clone();
                    self.st.geo_field.set(&p);
                }
                if *k == "game_apps" && self.st.game_field.text.is_empty() {
                    let p = self.st.set.game_apps.clone();
                    self.st.game_field.set(&p);
                }
                if *k == "shot_dir" && self.st.shot_field.text.is_empty() {
                    let p = self.st.shot_cfg.dir.clone();
                    self.st.shot_field.set(&p);
                }
                if *k == "rec_dir" && self.st.rec_field.text.is_empty() {
                    let p = self.st.shot_cfg.rec_dir.clone();
                    self.st.rec_field.set(&p);
                }
                if *k == "shelf_dir" && self.st.shelf_field.text.is_empty() {
                    let p = self.st.set.shelf_dir.clone();
                    self.st.shelf_field.set(&p);
                }
                if *k == "wall" && self.st.wall_field.text.is_empty() {
                    let p = self.st.set.wallpaper.clone();
                    self.st.wall_field.set(&p);
                }
            }
            _ => return self.wall_click(a) || self.keys_click(a) || self.update_click(a),
        }
        self.dirty(&SKind::Modal);
        true
    }

    pub(crate) fn apply_hex(&mut self) {
        let mut h = self.st.hex.text.trim().to_string();
        if !h.starts_with('#') {
            h.insert(0, '#');
        }
        if parse_hex(&h).is_some() {
            self.st.set.accent = h.to_lowercase();
            self.st.set.wall_accent = false;
            self.st.field_focus = None;
            self.settings_changed();
        }
    }
}
