// Настройки → бар: модули фишками в три ряда (слева, по центру, справа), перетаскивание между
// рядами и из сетки «добавить» (встроенные модули и скрипты бара), отступы и вид разделителей.
// Фишки ездят, а не прыгают: место каждой помнится между кадрами (Slide), и новое она занимает с ходу —
// расступаясь под той, что в руке, долетая после броска и возвращаясь в сетку, когда её убрали.

use crate::app::{App, SKind, State};
use crate::config::ALL_MODULES;
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::settings::*;
use crate::ui::{Act, Cur, Tone, Ui};

/// имя группы модулей: у бокового бара левая — сверху, правая — снизу
pub(crate) fn side_name(i: usize, vert: bool) -> &'static str {
    if vert {
        ["сверху", "по центру", "снизу"][i]
    } else {
        ["слева", "по центру", "справа"][i]
    }
}

/// перетаскивание модулей бара во вкладке «бар»
#[derive(Default)]
pub struct BarEd {
    pub drag: Option<BDrag>,
    /// места фишек без перетаскиваемой: (сторона, индекс, прямоугольник) — для попадания
    pub rects: std::cell::RefCell<Vec<(usize, usize, R)>>,
    /// ряды сторон (куда можно бросить) и сетка «добавить» (сюда — убрать из бара)
    pub areas: std::cell::Cell<[R; 3]>,
    pub bin: std::cell::Cell<R>,
    /// где какая фишка нарисована
    pub(crate) slides: std::cell::RefCell<Vec<Slide>>,
    /// раздел «столы»: чей набор правим ("" — композитора этого сеанса), поле своих подписей
    pub comp: &'static str,
    pub labels: crate::ui::Field,
}

pub struct BDrag {
    /// откуда: сторона и индекс, или новый модуль из «добавить»
    pub from: Option<(usize, usize)>,
    pub name: String,
    pub x: i32,
    pub y: i32,
    /// где схватили фишку
    pub off: (i32, i32),
    pub target: Option<(usize, usize)>,
    /// несут над сеткой: отпустят — уйдёт из бара
    pub out: bool,
}

/// фишка едет к месту `to` из `from` (места — от верха вкладки: прокрутка её не трогает)
pub(crate) struct Slide {
    name: String,
    from: (i32, i32),
    to: (i32, i32),
    at: std::time::Instant,
}

impl Slide {
    fn now(&self, ms: f32) -> (i32, i32) {
        let k = if ms <= 0.0 { 1.0 } else { (self.at.elapsed().as_secs_f32() * 1000.0 / ms).min(1.0) };
        let e = (1.0 - k).powi(3);
        // по сетке в 2 px, как всё вокруг
        let ax = |a: i32, b: i32| b + ((a - b) as f32 * e / 2.0).round() as i32 * 2;
        (ax(self.from.0, self.to.0), ax(self.from.1, self.to.1))
    }
}

/// новые места фишек против прежних: стоявшая стоит, остальные едут от ближайшей тёзки (разделители
/// одинаковы), новая появляется на месте
fn slide(old: &mut Vec<Slide>, want: &[(&str, (i32, i32))], ms: f32) -> Vec<(i32, i32)> {
    let at = std::time::Instant::now();
    let mut new: Vec<Option<Slide>> = want.iter().map(|(n, to)| old.iter().position(|o| o.name == *n && o.to == *to).map(|i| old.swap_remove(i))).collect();
    for ((name, to), slot) in want.iter().zip(&mut new).filter(|(_, s)| s.is_none()) {
        // из своего ряда — охотнее, чем из соседнего
        let near = |o: &Slide| (o.to.0 - to.0).pow(2) + (4 * (o.to.1 - to.1)).pow(2);
        let i = old.iter().enumerate().filter(|(_, o)| o.name == *name).min_by_key(|(_, o)| near(o)).map(|(i, _)| i);
        let from = i.map_or(*to, |i| old.swap_remove(i).now(ms));
        *slot = Some(Slide { name: name.to_string(), from, to: *to, at });
    }
    *old = new.into_iter().flatten().collect();
    old.iter().map(|s| s.now(ms)).collect()
}

pub(crate) fn mod_name(m: &str) -> &str {
    // модуль-скрипт — по имени файла
    if let Some(n) = m.strip_prefix("x:") {
        return n;
    }
    ALL_MODULES.iter().find(|x| x.0 == m).map(|x| x.1).unwrap_or(m)
}

/// значок модуля в настройках
fn mod_icon(m: &str) -> &'static str {
    match m {
        "launcher" => "search",
        "workspaces" => "grid",
        "mode" => "tile",
        "tasks" => "window",
        "media" => "music",
        "tray" => "dots",
        "net" => "wifi",
        "netspeed" => "chart",
        "bt" => "bt",
        "phone" => "phone",
        "kb" => "keys",
        "osk" => "keys",
        "cpu" => "cpu",
        "ram" => "ram",
        "swap" => "layers",
        "temp" => "temp",
        "gpu" => "screen",
        "disk" => "save",
        "weather" => "cloudsun",
        "vol" => "speaker",
        "bright" => "sun",
        "bat" => "bolt",
        "profile" => "gauge",
        "night" => "moon",
        "caffeine" => "coffee",
        "newyear" => "snow",
        "privacy" => "eye",
        "clock" => "clock",
        "drawer" => "menu",
        "notif" => "bell",
        "control" => "sliders",
        "settings" => "gear",
        "power" => "power",
        _ => "term",
    }
}

/// сетка «добавить» — по смыслу, а не сплошным списком
const SHELVES: [(&str, &[&str]); 5] = [
    ("стол", &["launcher", "workspaces", "mode", "tasks", "clock", "notif", "tray", "media", "weather"]),
    ("система", &["cpu", "ram", "swap", "temp", "gpu", "disk", "bat", "profile", "power"]),
    ("связь", &["net", "netspeed", "bt", "phone", "kb", "osk"]),
    ("удобства", &["vol", "bright", "night", "caffeine", "privacy", "control", "settings"]),
    ("разное", &["sep", "drawer", "newyear"]),
];

const CHIP_H: i32 = 26;

fn chip_width(f: &mut crate::font::Fonts, m: &str) -> i32 {
    // разделитель — просто черта; у остальных значок, имя и поля
    if m == "sep" { 18 } else { 28 + f.width(PX, crate::i18n::tr(mod_name(m))) + 10 }
}

fn chip_w(ui: &mut Ui, m: &str) -> i32 {
    chip_width(ui.f, m)
}

/// фишки строками в area (перенос по ширине)
fn flow(ws: &[i32], area: R) -> Vec<R> {
    let (mut x, mut y) = (area.x + 5, area.y + 5);
    ws.iter()
        .map(|&w| {
            if x + w > area.right() - 5 && x > area.x + 5 {
                x = area.x + 5;
                y += CHIP_H + 4;
            }
            let r = R::new(x, y, w, CHIP_H);
            x += w + 4;
            r
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Chip {
    /// стоит в баре
    Bar,
    /// лежит в сетке: ни рамки, ни фона
    Shelf,
    Hand,
}

/// фишка: значок и имя. Под курсором у стоящей в баре значок сменяется крестиком
fn chip(ui: &mut Ui, r: R, m: &str, kind: Chip, hov: bool) {
    let t = ui.t;
    let hand = kind == Chip::Hand;
    if kind != Chip::Shelf && m != "sep" || hov || hand {
        let st = BoxStyle::new(if hov || hand { t.surface_hi } else { t.surface }, if hand { t.ember } else if hov { t.red } else { t.border }).bevel(hov || hand);
        ui.cv.pxbox(r, &if hand { st.shadow(4) } else { st });
    }
    let (ink, text) = match kind {
        Chip::Shelf if !hov => (t.text_faint, t.text_dim),
        _ => (if hov || hand { t.ember } else { t.red }, t.text),
    };
    if m == "sep" && kind != Chip::Shelf {
        ui.cv.sep(r.x + r.w / 2 - 1, r.cy(), if hov || hand { t.ember } else { t.text_faint });
        return;
    }
    if m == "sep" {
        ui.cv.sep(r.x + 13, r.cy(), ink);
    } else {
        let del = hov && kind == Chip::Bar;
        ui.cv.icon(if del { "close" } else { mod_icon(m) }, r.x + 7, r.cy() - 7, 2, ink);
    }
    ui.text_in(PX, R::new(r.x + 28, r.y, r.w - 34, r.h), mod_name(m), text);
}

pub(crate) fn tab_bar(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let ed = &st.bar_ed;
    let drag = ed.drag.as_ref();
    let mut y = title(ui, b.x, b.y, b.w, "модули бара");
    // бар в миниатюре: пока фишку несут, она уже стоит в нём там, где встанет
    let mut sides = [s.bar_left.clone(), s.bar_center.clone(), s.bar_right.clone()];
    if let Some((fs, fi)) = drag.and_then(|d| d.from) {
        if fi < sides[fs].len() {
            sides[fs].remove(fi);
        }
    }
    let rest = sides.clone();
    let mut lit = None;
    if let Some((d, (ts, ti))) = drag.and_then(|d| d.target.map(|x| (d, x))) {
        let ti = ti.min(sides[ts].len());
        sides[ts].insert(ti, d.name.clone());
        lit = Some((ts, ti));
    }
    y = bar_preview(ui, st, R::new(b.x, y, b.w, 46), &sides, lit);
    let hint = match drag {
        None => "тащи модуль, куда нужно · правый щелчок убирает",
        Some(d) if d.target.is_some() => "отпусти — встанет сюда",
        Some(d) if d.out && d.from.is_some() => "отпусти — уйдёт из бара",
        Some(_) => "неси в ряд: слева, по центру или справа",
    };
    ui.text_in(PX, R::new(b.x, y, b.w, 20), hint, if drag.is_some() { t.ember } else { t.text_faint });
    y += 24;
    let lw = 96;
    let mut areas = [R::new(0, 0, 0, 0); 3];
    let mut hit = vec![];
    // что где стоит: имя, место, вид, действие; рисуем разом, когда известны все места
    let mut put: Vec<(String, R, Chip, Option<Act>)> = vec![];
    // щель под фишку в руке; подписи и рамки едут тем же ходом, что и фишки
    let mut gap = None;
    let mut shelves: Vec<(&str, i32)> = vec![];
    let hand = drag.map(|d| chip_w(ui, &d.name));
    for (si, list) in rest.iter().enumerate() {
        let mut area = R::new(b.x + lw, y, b.w - lw, 0);
        let ws: Vec<i32> = list.iter().map(|m| chip_w(ui, m)).collect();
        let base = flow(&ws, area);
        // пока несут, в каждом ряду хватает места и на гостя: ряды под рукой не прыгают
        let mut full = ws.clone();
        full.extend(hand);
        area.h = flow(&full, area).last().map_or(CHIP_H, |r| r.bottom() - area.y - 5) + 10;
        let here = lit.filter(|l| l.0 == si);
        if let (Some((_, ti)), Some(w)) = (here, hand) {
            full = ws.clone();
            full.insert(ti, w);
        }
        let from = drag.and_then(|d| d.from).filter(|f| f.0 == si).map(|f| f.1);
        let mut i = 0;
        for (j, r) in flow(&full, area).into_iter().enumerate().take(ws.len() + here.is_some() as usize) {
            if here.is_some_and(|h| h.1 == j) {
                gap = Some(r);
                continue;
            }
            // место в настройках: взятая фишка из ряда ещё не вынута
            let at = i + from.is_some_and(|f| f <= i) as usize;
            put.push((list[i].clone(), r, Chip::Bar, Some(Act::SModDrag(si, at))));
            i += 1;
        }
        hit.extend(base.iter().enumerate().map(|(j, r)| (si, j, *r)));
        areas[si] = area;
        y += area.h + 6;
    }
    *ed.rects.borrow_mut() = hit;
    ed.areas.set(areas);

    // добавить: всё, чего нет в баре, и разделитель (их можно сколько угодно)
    y += 6;
    let head = y;
    y += 34;
    // и модули-скрипты из ~/.config/yami/scripts
    let plugs = crate::plugins::available();
    // взятая из бара фишка своего места в сетке ещё не заняла: сетка под рукой не ходит
    let used = |m: &str| m != "sep" && [&s.bar_left, &s.bar_center, &s.bar_right].iter().any(|l| l.iter().any(|x| x == m));
    let known = |m: &str| SHELVES.iter().any(|x| x.1.contains(&m));
    let extra: Vec<&str> = ALL_MODULES.iter().map(|m| m.0).filter(|m| !known(m)).chain(plugs.iter().map(|p| p.as_str())).collect();
    let cw = (b.w - lw) / 3;
    for (name, mods) in SHELVES {
        let own = if name == "разное" { &extra[..] } else { &[] };
        let free: Vec<&str> = mods.iter().chain(own).copied().filter(|m| !used(m)).collect();
        if free.is_empty() {
            continue;
        }
        shelves.push((name, y));
        for (i, m) in free.iter().enumerate() {
            let r = R::new(b.x + lw + i as i32 % 3 * cw, y + i as i32 / 3 * (CHIP_H + 2), cw - 6, CHIP_H);
            if drag.is_some_and(|d| d.from.is_none() && d.name == *m) {
                ui.cv.ants(r, t.border, 2, 0);
                continue;
            }
            put.push((m.to_string(), r, Chip::Shelf, Some(Act::SModNew(m.to_string()))));
        }
        y += (free.len() as i32 + 2) / 3 * (CHIP_H + 2) + 6;
    }
    let bin = R::new(b.x, head, b.w, y + 32 - head);
    ed.bin.set(bin);

    // в руке — тоже фишка: отпустят, и она полетит отсюда
    if let (Some(d), Some(w)) = (drag, hand) {
        put.push((d.name.clone(), R::new(d.x - d.off.0.min(w - 6), d.y - d.off.1, w, CHIP_H), Chip::Hand, None));
    }
    let ms = if s.anim() && !st.still { 170.0 * s.anim_speed.max(0.1) } else { 0.0 };
    let mut want: Vec<(&str, (i32, i32))> = put.iter().map(|p| (p.0.as_str(), (p.1.x - b.x, p.1.y - b.y))).collect();
    // у рамок — верх и высота, у подписей — верх
    want.extend(areas.iter().zip(["\0left", "\0center", "\0right"]).map(|(a, n)| (n, (a.h, a.y - b.y))));
    want.extend([("\0add", (0, head - b.y)), ("\0end", (0, y - b.y))]);
    want.extend(shelves.iter().map(|(n, y)| (*n, (0, y - b.y))));
    let at = slide(&mut ed.slides.borrow_mut(), &want, ms);
    ui.anim |= (0..want.len()).any(|i| at[i] != want[i].1 && put.get(i).is_none_or(|p| p.2 != Chip::Hand));

    let n = put.len();
    for si in 0..3 {
        let (h, ay) = at[n + si];
        let (here, a) = (lit.is_some_and(|l| l.0 == si), R::new(areas[si].x, b.y + ay, areas[si].w, h));
        ui.cv.pxbox(a, &BoxStyle::new(if here { t.code_bg.lerp(t.selection, 0.3) } else { t.code_bg }, if here { t.ember } else { t.border }));
        ui.text_in(PX, R::new(b.x, a.y + 8, lw - 8, 20), side_name(si, crate::bar::vert(s)), if here { t.ember } else { t.text_dim });
        if rest[si].is_empty() && !here {
            ui.text_in(PX, R::new(a.x + 12, a.y, a.w - 20, a.h), "пусто", t.text_faint);
        }
    }
    if let Some(r) = gap {
        ui.cv.ants(r, t.ember, 2, 0);
    }
    title(ui, b.x, b.y + at[n + 3].1, b.w, "добавить");
    for (i, (name, _)) in shelves.iter().enumerate() {
        ui.text_in(PX, R::new(b.x, b.y + at[n + 5 + i].1 + 3, lw - 8, 20), name, t.text_faint);
    }
    // заметный вход для своих скрипт-модулей (#52)
    ui.button(R::new(b.x + lw, b.y + at[n + 4].1 + 2, 200, 26), "папка скриптов", "folder", Tone::Ghost, false, true, Act::SCycle("scripts_open"));
    if drag.is_some_and(|d| d.out && d.from.is_some()) {
        ui.cv.fill(bin, t.blood.alpha(0.22));
        ui.cv.ants(bin, t.ember, 2, 0);
    }

    // едущие — поверх стоящих, та, что в руке, — поверх всех
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|i| (put[*i].2 == Chip::Hand, at[*i] != want[*i].1));
    for i in order {
        let (m, r, kind, act) = &put[i];
        if *kind == Chip::Hand {
            yami_px::gfx::text_layer();
            chip(ui, *r, m, Chip::Hand, false);
            continue;
        }
        let moving = at[i] != want[i].1;
        // убранная летит в сетку ещё фишкой и ложится строкой
        let kind = if moving && b.y + at[i].1 < head { Chip::Bar } else { *kind };
        let hov = drag.is_none() && !moving && ui.hover(*r);
        chip(ui, R::new(b.x + at[i].0, b.y + at[i].1, r.w, r.h), m, kind, hov);
        let Some(act) = act else { continue };
        ui.zone(*r, act.clone(), Cur::Grab);
        if let (Act::SModDrag(si, i), true) = (act, hov && m != "sep") {
            ui.zone(R::new(r.x, r.y, 26, r.h), Act::SModDel(*si, *i), Cur::Pointer);
        }
    }
}

/// живое мини-превью бара с текущими цветами, формой и модулями
fn bar_preview(ui: &mut Ui, st: &State, r: R, [left, center, right]: &[Vec<String>; 3], lit: Option<(usize, usize)>) -> i32 {
    let t = ui.t;
    let s = &st.set;
    ui.cv.pxbox(r, &BoxStyle::new(t.bg, t.border));
    let inner = r.inset(4);
    ui.cv.push_clip(inner);
    if let Some(img) = &st.wall {
        let k = (inner.w as f32 / img.w.max(1) as f32).max(inner.h as f32 / img.h.max(1) as f32);
        let (dw, dh) = ((img.w as f32 * k).ceil() as i32, (img.h as f32 * k).ceil() as i32);
        ui.cv.image_scaled(img, R::new(inner.x + (inner.w - dw) / 2, inner.y + (inner.h - dh) / 2, dw, dh), 1.0);
    }
    let bh = 22;
    let pad = if s.bar_float || s.bar_islands { 6 } else { 0 };
    let bar = R::new(inner.x + pad, inner.y + (inner.h - bh) / 2, inner.w - pad * 2, bh);
    let draw_pill = |ui: &mut Ui, pr: R| {
        ui.cv.pxbox(pr, &BoxStyle::new(t.glass_panel(), t.border).shadow(if s.bar_float || s.bar_islands { 2 } else { 0 }));
    };
    if !s.bar_islands {
        draw_pill(ui, bar);
    }
    let chip_len = |m: &str| match m {
        "sep" => 5,
        "workspaces" => 36,
        "tasks" => 54,
        "clock" => 36,
        "media" => 44,
        _ => 18,
    };
    let draw_mod = |ui: &mut Ui, x: i32, m: &str, on: bool| -> i32 {
        let w = chip_len(m);
        // та, что сейчас в руке
        if on {
            ui.cv.plate(R::new(x, bar.y + 4, w, bar.h - 8), t.ember);
            return w + if s.bar_islands { 8 } else { 4 };
        }
        if m == "sep" {
            ui.cv.fill(R::new(x + 2, bar.y + 6, 1, bar.h - 12), t.border);
            return w + 3;
        }
        let mr = R::new(x, bar.y + 3, w, bar.h - 6);
        if s.bar_islands {
            draw_pill(ui, R::new(x - 2, bar.y, w + 4, bar.h));
        }
        let col = match m {
            "launcher" | "workspaces" | "clock" => t.red,
            "tasks" | "media" => t.surface_hi,
            _ => t.text_faint.alpha(0.65),
        };
        if m == "workspaces" {
            for i in 0..3 {
                ui.cv.dot_mark(R::new(mr.x + i * 11, mr.y + 4, 8, 8), if i == 0 { t.red } else { t.border });
            }
        } else if m == "clock" {
            ui.cv.dot_mark(R::new(mr.x + 2, mr.y + 5, mr.w - 4, 6), t.text_dim);
        } else {
            ui.cv.dot_mark(R::new(mr.x + 2, mr.y + 4, mr.w - 4, 8), col);
        }
        w + if s.bar_islands { 8 } else { 4 }
    };
    // слева
    let mut lx = bar.x + 6;
    for (i, m) in left.iter().enumerate() {
        if lx > bar.x + bar.w / 2 - 20 {
            break;
        }
        lx += draw_mod(ui, lx, m, lit == Some((0, i)));
    }
    // справа
    let rtot: i32 = right.iter().map(|m| chip_len(m) + if s.bar_islands { 8 } else { 4 }).sum();
    let rstart = (bar.right() - 6 - rtot).max(lx + 10);
    let mut rx = rstart;
    for (i, m) in right.iter().enumerate() {
        if rx + chip_len(m) > bar.right() - 4 {
            break;
        }
        rx += draw_mod(ui, rx, m, lit == Some((2, i)));
    }
    // по центру
    let ctot: i32 = center.iter().map(|m| chip_len(m) + if s.bar_islands { 8 } else { 4 }).sum();
    // середина уступает место краям, как на настоящем баре
    let mut cx = (bar.x + (bar.w - ctot) / 2).min(rstart - 6 - ctot).max(lx + 6);
    for (i, m) in center.iter().enumerate() {
        if cx + chip_len(m) > rstart {
            break;
        }
        cx += draw_mod(ui, cx, m, lit == Some((1, i)));
    }
    ui.cv.pop_clip();
    r.bottom() + 8
}

/// вкладка «бар» → вид: форма бара, отступы, разделители, вид часов и процессора
pub(crate) fn tab_bar_look(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    // где и какой: слева схема экрана (край — щелчком прямо по ней), справа форма
    let mut y = title(ui, b.x, b.y, b.w, "где бар и какой");
    let cw = (b.w - 24) / 3;
    let col = |i: i32| b.x + i * (cw + 12);
    let mw = cw + 12 + cw / 2;
    let mh = crate::screenmap::draw(ui, st, R::new(b.x + 4, y + 4, mw - 8, 200), crate::screenmap::Pick::Bar);
    let rx = b.x + mw + 12;
    let rw = b.right() - rx;
    let edge = crate::widgets::name_of(crate::bar::EDGES, &s.bar_pos);
    opt_btn(ui, R::new(rx, y + 4, rw, 26), "край экрана", edge, Act::SCycle("bar_pos"));
    ui.toggle(R::new(rx, y + 38, rw, 40), "плавает", "отступ от краёв, тень", s.bar_float, Act::SBool("bar_float"));
    ui.toggle(R::new(rx, y + 84, rw, 40), "островки", "каждый модуль — своя плашка", s.bar_islands, Act::SBool("bar_islands"));
    ui.toggle(R::new(rx, y + 130, rw, 40), "раздельный", "три плашки: начало, центр, конец", s.bar_split, Act::SBool("bar_split"));
    let len = if crate::bar::vert(s) { "высота, %" } else { "ширина, %" };
    num_btn(ui, R::new(rx, y + 176, rw, 26), len, s.num("bar_width_pc"), "bar_width_pc");
    num_btn(ui, R::new(rx, y + 208, rw, 26), "отступ от краёв", s.num("bar_margin"), "bar_margin");
    let align = if s.bar_center_align != "after-left" { "по центру" } else if crate::bar::vert(s) { "под верхними" } else { "за левыми" };
    opt_btn(ui, R::new(rx, y + 240, rw, 26), "модули середины", align, Act::SCycle("bar_center_align"));
    let shape = if s.bar_islands {
        "островки модулей"
    } else if s.bar_split {
        "раздельный (3 плашки)"
    } else if crate::bar::strip(s) {
        if crate::bar::vert(s) { "столбец во всю высоту" } else { "полоса во всю ширину" }
    } else if s.bar_float {
        "плашка с отступом"
    } else {
        "плашка у края"
    };
    ui.text_in(PX, R::new(rx + 4, y + 272, rw - 4, 20), shape, t.text_faint);
    let mut bot = y + 292;
    if crate::bar::vert(s) {
        bot += ui.wrap(PX, R::new(rx + 4, y + 292, rw - 4, 40), "сбоку: левые модули сверху, правые снизу", t.text_faint, 2);
    }
    ui.wrap(PX, R::new(b.x + 4, y + mh + 4, mw - 8, 40), "щёлкни край на схеме — бар переедет туда", t.text_faint, 2);
    y = bot.max(y + mh + 24) + 10;
    y += 40;
    y = title(ui, b.x, y, b.w, "отступы и разделители");
    let style = match s.bar_sep.as_str() {
        "line" => "черта",
        "blocks" => "клетки",
        "gap" => "пусто",
        _ => "точки",
    };
    let color = match s.bar_sep_color.as_str() {
        "accent" => "акцент",
        "dim" => "тусклый",
        _ => "рамка",
    };
    let cpu = match s.cpu_style.as_str() {
        "graph" => "график",
        "number" => "число",
        _ => "шкала",
    };
    // два столбца: подписи на любом из восьми языков влезают целиком; числа — стрелками или колесом
    let hw = (b.w - 12) / 2;
    let mut i = 0;
    let mut cell = |y: &mut i32| {
        let r = R::new(b.x + (i % 2) * (hw + 12), *y, hw, 26);
        i += 1;
        if i % 2 == 0 {
            *y += 32;
        }
        r
    };
    opt_btn(ui, cell(&mut y), "разделитель", style, Act::SCycle("bar_sep"));
    opt_btn(ui, cell(&mut y), "цвет", color, Act::SCycle("bar_sep_color"));
    num_btn(ui, cell(&mut y), "ширина", s.num("bar_sep_w"), "bar_sep_w");
    num_btn(ui, cell(&mut y), "промежуток", s.num("bar_gap"), "bar_gap");
    let (pl, pr) = if crate::bar::vert(s) { ("край сверху", "край снизу") } else { ("край слева", "край справа") };
    num_btn(ui, cell(&mut y), pl, s.num("bar_pad_l"), "bar_pad_l");
    num_btn(ui, cell(&mut y), pr, s.num("bar_pad_r"), "bar_pad_r");
    num_btn(ui, cell(&mut y), "до окон", s.num("bar_mid"), "bar_mid");
    num_btn(ui, cell(&mut y), "зазор окон", s.num("bar_task_gap"), "bar_task_gap");
    num_btn(ui, cell(&mut y), "кнопка окна", s.num("task_width"), "task_width");
    opt_btn(ui, cell(&mut y), "цп/память", cpu, Act::SCycle("cpu_style"));
    // #11: трей одной стрелкой, температура столбиком
    opt_btn(ui, cell(&mut y), "трей", if s.tray_mode == "arrow" { "стрелкой" } else { "значки" }, Act::SCycle("tray_mode"));
    opt_btn(ui, cell(&mut y), "температура", if s.temp_style == "compact" { "коротко" } else { "как цп" }, Act::SCycle("temp_style"));
    // #13: эквалайзер модуля и всплывашки музыки, что всплывашка показывает
    let eq = if s.media_viz == "off" { "выкл" } else { crate::widgets::name_of(crate::viz::STYLES, &s.media_viz) };
    opt_btn(ui, cell(&mut y), "визуализатор", eq, Act::SCycle("media_viz"));
    opt_btn(ui, cell(&mut y), "окно музыки", crate::widgets::name_of(crate::config::MEDIA_VIEWS, &s.media_view), Act::SCycle("media_view"));
    y += 6;
    // переключатели — в три столбца, они короче
    let toggles: [(&str, bool, &'static str); 9] = [
        ("часы с секундами", s.clock_seconds, "clock_seconds"),
        ("дата в часах", s.clock_date, "clock_date"),
        ("трей клетками", s.tray_pixel, "tray_pixel"),
        // #21: ноутбук от сети — заряженная батарея в баре не нужна
        ("прятать полную батарею", s.bat_hide_full, "bat_hide_full"),
        ("приватность: микрофон", s.privacy_mic, "privacy_mic"),
        ("камера", s.privacy_cam, "privacy_cam"),
        ("показ экрана", s.privacy_screen, "privacy_screen"),
        ("12-часовой формат", s.clock_12, "clock_12"),
        ("экранная клавиатура", s.bar_osk, "bar_osk"),
    ];
    for (j, (label, on, k)) in toggles.into_iter().enumerate() {
        if !k.is_empty() {
            ui.toggle(R::new(b.x + (j as i32 % 2) * (hw + 12), y + (j as i32 / 2) * 32, hw, 26), label, "", on, Act::SBool(k));
        }
    }
    y += 5 * 32 + 8;
    // панель управления (control.rs): какие плитки в её ряду, по порядку включения
    y = title(ui, b.x, y, b.w, "панель управления — ПКМ по пустому месту бара");
    let n = s.control_tiles.len();
    for (i, (k, label, _)) in crate::control::TILES.iter().enumerate() {
        let on = s.control_tiles.iter().any(|x| x == k);
        // ряд полон — новые не включаются
        let can = on || n < crate::control::MAX;
        let r = R::new(col(i as i32 % 3), y + (i as i32 / 3) * 32, cw, 26);
        if can {
            ui.toggle(r, label, "", on, Act::SCtlTile(k));
        } else {
            ui.toggle(r, label, "", false, Act::Block);
        }
    }
    y += crate::control::TILES.len().div_ceil(3) as i32 * 32;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("в ряду до {} плиток", "up to {} tiles in the row", "até {} blocos na fileira", crate::control::MAX), t.text_faint);
}

impl App {
    /// тащим фишку модуля: место считаем по рядам последнего кадра
    pub fn bar_drag(&mut self, a: &Act, zone: R, press: (f64, f64), x: f64, y: f64) {
        let (x, y) = (x as i32, y as i32);
        if self.st.bar_ed.drag.is_none() {
            let (from, name) = match a {
                Act::SModDrag(si, i) => {
                    let l = [&self.st.set.bar_left, &self.st.set.bar_center, &self.st.set.bar_right][*si];
                    let Some(m) = l.get(*i) else { return };
                    (Some((*si, *i)), m.clone())
                }
                Act::SModNew(id) => (None, id.to_string()),
                _ => return,
            };
            let off = (press.0 as i32 - zone.x, press.1 as i32 - zone.y);
            self.st.bar_ed.drag = Some(BDrag { from, name, x, y, off, target: None, out: false });
        }
        let areas = self.st.bar_ed.areas.get();
        let side = areas.iter().position(|r| R::new(r.x - 8, r.y - 8, r.w + 16, r.h + 16).contains(x as f64, y as f64));
        let bin = self.st.bar_ed.bin.get().contains(x as f64, y as f64);
        // место — по середине фишки, а не по курсору: видно, между какими она встаёт
        let w = self.st.bar_ed.drag.as_ref().map_or(0, |d| chip_width(&mut self.res.fonts, &d.name));
        let Some(d) = self.st.bar_ed.drag.as_mut() else { return };
        let mid = x - d.off.0.min(w - 6) + w / 2;
        d.target = side.map(|si| {
            let n = self.st.bar_ed.rects.borrow().iter().filter(|(s, _, r)| *s == si && (r.bottom() + 2 <= y || (r.y - 2 <= y && r.x + r.w / 2 < mid))).count();
            (si, n)
        });
        (d.x, d.y, d.out) = (x, y, bin && side.is_none());
        self.dirty(&SKind::Modal);
    }

    /// отпустили: переставить, над сеткой — убрать из бара, мимо — фишка возвращается на место
    pub fn bar_drop(&mut self) {
        let Some(d) = self.st.bar_ed.drag.take() else { return };
        if let Some((ts, ti)) = d.target {
            let s = &mut self.st.set;
            if let Some((fs, fi)) = d.from {
                let l = s.side_mut(fs);
                if fi < l.len() {
                    l.remove(fi);
                }
            }
            let l = s.side_mut(ts);
            let ti = ti.min(l.len());
            l.insert(ti, d.name);
            self.settings_changed();
        } else if let (true, Some((fs, fi))) = (d.out, d.from) {
            let l = self.st.set.side_mut(fs);
            if fi < l.len() {
                l.remove(fi);
            }
            self.settings_changed();
        }
        self.dirty(&SKind::Modal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_module_has_one_shelf_and_a_known_icon() {
        for (m, _) in ALL_MODULES {
            assert!(SHELVES.iter().map(|s| s.1.iter().filter(|x| *x == m).count()).sum::<usize>() == 1, "{m}");
            assert!(*m == "sep" || mod_icon(m) != "term", "{m}: no icon");
        }
    }

    #[test]
    fn chips_ride_and_equal_separators_do_not_swap() {
        let mut old = vec![];
        let ms = 1000.0;
        assert_eq!(slide(&mut old, &[("sep", (0, 0)), ("cpu", (20, 0)), ("sep", (90, 0))], ms), [(0, 0), (20, 0), (90, 0)]);
        // первый разделитель вынули: второй подвинулся сам, а не прилетел с чужого места
        let at = slide(&mut old, &[("cpu", (0, 0)), ("sep", (70, 0))], ms);
        assert!(at[0].0 >= 18 && at[1].0 == 0 || at[1].0 >= 88, "{at:?}");
        old.iter_mut().for_each(|s| s.at -= std::time::Duration::from_secs(2));
        assert_eq!(slide(&mut old, &[("cpu", (0, 0)), ("sep", (70, 0))], ms), [(0, 0), (70, 0)]);
    }
}
