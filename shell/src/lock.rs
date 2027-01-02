// Экран блокировки (ext-session-lock): лицо экрана входа (yami_px::face: обои под вуалью, часы,
// дата), поле пароля. Ошибка — поле вздрагивает ступенями. Остальные
// мониторы — только часы.

use crate::app::{App, State};
use crate::font::PX;
use crate::gfx::BoxStyle;
use std::time::Instant;
use crate::app::*;
use crate::gfx::{Canvas, R};
use crate::ui::{Act, Cur, Tone, Ui};

use smithay_client_toolkit::{
    seat::keyboard::{KeyEvent, Keysym},
    shm::slot::SlotPool,
};
use wayland_client::protocol::wl_shm;


pub fn draw(ui: &mut Ui, st: &State, out: &str, w: i32, h: i32, main: bool) {
    let t = ui.t;
    // то же лицо, что у экрана входа (yami-greet): обои под вуалью, часы, дата, 闇
    yami_px::face::backdrop(ui, crate::wall::shown(st, out).map(|i| &**i), w, h);
    let dial = crate::dialfont::dial(st, &st.set.font_lock);
    let dy = yami_px::face::clock_in(ui, w, if st.lock_osk { h - 340 } else { h }, dial.as_ref().map(|d| d.borrow_mut()).as_deref_mut()) - 30;
    yami_px::face::kanji(ui, w, h);
    if !main {
        return;
    }
    // поле пароля
    let fw = 380;
    let mut fx = (w - fw) / 2;
    if let Some(s) = st.lock_shake {
        let e = s.elapsed().as_millis() as i32;
        if e < 420 {
            fx += [8, -8, 6, -6, 4, -4, 0][(e / 60) as usize % 7];
            ui.anim = true;
        }
    }
    let fy = dy + 70;
    let user = std::env::var("USER").unwrap_or_default();
    ui.cv.icon("lock", fx, fy - 26, 2, t.red);
    ui.text_in(PX, R::new(fx + 22, fy - 30, fw - 22, 20), &user, t.text);
    let fr = R::new(fx, fy, fw, 36);
    ui.cv.pxbox(R::new(fr.x - 6, fr.y - 6, fr.w + 12, fr.h + 12), &BoxStyle::new(t.glass_panel(), t.border).shadow(4));
    // раскладка — кнопкой в углу (ниже), в поле только Caps
    ui.secret(fr, &st.lock_field, "пароль", true, st.caps, "", Act::LockField);
    let wait = st.lock_until.and_then(|u| u.checked_duration_since(Instant::now())).map(|d| d.as_secs() + 1);
    if wait.is_some() {
        ui.anim = true;
    }
    let status = if !st.lock_status.is_empty() {
        st.lock_status.clone()
    } else if let Some(secs) = wait {
        crate::tf!("подожди {} с", "wait {} s", "aguarde {} s", secs)
    } else if st.lock_fails > 0 {
        crate::tf!("неверно ×{}", "wrong ×{}", "incorreta ×{}", st.lock_fails)
    } else {
        "enter — войти".to_string()
    };
    let sc = if (st.lock_fails > 0 || wait.is_some()) && st.lock_status.is_empty() { t.ember } else { t.text_faint };
    ui.text_center(PX, R::new(fx, fy + 48, fw, 20), &status, sc);
    // подсказка сканера отпечатков (fprintd, #55), если включён и есть записанные пальцы
    if !st.finger.lock_hint.is_empty() {
        let hw = ui.w(PX, &st.finger.lock_hint) + 22;
        let hx = fx + (fw - hw) / 2;
        ui.cv.icon("finger", hx, fy + 76, 2, t.red);
        ui.text_in(PX, R::new(hx + 20, fy + 74, hw - 20, 20), &st.finger.lock_hint, t.text_dim);
    }
    ui.zone(R::new(0, 0, w, h), Act::Block, Cur::Default);
    ui.zone(fr, Act::LockField, Cur::Text);
    let lang = st.set.lang.as_str();
    let (lbl_enter_long, lbl_enter_short, lbl_space, lbl_hide, lbl_show) = match lang {
        "en" => ("enter - unlock", "unlock", "space", "hide", "keyboard"),
        "pt-BR" => ("enter - entrar", "entrar", "espaco", "ocultar", "teclado"),
        "es" => ("enter - entrar", "entrar", "espacio", "ocultar", "teclado"),
        "de" => ("enter - entsperren", "ok", "leer", "ausblenden", "tastatur"),
        "fr" => ("enter - ouvrir", "ouvrir", "espace", "masquer", "clavier"),
        "uk" => ("enter - увійти", "увійти", "пробіл", "сховати", "клавіатура"),
        "pl" => ("enter - wejdź", "wejdź", "spacja", "ukryj", "klawiatura"),
        _ => ("enter — войти", "войти", "пробел", "скрыть", "клавиатура"),
    };
    if st.lock_osk {
        let oy = fy + 82;
        if !st.lock_osk_alpha {
            let bw = 104;
            let bh = 56;
            let gap = 10;
            let gw = bw * 3 + gap * 2;
            let gx = (w - gw) / 2;
            let rows = [
                [("1", Act::LockKey('1')), ("2", Act::LockKey('2')), ("3", Act::LockKey('3'))],
                [("4", Act::LockKey('4')), ("5", Act::LockKey('5')), ("6", Act::LockKey('6'))],
                [("7", Act::LockKey('7')), ("8", Act::LockKey('8')), ("9", Act::LockKey('9'))],
                [("ABC", Act::LockOskMode), ("0", Act::LockKey('0')), ("del", Act::LockBack)],
            ];
            for (ri, row) in rows.iter().enumerate() {
                for (ci, (lbl, act)) in row.iter().enumerate() {
                    let bx = gx + ci as i32 * (bw + gap);
                    let by = oy + ri as i32 * (bh + gap);
                    ui.button(R::new(bx, by, bw, bh), lbl, "", Tone::Plain, false, true, act.clone());
                }
            }
            ui.button(R::new(gx, oy + 4 * (bh + gap), gw, bh), lbl_enter_long, "", Tone::Primary, false, true, Act::LockEnter);
        } else {
            let bh = 54;
            let gap = 8;
            let r1 = "qwertyuiop";
            let r2 = "asdfghjkl";
            let r3 = "zxcvbnm";
            let kw = 64;
            let draw_row = |ui: &mut Ui, s: &str, ry: i32| {
                let n = s.chars().count() as i32;
                let rw = n * kw + (n - 1) * gap;
                let rx = (w - rw) / 2;
                for (i, ch) in s.chars().enumerate() {
                    let mut buf = [0u8; 4];
                    let lbl = ch.encode_utf8(&mut buf);
                    ui.button(R::new(rx + i as i32 * (kw + gap), ry, kw, bh), lbl, "", Tone::Plain, false, true, Act::LockKey(ch));
                }
            };
            draw_row(ui, r1, oy);
            draw_row(ui, r2, oy + (bh + gap));
            draw_row(ui, r3, oy + 2 * (bh + gap));
            let row_w = 10 * kw + 9 * gap;
            let bx = (w - row_w) / 2;
            let by = oy + 3 * (bh + gap);
            let w_mode = 108;
            let w_del = 96;
            let w_enter = 136;
            let w_space = row_w - w_mode - w_del - w_enter - gap * 3;
            ui.button(R::new(bx, by, w_mode, bh), "123", "", Tone::Plain, false, true, Act::LockOskMode);
            ui.button(R::new(bx + w_mode + gap, by, w_space, bh), lbl_space, "", Tone::Plain, false, true, Act::LockKey(' '));
            ui.button(R::new(bx + w_mode + gap + w_space + gap, by, w_del, bh), "del", "", Tone::Plain, false, true, Act::LockBack);
            ui.button(R::new(bx + w_mode + gap + w_space + gap + w_del + gap, by, w_enter, bh), lbl_enter_short, "", Tone::Primary, false, true, Act::LockEnter);
        }
    }
    let osk_x = if st.niri.kb_names.len() > 1 { 120 } else { 24 };
    ui.button(R::new(osk_x, h - 56, 136, 32), if st.lock_osk { lbl_hide } else { lbl_show }, "keys", Tone::Plain, st.lock_osk, true, Act::LockOskToggle);
    // раскладка — как на экране входа: видно, на какой вводится пароль, щелчок переключает (#71)
    if st.niri.kb_names.len() > 1 {
        let label = st.niri.kb_short();
        let bw = ui.w(PX, &label) + 44;
        ui.button(R::new(24, h - 56, bw, 32), &label, "keys", Tone::Plain, false, true, Act::Kb);
    }
}

/// метка «экран заперт» для других программ сеанса: yami-agents не подключает под ней чужие флешки.
/// Внутри — ключ сеанса (сокет niri с его pid, подпись Hyprland): по нему шелл после перезапуска узнаёт свой же замок
pub fn flag(on: bool) {
    let Some(d) = yami_px::paths::runtime_dir() else { return };
    let p = d.join("yami-locked");
    if on {
        let key = crate::comp::session_key();
        let body = if key.is_empty() { format!("pid:{}", std::process::id()) } else { key };
        let _ = yami_px::paths::write_atomic(&p, &body);
    } else {
        let _ = std::fs::remove_file(p);
    }
}

/// жив ли процесс yami-shell с указанным PID
fn shell_pid_alive(pid: i32) -> bool {
    if pid <= 1 {
        return false;
    }
    // SAFETY: kill(pid, 0) только проверяет существование процесса, сигнал не шлёт
    if unsafe { libc::kill(pid, 0) } != 0 {
        return false;
    }
    std::fs::read_to_string(format!("/proc/{pid}/comm")).map(|c| c.trim() == "yami-shell").unwrap_or(false)
}

fn read_lock_flag() -> Option<String> {
    let d = yami_px::paths::runtime_dir()?;
    let b = yami_px::paths::read_capped_nofollow(&d.join("yami-locked"), 4096)?;
    String::from_utf8(b).ok()
}

/// заперт ли сейчас экран — проверка из внешнего CLI-процесса (yami restart / uninstall / update),
/// в том числе под wlroots без ключа сеанса (pid:<N>) и из SSH/TTY без переменных композитора
pub fn is_locked_now() -> bool {
    let Some(s) = read_lock_flag() else { return false };
    let s = s.trim();
    if let Some(pid) = s.strip_prefix("pid:").and_then(|p| p.parse::<i32>().ok()) {
        return shell_pid_alive(pid);
    }
    let key = crate::comp::session_key();
    if !key.is_empty() {
        return s.is_empty() || s == key;
    }
    // запуск из SSH/TTY без env композитора: метка от живого сеанса, если сам шелл отвечает на сокете
    crate::ipc::send("ping")
}

/// шелл перезапустился (обновление, msg restart) или упал, пока экран был заперт: niri держит сеанс
/// запертым, но поверхностей замка больше нет, и отпереть нечем. Метка того же niri — запереть снова
pub fn was_locked() -> bool {
    let Some(s) = read_lock_flag() else { return false };
    let s = s.trim();
    let key = crate::comp::session_key();
    if key.is_empty() {
        // композитор без IPC-ключа (wlroots): после msg restart PID остаётся тем же
        return s == format!("pid:{}", std::process::id());
    }
    // пустая — от шелла до 3.0: тогда верим ей (обновление под замком тоже должно запереть снова)
    s.is_empty() || s == key
}

impl App {
    pub fn lock_osk_key(&mut self, ch: char) {
        if self.pam_pending {
            return;
        }
        self.st.lock_field.text.push(ch);
        self.st.lock_field.cur = self.st.lock_field.text.chars().count();
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
    }

    pub fn lock_osk_back(&mut self) {
        if self.pam_pending {
            return;
        }
        self.st.lock_field.text.pop();
        self.st.lock_field.cur = self.st.lock_field.text.chars().count();
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
    }

    pub fn lock_submit(&mut self) {
        if self.pam_pending {
            return;
        }
        if self.st.lock_until.is_some_and(|u| Instant::now() < u) {
            return;
        }
        if self.st.lock_field.text.is_empty() {
            return;
        }
        let mut pass = self.st.lock_field.text.clone();
        self.st.lock_field.wipe();
        self.pam_pending = true;
        self.st.lock_status = "проверяю…".into();
        let gen = self.lock_gen;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ok = crate::pam::check(&pass);
            yami_px::ui::wipe(&mut pass);
            let _ = tx.send(crate::app::Msg::Pam(gen, ok));
        });
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
    }

    pub fn lock_key(&mut self, e: &KeyEvent) {
        if self.pam_pending {
            return;
        }
        match e.keysym {
            Keysym::Return | Keysym::KP_Enter => {
                self.lock_submit();
                return;
            }
            Keysym::Escape => self.st.lock_field.wipe(),
            _ => {
                let mods = self.mods;
                App::edit_secret(&mut self.st.lock_field, e, &mods);
            }
        }
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
    }

    pub fn on_pam(&mut self, gen: u64, ok: bool) {
        if !self.st.locked || gen != self.lock_gen {
            return;
        }
        self.pam_pending = false;
        self.st.lock_status.clear();
        if ok {
            self.st.lock_fails = 0;
            self.st.lock_until = None;
            self.unlock();
            self.sync_desktop();
            self.sync_widgets();
            self.sync_titles();
            self.sync_dock();
        } else {
            self.st.lock_fails += 1;
            self.st.lock_field.wipe();
            self.st.lock_shake = Some(Instant::now());
            // после трёх промахов подряд включаем нарастающую паузу 1, 2, 4, 8, 10 с
            if self.st.lock_fails >= 3 {
                let secs = (1u64 << (self.st.lock_fails - 3).min(3)).min(10);
                self.st.lock_until = Some(Instant::now() + std::time::Duration::from_secs(secs));
            }
            for l in self.lock_surfs.iter_mut() {
                l.dirty = true;
            }
        }
    }
}

impl App {
    // ── блокировка ──────────────────────────────────────────────────────────
    pub fn lock_now(&mut self) {
        if self.lock.is_some() || self.st.locked {
            return;
        }
        self.close_all();
        self.lock_gen = self.lock_gen.wrapping_add(1);
        self.pam_pending = false;
        self.st.locked = true;
        self.st.lock_fails = 0;
        self.st.lock_until = None;
        flag(true);
        // первый кадр — на копии обоев, полная догонит
        self.wall_need();
        self.st.lock_field.wipe();
        self.st.lock_status.clear();
        match self.lock_state.lock(&self.qh) {
            Ok(l) => {
                log_info!("locked");
                self.lock = Some(l);
                self.sync_lock_surfs();
                self.finger_lock_start();
            }
            Err(e) => {
                log_error!("the screen was not locked: {e}");
                self.st.locked = false;
                flag(false);
            }
        }
    }

    /// экран блокировки на каждом мониторе, и на подключённом уже под блокировкой. Номера
    /// поверхностей — индексы в lock_surfs, поэтому место ушедшего монитора не вынимается, а ждёт следующего
    pub(crate) fn sync_lock_surfs(&mut self) {
        let Some(l) = self.lock.as_ref() else { return };
        let live: Vec<_> = self.live_outputs().collect();
        // ушёл монитор — ушла и его поверхность: протокол просит об этом, а sway при возвращении
        // монитора счёл бы новую второй на том же экране и порвал связь, оставив сеанс запертым без поля пароля
        for (i, ls) in self.lock_surfs.iter_mut().enumerate() {
            if ls.s.is_some() && !live.contains(&ls.wl) {
                ls.end();
                if self.ptr.is_some_and(|p| p.0 == LOCK_BASE + i as u32) {
                    self.ptr = None;
                }
            }
        }
        for o in live {
            if self.lock_surfs.iter().any(|ls| ls.s.is_some() && ls.wl == o) {
                continue;
            }
            let at = self.lock_surfs.iter().position(|ls| ls.s.is_none()).unwrap_or(self.lock_surfs.len());
            let name = self.outputs.info(&o).and_then(|i| i.name.clone()).unwrap_or_default();
            let surface = self.compositor.create_surface(&self.qh);
            let sid = LOCK_BASE + at as u32;
            let frac = self.frac_mgr.as_ref().map(|m| m.get_fractional_scale(&surface, &self.qh, sid));
            let vp = self.viewporter.as_ref().map(|v| v.get_viewport(&surface, &self.qh, ()));
            let ls = l.create_lock_surface(surface, &o, &self.qh);
            let ls = LockSurf { s: Some(ls), wl: o, output: name, w: 0, h: 0, pool: None, zones: vec![], dirty: false, scale: 1.0, frac, vp };
            match self.lock_surfs.get_mut(at) {
                Some(free) => *free = ls,
                None => self.lock_surfs.push(ls),
            }
        }
    }
    pub fn unlock(&mut self) {
        self.lock_gen = self.lock_gen.wrapping_add(1);
        self.pam_pending = false;
        self.finger_lock_stop();
        if let Some(l) = self.lock.take() {
            l.unlock();
            log_info!("unlocked");
        }
        self.drop_lock_surfs();
        self.st.locked = false;
        crate::lock::flag(false);
        self.st.lock_field.wipe();
        self.st.lock_status.clear();
        let _ = self.conn.roundtrip();
        yami_px::trim_heap();
        self.dirty_all();
        if let Some(o) = self.gyro_pending.take() {
            self.on_gyro(crate::gyro::Ev::Orient(o));
        }
    }

    /// поверхности блокировки — со своими масштабом и viewport
    pub(crate) fn drop_lock_surfs(&mut self) {
        for mut l in self.lock_surfs.drain(..) {
            l.end();
        }
    }

    pub(crate) fn draw_lock(&mut self, i: usize) {
        let focus = self.focus_out();
        let has_focus = self.lock_surfs.iter().any(|l| l.s.is_some() && l.output == focus);
        let first_live = self.lock_surfs.iter().position(|l| l.s.is_some()).unwrap_or(0);
        let main = (has_focus && self.lock_surfs[i].output == focus) || (!has_focus && i == first_live);
        let ls = &mut self.lock_surfs[i];
        ls.dirty = false;
        let (w, h) = (ls.w, ls.h);
        if w <= 0 || h <= 0 || ls.s.is_none() {
            return;
        }
        let (pw, ph) = if ls.vp.is_none() || ls.scale == 1.0 { (w, h) } else { crate::gfx::phys(w, h, ls.scale) };
        if pw <= 0 || ph <= 0 {
            return;
        }
        let Some(need) = (pw as usize).checked_mul(ph as usize).and_then(|n| n.checked_mul(4)) else { return };
        if ls.pool.as_ref().map(|p| p.len() < need).unwrap_or(true) {
            let Some(cap) = need.checked_mul(2) else { return };
            ls.pool = SlotPool::new(cap, &self.shm).ok();
        }
        let Some(pool) = ls.pool.as_mut() else { return };
        let Some(stride) = pw.checked_mul(4) else { return };
        let Ok((buffer, bytes)) = pool.create_buffer(pw, ph, stride, wl_shm::Format::Argb8888) else { return };
        if bytes.as_ptr().align_offset(std::mem::align_of::<u32>()) != 0 {
            return;
        }
        let (out_ptr, out_len) = (bytes.as_mut_ptr() as *mut u32, bytes.len() / 4);
        let buf: &mut [u32] = unsafe { std::slice::from_raw_parts_mut(out_ptr, out_len) };
        let sid = LOCK_BASE + i as u32;
        let ptr = self.ptr.filter(|p| p.0 == sid).map(|p| (p.1, p.2));
        let mut ui = Ui {
            cv: Canvas::scaled(buf, (w, h), (pw, ph)),
            f: &mut self.res.fonts,
            ic: &mut self.res.icons,
            t: self.st.t,
            zones: vec![],
            ptr,
            down: false,
            anim: false,
            blink: self.st.blink,
            tr: crate::i18n::tr,
        };
        crate::lock::draw(&mut ui, &self.st, &ls.output, w, h, main);
        let anim = ui.anim;
        ls.zones = std::mem::take(&mut ui.zones);
        drop(ui);
        let Some(surf) = ls.surface().cloned() else { return };
        if let Some(vp) = &ls.vp {
            vp.set_destination(w, h);
        }
        surf.damage_buffer(0, 0, pw, ph);
        if anim {
            surf.frame(&self.qh, surf.clone());
        }
        let _ = buffer.attach_to(&surf);
        surf.commit();
    }
}
