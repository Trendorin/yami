// Настройки шелла: ~/.config/yami/shell.json (до 3.0 — ~/.config/yami-shell.json, его переносит
// dirs.rs, а до переноса читается он). Меняются в панели настроек (Mod+S),
// перетаскиванием виджетов и руками — файл перечитывается на лету.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use yami_px::paths::{config_dir, data_dir, home, state_dir, write_atomic};

pub fn settings_path() -> PathBuf {
    yami_px::paths::shell_settings()
}

/// папка модульных конфигов (~/.config/yami/conf.d): файлы *.json/*.jsonc накладываются поверх shell.json
pub fn conf_dir() -> PathBuf {
    yami_px::paths::yami_dir().join("conf.d")
}

/// снять // и /* */ комментарии и хвостовые запятые перед } или ] (JSONC для ручного редактирования)
pub fn strip_jsonc(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    let mut in_str = false;
    while i < b.len() {
        if in_str {
            out.push(b[i]);
            if b[i] == b'\\' && i + 1 < b.len() {
                i += 1;
                out.push(b[i]);
            } else if b[i] == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b[i] == b'"' {
            in_str = true;
            out.push(b[i]);
            i += 1;
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                if b[i] == b'\n' {
                    out.push(b'\n');
                }
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    // убрать хвостовые запятые перед '}' или ']'
    let mut clean = Vec::with_capacity(out.len());
    let mut j = 0;
    in_str = false;
    while j < out.len() {
        if in_str {
            clean.push(out[j]);
            if out[j] == b'\\' && j + 1 < out.len() {
                j += 1;
                clean.push(out[j]);
            } else if out[j] == b'"' {
                in_str = false;
            }
            j += 1;
            continue;
        }
        if out[j] == b'"' {
            in_str = true;
            clean.push(out[j]);
            j += 1;
        } else if out[j] == b',' {
            let mut k = j + 1;
            while k < out.len() && out[k].is_ascii_whitespace() {
                k += 1;
            }
            if k < out.len() && matches!(out[k], b'}' | b']') {
                j += 1;
                continue;
            }
            clean.push(out[j]);
            j += 1;
        } else {
            clean.push(out[j]);
            j += 1;
        }
    }
    String::from_utf8_lossy(&clean).into_owned()
}

/// список файлов conf.d/*.json(c) в лексикографическом порядке
pub fn conf_files(dir: &std::path::Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e, "json" | "jsonc"))
        })
        .collect();
    files.sort();
    files
}

/// слепок mtime shell.json и всех файлов conf.d/ (для живой перезагрузки)
pub fn conf_stamp() -> (Option<std::time::SystemTime>, Vec<(PathBuf, Option<std::time::SystemTime>)>) {
    let base = std::fs::metadata(settings_path()).and_then(|m| m.modified()).ok();
    let extra = conf_files(&conf_dir())
        .into_iter()
        .map(|p| {
            let m = std::fs::metadata(&p).and_then(|md| md.modified()).ok();
            (p, m)
        })
        .collect();
    (base, extra)
}

/// прочитать JSON-объект (с поддержкой JSONC) из файла, различая отсутствие файла и ошибку синтаксиса
pub fn read_json_obj_checked(p: &std::path::Path) -> Result<Option<serde_json::Map<String, serde_json::Value>>, String> {
    let raw = match std::fs::read_to_string(p) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let clean = strip_jsonc(&raw);
    match serde_json::from_str::<serde_json::Value>(&clean) {
        Ok(serde_json::Value::Object(m)) => Ok(Some(m)),
        Ok(_) => Err("top-level JSON value must be an object".into()),
        Err(e) => Err(e.to_string()),
    }
}

/// прочитать JSON-объект (с поддержкой JSONC) из файла
pub fn read_json_obj(p: &std::path::Path) -> Option<serde_json::Map<String, serde_json::Value>> {
    read_json_obj_checked(p).ok().flatten()
}

/// собрать сырые слои настроек (shell.json + conf.d/*.json(c)) и список файлов с ошибками синтаксиса
pub fn load_raw_layers() -> (serde_json::Map<String, serde_json::Value>, Vec<(PathBuf, String)>) {
    let mut map = serde_json::Map::new();
    let mut errs = Vec::new();
    let base = settings_path();
    match read_json_obj_checked(&base) {
        Ok(Some(o)) => map.extend(o),
        Ok(None) => {}
        Err(e) => errs.push((base, e)),
    }
    for f in conf_files(&conf_dir()) {
        match read_json_obj_checked(&f) {
            Ok(Some(o)) => map.extend(o),
            Ok(None) => {}
            Err(e) => errs.push((f, e)),
        }
    }
    (map, errs)
}

/// единая точка сохранения shell.json: сохраняет неизвестные ключи пользователя, пишет атомарно и обновляет last-good
pub fn save_preserving_unknown(s: &Settings) -> std::io::Result<String> {
    let j = s.to_json();
    let p = settings_path();
    let out = if let Some(mut disk) = read_json_obj(&p) {
        if let Some(new_obj) = serde_json::from_str::<serde_json::Value>(&j).ok().and_then(|v| v.as_object().cloned()) {
            for (k, v) in new_obj {
                disk.insert(k, v);
            }
            serde_json::to_string_pretty(&serde_json::Value::Object(disk)).map(|t| t + "\n").unwrap_or_else(|_| j.clone())
        } else {
            j.clone()
        }
    } else {
        j.clone()
    };
    write_atomic(&p, &out)?;
    Settings::save_last_good(&out);
    Ok(j)
}

/// собрать итоговый JSON: shell.json + наложенные по порядку файлы conf.d/*.json
pub fn layered_json_from(p: &std::path::Path, dir: &std::path::Path) -> Option<String> {
    let mut map = match std::fs::read_to_string(p) {
        Ok(raw) => {
            let clean = strip_jsonc(&raw);
            serde_json::from_str::<serde_json::Value>(&clean).ok()?.as_object()?.clone()
        }
        Err(_) => serde_json::Map::new(),
    };
    let files = conf_files(dir);
    if map.is_empty() && files.is_empty() && !p.exists() {
        return None;
    }
    for f in files {
        if let Some(obj) = read_json_obj(&f) {
            for (k, v) in obj {
                map.insert(k, v);
            }
        }
    }
    serde_json::to_string(&serde_json::Value::Object(map)).ok()
}

/// анимация одной группы панелей (настройки → анимации): узор появления и закрытия ("" — общий
/// `reveal`, "none" — сразу), множитель длительности, движение (всплытие, въезд карточек)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Anim {
    pub open: String,
    pub close: String,
    pub speed: f32,
    pub motion: bool,
}

impl Default for Anim {
    fn default() -> Self {
        Anim { open: String::new(), close: String::new(), speed: 1.0, motion: true }
    }
}

/// группы анимаций: id (ключ в `anims`), имя, что в неё входит, длительность открытия в мс при ×1
pub const ANIM_GROUPS: [(&str, &str, &str, f32); 7] = [
    ("windows", "окна", "запуск, настройки, питание, обои", 230.0),
    ("apps", "программы", "их окна открываются и закрываются", 140.0),
    ("popups", "всплывашки бара", "звук, сеть, музыка, календарь", 190.0),
    ("menus", "меню", "трей, док, окна, виджеты", 140.0),
    ("notifs", "уведомления", "карточки и громкость (OSD)", 160.0),
    ("widgets", "виджеты", "на столе и их панель", 320.0),
    ("dock", "док", "появление и скрытие", 200.0),
];
/// узоры проявления: id и имя ("" — как везде)
pub const REVEALS: [&str; 12] = ["dither", "blocks", "scan", "noise", "wipe", "iris", "split", "rain", "diamond", "spiral", "fade", "none"];
/// длительность открытия группы при ×1, мс
pub fn anim_base(g: &str) -> f32 {
    ANIM_GROUPS.iter().find(|x| x.0 == g).map_or(230.0, |x| x.3)
}
/// шаги длительности группы
pub const ANIM_SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Widget {
    pub id: u32,
    /// clock | graph | net | media | cal | note
    pub kind: String,
    pub on: bool,
    pub x: i32,
    pub y: i32,
    /// graph: cpu | ram | temp | gpu | swap
    pub source: String,
    /// bars | line | blocks | wave | dots
    pub style: String,
    /// scroll | rise | flicker | none
    pub anim: String,
    /// s | m | l
    pub size: String,
    /// accent | bright | ok | warn | text
    pub color: String,
    /// подложка-панель или прямо по обоям
    pub frame: bool,
    pub label: bool,
    /// часы: секунды, дата; заметка: текст
    pub seconds: bool,
    pub date: bool,
    pub text: String,
    /// часы: выравнивание текста (left | center | right)
    pub align: String,
    /// свой размер виджета в пикселях (0 — авто по пресету s/m/l)
    pub w: i32,
    pub h: i32,
    /// стиль циферблата часов: digits | stack | outline | day | analog | arc
    pub clock_style: String,
    /// шрифт цифр часов: пусто — как у шелла, иначе «Семейство» или «Семейство:style=Bold» (dialfont.rs)
    pub clock_font: String,
    /// форма подложки: square | round | line
    pub plate_shape: String,
    /// заливка подложки: glass | solid | tint | clear
    pub plate_tone: String,
    /// тень подложки: hard | soft | none
    pub plate_shadow: String,
    /// непрозрачность виджета (0.2..=1.0)
    pub opacity: f32,
    /// рисовать часы за объектом на обоях (глубина)
    pub depth_behind: bool,
    /// музыка: card | poster | strip; сцена: stage | vinyl | lyrics | city; пусто — первая
    pub layout: String,
    /// обложка у музыки и сцены (cover::STYLES); пусто — как в настройках музыки
    pub cover: String,
}

impl Default for Widget {
    fn default() -> Self {
        Widget {
            id: 0,
            kind: "clock".into(),
            on: true,
            x: -1,
            y: -1,
            source: "cpu".into(),
            style: "bars".into(),
            anim: "scroll".into(),
            size: "m".into(),
            color: "accent".into(),
            frame: true,
            label: true,
            seconds: true,
            date: true,
            text: String::new(),
            align: "left".into(),
            w: 0,
            h: 0,
            clock_style: "digits".into(),
            clock_font: String::new(),
            plate_shape: "square".into(),
            plate_tone: "glass".into(),
            plate_shadow: "hard".into(),
            opacity: 1.0,
            depth_behind: false,
            layout: String::new(),
            cover: String::new(),
        }
    }
}

impl Widget {
    pub fn new(id: u32, kind: &str) -> Widget {
        let mut w = Widget { id, kind: kind.into(), ..Default::default() };
        if kind == "clock" {
            w.frame = false;
        }
        w
    }
}

/// методы клика тачпада: ключ — в конфиг niri/hyprland, подпись — для настроек
pub const TOUCHPAD_CLICK_METHODS: &[(&str, &str)] = &[("clickfinger", "пальцами"), ("button-areas", "кнопкой снизу")];
/// методы прокрутки тачпада: ключ — в конфиг niri, подпись — для настроек
pub const TOUCHPAD_SCROLL_METHODS: &[(&str, &str)] = &[("two-finger", "двумя пальцами"), ("edge", "по краю"), ("on-button-down", "кнопкой")];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// язык интерфейса: "" — по языку системы, иначе код из yami_px::i18n::LANGS ("ru", "en", "pt-BR", "de"…)
    pub lang: String,
    // цвет: пресет или свой акцент (#rrggbb, пусто — пресет)
    pub palette: String,
    pub accent: String,
    pub tint: f32,
    /// светлая тема (бумага вместо графита) для шелла и всего, что красит recolor
    pub light: bool,
    /// общий вид всех модулей (style.json): yami — пиксельный, plain — нейтральный
    pub preset: String,
    /// notch | round | square; пусто — как у пресета
    pub corners: String,
    /// радиус скругления; -1 — как у пресета
    pub radius: i32,
    /// hard | soft | none; пусто — как у пресета
    pub shadow: String,
    /// значки, переключатели и прочие мелочи шелла и модулей: pixel | line; пусто — как у пресета
    pub style_icons: String,
    /// толщина линий гладких значков: thin | bold; пусто — обычная
    pub style_stroke: String,
    /// шкалы и ползунки: cells | solid; пусто — как у пресета
    pub style_gauges: String,
    /// грань на кнопках: on | off; пусто — как у пресета
    pub style_bevel: String,
    /// свои цвета поверх выведенных из акцента (ключи — как в palette.json)
    pub colors: std::collections::BTreeMap<String, String>,

    // вид
    pub glass: f32,
    /// яркость панелей: 0 — графит почти чёрный, 1 — заметно светлее
    pub lift: f32,
    /// плотность карточек, графиков и полей внутри панелей
    pub inner: f32,
    /// затемнение стола под меню и настройками
    pub dim: f32,
    pub blur_shell: bool,
    pub blur_term: bool,
    pub animations: bool,
    /// множитель длительности анимаций: 0.5 — быстрее, 2 — медленнее
    pub anim_speed: f32,
    /// узор проявления: dither | scan | noise | wipe | blocks (yami-px gfx::Reveal)
    pub reveal: String,
    /// крупность клеток проявления, 1–4
    pub reveal_grain: i32,
    /// закрывать панели с анимацией (иначе — сразу)
    pub anim_close: bool,
    /// новая тема и обои расходятся волной от курсора (wave.rs)
    pub theme_wave: bool,
    /// свои анимации групп панелей (ANIM_GROUPS); нет ключа — как везде
    pub anims: std::collections::BTreeMap<String, Anim>,
    /// строки развёртки поверх панелей шелла
    pub scanlines: bool,
    /// лёгкий режим для слабых и виртуальных машин (lite.rs): без размытия, без анимаций шелла
    /// и niri, неактивные окна непрозрачные; свои настройки эффектов при этом не меняются
    pub lite: bool,
    /// части yami в конфиге niri (niricfg.rs): вид niri от yami, клавиши, правила окон, цвета и
    /// курсор, экраны. Выключенная часть просто не включается в yami.kdl: тогда решает твой config.kdl
    pub niri_look: bool,
    pub niri_keys: bool,
    pub niri_rules: bool,
    pub niri_colors: bool,
    pub niri_screens: bool,
    /// режим «стол»: все окна плавают, у каждого заголовок как в DE
    pub stacking: bool,
    /// фокус за мышью в ленте (у niri флаг из include своим конфигом не выключить — потому настройка)
    pub focus_follows_mouse: bool,
    /// фокус за мышью листает ленту: мышь у края экрана доводит соседнюю колонку в вид (niri: без max-scroll-amount)
    pub edge_scroll: bool,
    /// тачпад: касание = щелчок, «естественная» прокрутка (флаги niri из include тоже не снять)
    pub touchpad_tap: bool,
    pub touchpad_natural: bool,
    /// тачпад: отключать при печати, тащить касанием, средняя кнопка тремя пальцами
    pub touchpad_dwt: bool,
    pub touchpad_drag: bool,
    pub touchpad_middle: bool,
    /// тачпад: clickfinger | button-areas; two-finger | edge | on-button-down; скорость -1..1
    pub touchpad_click_method: String,
    pub touchpad_scroll_method: String,
    pub touchpad_accel: f32,
    /// мышь: естественная прокрутка, для левши, скорость -1..1
    pub pointer_natural: bool,
    pub pointer_left: bool,
    pub pointer_accel: f32,
    pub titlebars: bool,
    /// стиль полосы заголовка в DE: classic | compact | accent
    pub title_style: String,
    /// кнопки управления окном слева (как в macOS), иначе справа
    pub title_left: bool,
    /// «стол»: окно, поднесённое к краю экрана, встаёт в половину, четверть или на весь экран
    pub title_snap: bool,
    /// app-id программ со своей шапкой, через запятую («org.gnome.*» — все с этим началом): наша над ними не нужна
    pub title_off: String,
    /// значки рабочего стола DE (файлы, папки и ярлыки из ~/Desktop)
    pub desk_icons: bool,
    /// папка рабочего стола (пусто — ~/Desktop / XDG DESKTOP)
    pub desk_dir: String,
    /// размер значков на рабочем столе (28..72 px)
    pub desk_icon_size: i32,
    /// шаг сетки рабочего стола (76..148 px)
    pub desk_grid: i32,
    /// сторона раскладки значков: left | right | top
    pub desk_align: String,
    /// сортировка: name | kind | mtime | size
    pub desk_sort: String,
    /// плашка-подложка под подписями значков (выкл — тень на обоях)
    pub desk_label_bg: bool,
    /// показывать скрытые файлы (.dotfiles) на рабочем столе
    pub desk_hidden: bool,
    /// открывать значки стола одним кликом
    pub desk_single_click: bool,
    /// системный значок «Корзина» на рабочем столе
    pub desk_trash: bool,
    /// системный значок «Дом» на рабочем столе
    pub desk_home: bool,
    pub icon_theme: String,
    /// значки программ пиксельными: чистая сетка 16–30 клеток (yami-px pixelate)
    pub icon_pixel: bool,
    /// пиксельные значки — в 4 тонах палитры, а не в своих цветах
    pub icon_tint: bool,
    /// тона окраски: "" — акцент, duo, mono или свой #rrggbb (yami_px::pixel::ramp)
    pub icon_tone: String,
    /// сила окраски 0..1
    pub icon_mix: f32,
    /// обводка пиксельных значков: soft, dark, none
    pub icon_edge: String,
    /// клетка в пикселях, 0 — по размеру значка
    pub icon_cell: i32,
    /// сочность своих цветов: 1 — как в значке
    pub icon_vivid: f32,
    /// свет сверху и тень снизу у пиксельных значков
    pub icon_shade: bool,
    /// свои обои (путь); пусто — пиксельные обои из палитры
    pub wallpaper: String,
    /// своя картинка у монитора: имя выхода (DP-2, eDP-1) → путь; чего нет — общие обои
    pub wall_outputs: std::collections::BTreeMap<String, String>,
    /// украшения (festive.rs): auto — в праздники, on, off
    pub festive: String,
    /// что сыплется поверх обоев (festive::FX) и насколько густо, 1–3
    pub wall_fx: String,
    pub wall_fx_density: i32,
    /// кадров частиц в секунду: каждый кадр — работа композитора на весь экран (#90)
    pub wall_fx_fps: i32,
    /// папка выбора обоев (walls.rs); пусто — ~/Pictures/Wallpapers, папка текущих обоев или ~/Pictures
    pub wall_dir: String,
    /// пикселизация своих обоев: 1 — как есть, дальше клетки крупнее (wall::cell)
    pub wall_pixel: i32,
    pub wall_kanji: bool,
    /// "fill" — заполнить экран (лишнее обрезать), "fit" — вписать целиком, поля цвета фона
    pub wall_fit: String,
    /// окраска своих обоев: "" — как есть, "tint" — оттенок акцента, "palette" — тона палитры с дизерингом
    pub wall_tone: String,
    /// вырезка объектов на обоях (cutout.rs): искать ли и каким уровнем моделей (potato | normal | quality)
    pub cut_on: bool,
    /// сам отключать неудачную вырезку (cutout::quality): узор, пусто, нейросеть не уверена
    pub cut_auto: bool,
    /// решение вручную по обоям: имя файла кэша → использовать объект или нет
    pub cut_over: std::collections::BTreeMap<String, bool>,
    pub cut_tier: String,
    /// край маски объекта: + шире, − уже (px маски 1024); мягкость — размытие края, px
    pub cut_edge: f32,
    pub cut_soft: f32,
    /// затемнение обоев к фону темы: 0 — нет, 0.8 — почти фон
    pub wall_dim: f32,
    /// акцент (а с ним вся палитра) берётся из своих обоев
    pub wall_accent: bool,
    /// схема палитры из обоев (wall.rs SCHEMES)
    pub wall_scheme: String,
    /// свои шаблоны, которые выключены (имена файлов в ~/.config/yami/templates)
    pub templates_off: Vec<String>,
    /// GTK 4 / libadwaita тоже в цветах палитры (при включённом gtk в themeApps)
    pub theme_gtk4: bool,
    /// обои выбирает skwd-wall (skwd.rs): рисует skwd-paper — свои прячутся, нет — картинку рисует шелл
    pub wall_skwd: bool,
    /// акцент и светлая / тёмная тема — из палитры skwd-wall
    pub wall_skwd_colors: bool,

    // бар: модули по сторонам и их порядок
    pub bar_left: Vec<String>,
    pub bar_center: Vec<String>,
    pub bar_right: Vec<String>,
    /// gauge | graph | number
    pub cpu_style: String,
    /// модуль temp: "full" — как цп и память (подпись, шкала или график), "compact" — столбик и число
    pub temp_style: String,
    /// трей: "icons" — значки в баре, "arrow" — одна стрелка, значки во всплывашке
    pub tray_mode: String,
    /// значки трея клетками в тонах палитры, как пиксельные значки дока и лаунчера (#19)
    pub tray_pixel: bool,
    /// модуль bat прячется от сети без зарядки: полная или держит порог заряда (#21)
    pub bat_hide_full: bool,
    pub bar_osk: bool,
    /// модуль privacy (privacy.rs): что из трёх он показывает
    pub privacy_mic: bool,
    pub privacy_cam: bool,
    pub privacy_screen: bool,
    /// огонёк и время записи экрана в баре (recmod.rs)
    pub rec_bar: bool,
    /// полка файлов (shelf.rs): файл, брошенный на бар, сжимается или меняет формат
    pub shelf_on: bool,
    /// во что превращать: по виду файла и всё остальное
    pub shelf_image: String,
    pub shelf_video: String,
    pub shelf_audio: String,
    pub shelf_pack: String,
    /// small | normal | high
    pub shelf_quality: String,
    /// quiet | normal | full: сколько ядер занимать
    pub shelf_power: String,
    /// длинная сторона картинки, высота видео, ширина гифки; 0 — как есть
    pub shelf_side: i32,
    pub shelf_height: i32,
    pub shelf_gif_w: i32,
    pub shelf_gif_fps: i32,
    /// уложить видео в столько мегабайт; 0 — не важно
    pub shelf_fit: i32,
    /// выбросить место, камеру и автора
    pub shelf_strip: bool,
    pub shelf_mute: bool,
    /// очищенному файлу — имя без даты и номера
    pub shelf_anon: bool,
    /// папка для готового; пусто — рядом с исходным
    pub shelf_dir: String,
    /// исходное — в корзину, когда новое готово
    pub shelf_trash: bool,
    pub shelf_copy: bool,
    /// без карточки: бросил — сразу за дело
    pub shelf_now: bool,
    /// выбранное на карточке становится обычным
    pub shelf_keep: bool,
    /// сколько секунд файлы ждут в убранной полке, 0 — пока не уберут
    pub shelf_hold: i32,
    /// сообщить, что готово, если полка убрана
    pub shelf_notify: bool,
    /// чужие программы, которые recolor красит по палитре (THEME_APPS; настройки → цвет → программы,
    /// установщик); выключенную yami не трогает. До 2.7 — appThemes: foot, cava, starship сверх остальных
    pub theme_apps: Vec<String>,
    pub clock_seconds: bool,
    pub clock_date: bool,
    /// 12-часовой формат времени (AM/PM) в баре, часах и центре управления
    pub clock_12: bool,
    /// усиление громкости выше 100% (до 150% с предупреждающим цветом)
    pub vol_boost: bool,
    pub task_width: i32,
    /// разделитель-модуль "sep": dots | line | blocks | gap
    pub bar_sep: String,
    /// ширина места под разделитель, px
    pub bar_sep_w: i32,
    /// border | accent | dim
    pub bar_sep_color: String,
    /// промежуток между модулями, px
    pub bar_gap: i32,
    /// от левого и правого края бара до крайних модулей, px
    pub bar_pad_l: i32,
    pub bar_pad_r: i32,
    /// от модулей по бокам до списка окон (и модулей середины), px
    pub bar_mid: i32,
    /// между кнопками окон, px
    pub bar_task_gap: i32,
    /// версия раскладки бара: 0 — разделители ещё ставились сами по группам (переносим)
    #[serde(default)]
    pub bar_v: u32,
    /// бар отдельной плашкой: отступ от краёв экрана, рамка со всех сторон, тень
    pub bar_float: bool,
    /// режим бара «модули-островки»: каждый модуль — отдельная плавающая панель (#54)
    pub bar_islands: bool,
    /// раздельный бар: левая, центральная и правая группы — три отдельные плашки
    pub bar_split: bool,
    /// свёрнут ли ящик модулей `drawer` в баре (сохраняется между перезапусками)
    pub bar_drawer_closed: bool,
    /// ширина бара в процентах ширины монитора (100 — во всю ширину; меньше — по центру)
    pub bar_width_pc: i32,
    /// отступ плавающего бара от краёв экрана, px
    pub bar_margin: i32,
    /// экраны с баром (имена niri: DP-2, eDP-1); пусто — все. Нет ни одного из них — тоже все (#8)
    pub bar_outputs: Vec<String>,
    /// модули середины: "center" — по центру бара, "after-left" — сразу за левыми
    pub bar_center_align: String,
    /// край экрана с баром: "top" или "bottom"
    pub bar_pos: String,

    // экран входа (yami-greet: login.rs выкладывает их в look.json)
    /// "list" — пользователи списком, "name" — имя вводят сами (список не показывается)
    pub greet_users: String,
    /// обои экрана входа: "desktop" — как на столе, "pixel" — пиксельные из палитры, "plain" — цвет темы
    pub greet_wall: String,
    /// плотность вуали над обоями экрана входа (0.2–0.9)
    pub greet_dim: f32,
    pub greet_clock: bool,
    pub greet_host: bool,
    /// кнопки сна, перезагрузки и выключения (там, где их пускает logind)
    pub greet_power: bool,
    /// погасить мониторы экрана входа через столько минут простоя (0 — никогда)
    pub greet_off: u32,
    pub greet_numlock: bool,

    // система
    pub lock_after: u32,
    /// запирать экран перед любым сном: крышка, systemctl suspend, таймер системы (sleep.rs)
    pub lock_sleep: bool,
    /// отпирать экран блокировки отпечатком пальца (fprintd, #55) и число попыток до пароля
    pub finger_lock: bool,
    pub finger_tries: i32,
    /// автоповорот экрана по акселерометру iio-sensor-proxy (#64)
    pub auto_rotate: bool,
    /// OSD при смене яркости подсветки (ноутбук; bright.rs)
    pub osd_bright: bool,
    /// OSD громкости, раскладки и шторки: каждая всплывашка своим флагом (notif.rs show_osd)
    pub osd_volume: bool,
    pub osd_layout: bool,
    pub osd_curtain: bool,
    /// плитки панели управления (control.rs TILES), по порядку
    pub control_tiles: Vec<String>,
    /// кубики рабочих столов в баре, свои у каждого композитора: ключ niri, hyprland, sway, wlr (workspaces.rs)
    pub workspaces: std::collections::BTreeMap<String, crate::workspaces::WsCfg>,
    /// кнопки всплывашки телефона по порядку: встроенные (phone.rs `BUTTONS`) и свои `c:N`
    pub phone_buttons: Vec<String>,
    /// кнопки виджета телефона (средний — три первые, большой — четыре)
    pub phone_widget: Vec<String>,
    /// свои кнопки телефона: подпись, значок, команда для sh -c (YAMI_PHONE — id устройства)
    pub phone_custom: Vec<crate::phone::PhoneBtn>,
    pub screen_off_after: u32,
    pub dnd: bool,
    pub notif_timeout: u32,
    /// где карточки уведомлений: top-right | top-left | top | bottom-right | bottom-left | bottom
    pub notif_pos: String,
    /// где OSD громкости и яркости: bottom | top | center
    pub osd_pos: String,
    /// отступ карточек уведомлений от края экрана (от бара, если он у того края), px (#8)
    pub notif_offset: i32,
    /// отступ OSD от края экрана (сверху — от низа бара), px; по центру не нужен (#8)
    pub osd_offset: i32,

    /// шторка для трансляций (curtain.rs): "blur", "pixels", "wall"; клетка пикселей в px
    pub curtain_style: String,
    pub curtain_cell: i32,

    // плавающие окна
    pub float_media: bool,
    pub float_pip: bool,
    /// свои app-id через запятую
    pub float_apps: String,
    /// программы, которых не видят зрители трансляций (app-id через запятую): чёрные в показе экрана
    pub cast_hide: String,
    pub float_w: f32,
    pub float_h: f32,
    /// отступы окон (niri gaps/struts, пишутся в rules.kdl): между окнами и от краёв экрана
    /// (сверху — от бара), px
    pub win_gap: i32,
    pub win_left: i32,
    pub win_right: i32,
    pub win_top: i32,
    pub win_bottom: i32,
    /// скругление углов окон, px (0 — прямые); игры и окна на весь экран — всегда прямые
    pub win_radius: i32,
    /// рамка окна, px (0 — без рамки)
    pub win_border: i32,
    /// вид рамки (winlook.rs): "border" — у всех окон, "ring" — только у активного, "off"
    pub win_frame: String,
    /// цвет рамки активного окна: accent, bright, deep, text, line или свой #rrggbb
    pub win_frame_color: String,
    /// переход цвета по рамке
    pub win_frame_fade: bool,
    /// рамка остальных окон: line, deep, none
    pub win_frame_idle: String,
    /// тень окон: off, pixel, soft
    pub win_shadow: String,
    /// непрозрачность окон без фокуса, %
    pub win_idle_opacity: i32,
    /// программы, которые не просвечивают и без фокуса (app-id через запятую)
    pub solid_apps: String,
    /// лента niri: центрировать колонку в фокусе (never, overflow, always)
    pub win_center: String,
    /// ширина новой колонки niri, % (0 — какую попросит программа)
    pub win_column: i32,
    /// отступы, рамки и цвета окон sway — из этих настроек (выкл — из его конфига)
    pub sway_look: bool,

    // док
    pub dock: bool,
    /// bottom | top | left | right
    pub dock_side: String,
    /// монитор дока (имя выхода niri: eDP-1, DP-2); пусто — за фокусом
    pub dock_output: String,
    /// never | smart | always
    pub dock_hide: String,
    pub dock_size: i32,
    /// значки под курсором: wave (волной, с соседями) | grow (один) | lift (подъём) | none
    pub dock_anim: String,
    /// до скольких пикселей растёт значок под курсором (wave и grow)
    pub dock_zoom: i32,
    /// углы панели: auto (как в теме) | notch | steps | round | square; радиус — для steps и round
    pub dock_shape: String,
    pub dock_radius: i32,
    /// glass | solid | none
    pub dock_bg: String,
    pub dock_opacity: f32,
    pub dock_blur: bool,
    pub dock_border: bool,
    pub dock_shadow: bool,
    /// промежуток между значками, поля вокруг них, отступ панели от края экрана
    pub dock_gap: i32,
    pub dock_pad: i32,
    pub dock_margin: i32,
    /// панель во всю длину края, как панель задач
    pub dock_fill: bool,
    /// метки окон под значком: squares | dot | line | none
    pub dock_marks: String,
    /// черта между закреплёнными и просто открытыми
    pub dock_sep: bool,
    /// подпись под курсором: box | round | plain
    pub dock_label_style: String,
    /// прыгать, когда программа просит внимания
    pub dock_urgent: bool,
    /// счётчики и ход дела от программ (com.canonical.Unity.LauncherEntry)
    pub dock_badges: bool,
    /// прыжок значка при запуске
    pub dock_bounce: bool,
    /// запретить менять закреплённые значки дока
    pub dock_locked: bool,
    /// сетка значков в лаунчере вместо списка
    pub launcher_grid: bool,
    /// вид и поиск лаунчера (launchlook.rs): small, normal, large
    pub launcher_size: String,
    /// center, top, bottom
    pub launcher_place: String,
    /// often, name
    pub launcher_order: String,
    /// выбранная строка: fade, box, line
    pub launcher_pick: String,
    /// любимых рядом над списком, 0 — без ряда
    pub launcher_top: i32,
    pub launcher_sub: bool,
    pub launcher_match: bool,
    pub launcher_marks: bool,
    pub launcher_nums: bool,
    pub launcher_hint: bool,
    /// открытую программу показать, а не запускать вторую
    pub launcher_focus: bool,
    /// чего не искать: windows, settings, calc, timer, system
    pub launcher_skip: Vec<String>,
    /// закреплённые (по порядку) и спрятанные программы, id .desktop
    pub launcher_pins: Vec<String>,
    pub launcher_hidden: Vec<String>,
    pub dock_labels: bool,
    pub dock_running: bool,
    pub dock_launcher: bool,
    pub dock_trash: bool,
    pub dock_pins: Vec<String>,

    // курсор: yami (пиксельный в палитре) | system
    pub cursor: String,
    pub cursor_size: i32,
    /// окно настроек, px: 0 — обычный размер (settings.rs SIZE)
    pub settings_w: i32,
    pub settings_h: i32,
    /// окно программ и буфера: ширина и сколько строк видно; выбор обоев: клеток в ряду и рядов.
    /// На маленьком экране окна сами становятся меньше
    pub launcher_w: i32,
    pub launcher_rows: i32,
    pub wall_cols: i32,
    pub wall_rows: i32,
    /// UI-шрифт программ (GTK, Qt, kitty, браузер), px по сетке Tiny5: 0 — по экрану, 16 | 24 | 32
    pub font_size: i32,
    // шрифты (вкладка «шрифты»): семейства fontconfig, "" — по умолчанию
    /// шелл: "" — Tiny5 (пиксельный)
    pub font_shell: String,
    /// yami-files и yami-view: "" — как у шелла
    pub font_files: String,
    pub font_view: String,
    /// программы (GTK, Qt): "" — Tiny5, "sans" — системный, иначе семейство
    pub font_ui: String,
    /// шрифт часов на экране блокировки, пусто — как у шелла
    pub font_lock: String,
    /// терминал: "" — Monocraft / Terminess, иначе семейство
    pub font_mono: String,
    /// kitty: с палитрой также применяем пиксельный профиль и шрифт
    pub kitty_pixel: bool,
    /// кегль для не пиксельных шрифтов программ, pt: 0 — 11
    pub font_pt: i32,
    /// кегль терминала, pt: 0 — по сетке пиксельного шрифта или 11
    pub font_mono_pt: i32,
    /// браузеры Firefox-семейства: меню ПКМ, списки и подсказки в палитре
    pub browser_menus: bool,
    /// и пиксельный шрифт в интерфейсе браузера (не на страницах)
    pub browser_font: bool,

    // виджеты рабочего стола
    pub widgets: Vec<Widget>,
    /// виджеты без подложки — в тон обоям под ними: на светлом месте тёмный текст, на тёмном
    /// светлый, и жёсткая тень у букв (widgets.rs)
    pub widget_contrast: bool,

    /// клавиши: id из keys::BINDS → сочетание ("" — выключено); чего нет — по умолчанию
    pub binds: std::collections::BTreeMap<String, String>,
    /// свои команды на сочетания (spawn-sh)
    pub custom_binds: Vec<crate::keys::Custom>,
    /// правила автоматизации (flow.rs)
    pub flows: Vec<crate::flow::Flow>,
    /// fastfetch с железом (процессор, видеокарта, память, диск, экран); иначе — короткий
    pub fetch_full: bool,
    /// логотип fastfetch в kitty крутится; иначе стоит анфас
    pub fetch_spin: bool,
    /// раскладки xkb через запятую («us,ru»); пусто — по языкам системы (keys::auto_layout)
    pub kb_layout: String,
    /// переключение раскладок: опция xkb (grp:alt_shift_toggle) или пусто — без сочетания
    pub kb_switch: String,

    // игры (games.rs): правила игровых окон и игровой режим
    pub game_fullscreen: bool,
    pub game_vrr: bool,
    /// разрывы ради задержки: только на yami-niri
    pub game_tearing: bool,
    pub game_cache: bool,
    pub game_dnd: bool,
    pub game_profile: bool,
    /// PROTON_USE_NTSYNC=1, если в ядре есть /dev/ntsync
    pub game_ntsync: bool,
    /// регистрировать игру в фокусе у gamemoded
    pub game_gamemode: bool,
    /// открыть при входе программы, что были открыты (session.rs)
    pub session_restore: bool,
    /// ночной свет (wlsunset): температура, координаты «lat, lon» или часы вкл/выкл
    pub night: bool,
    pub night_temp: i32,
    pub night_geo: String,
    /// погода (#6): город или «широта, долгота» для Open-Meteo; пусто — погоды нет
    pub weather_city: String,
    /// "c" — °C и км/ч, "f" — °F и mph
    pub weather_units: String,
    pub night_on_h: i32,
    pub night_off_h: i32,
    /// свои app-id игр: через запятую, `name*` — по началу
    pub game_apps: String,

    // службы (agents.rs): что из D-Bus делает сам шелл; выключенное отдаётся другим программам
    /// сервер уведомлений org.freedesktop.Notifications
    pub agent_notif: bool,
    /// трей (StatusNotifierWatcher)
    pub agent_tray: bool,
    /// карточек на экране сразу и сколько хранит история
    pub notif_max: u32,
    pub notif_history: u32,
    /// картинки в уведомлениях (значки, превью от программ)
    pub notif_images: bool,
    /// уведомления видны в записи и трансляциях (иначе их не видят зрители)
    pub notif_cast: bool,
    /// обложки музыки по ссылкам из сети (иначе — только локальные файлы)
    pub media_art_net: bool,
    /// тексты песен с lrclib.net (иначе — только от плеера и файлы .lrc рядом с треком)
    pub lyrics_net: bool,
    /// когда bluetooth включается, переподключать сопряжённые доверенные устройства (наушники, мыши…; #36)
    pub bt_reconnect: bool,
    /// резервная копия настроек сама раз в сутки (backups.rs) и сколько ежедневных хранить
    pub backup_daily: bool,
    pub backup_keep: u32,
    /// эквалайзер всплывашки музыки и модуля `media`: стиль виджета (bars, line…) или "off" (#13)
    pub media_viz: String,
    /// что показывает всплывашка музыки: cover | lyrics | both | minimal (#13)
    pub media_view: String,
    /// визуализатор, обложка, модуль бара, всплывашка по наведению, текст песни (music.rs)
    pub music: crate::music::Music,
    /// свои имена звуковых устройств: имя PipeWire (`pactl list sinks`) → как показывать
    pub audio_names: std::collections::BTreeMap<String, String>,
    /// портал: диалог файлов yami-files (иначе GTK)
    pub portal_files: bool,
    /// управлять ~/.config/xdg-desktop-portal/*-portals.conf (выкл — yami не трогает порталы)
    pub manage_portals: bool,
    /// показывать все аппаратные разделы и опции (Bluetooth, отпечаток, тачпад, автоповорот),
    /// даже если устройство не найдено в системе
    pub show_all_tabs: bool,

    // обновления (update.rs)
    /// проверять сама раз в updateEvery часов (0 — только по кнопке)
    pub update_check: bool,
    pub update_every: u32,
    /// "release" — стабильные выпуски (vX.Y.Z), "beta" — включая пререлизы (-rc/-beta), "main" — каждый коммит
    pub update_channel: String,
    /// способ установки: "auto" — готовые бинари если есть, иначе сборка; "prebuilt" — только готовые; "source" — всегда из исходников
    pub update_mode: String,
    /// сколько ядер отдать сборке: "all", "half", "one" (installer/detect.sh)
    pub update_power: String,
    /// подписи выпусков: "auto" — проверять, если в установленной версии есть ключи,
    /// "require" — неподписанное не ставить, "off" — не проверять
    pub update_verify: String,
    /// автоматически откатывать обновление, если новый шелл не поднялся после перезапуска
    pub update_auto_rollback: bool,
    /// версия, для которой подавлено уведомление об обновлении
    pub update_skip: String,
    /// свой адрес репозитория ("" — откуда ставили; публичный и приватный — один и тот же)
    pub update_repo: String,
}

/// группа модуля — только для переноса старых настроек (migrate_seps)
fn group(m: &str) -> i32 {
    match m {
        "launcher" => 0,
        "workspaces" => 1,
        "mode" => 2,
        "tray" => 3,
        "net" | "netspeed" | "bt" | "phone" | "kb" | "osk" | "cpu" | "ram" | "swap" | "temp" | "bat" | "profile" | "night" | "caffeine" | "newyear" | "privacy" => 4,
        "vol" | "media" => 5,
        "clock" | "notif" | "settings" | "power" => 6,
        _ => 7,
    }
}

pub const ALL_MODULES: &[(&str, &str)] = &[
    ("launcher", "меню программ"),
    ("workspaces", "столы"),
    ("mode", "стол / лента"),
    ("tasks", "окна"),
    ("media", "музыка"),
    ("tray", "трей"),
    ("net", "сеть"),
    ("netspeed", "скорость сети"),
    ("bt", "bluetooth"),
    ("phone", "телефон"),
    ("kb", "раскладка"),
    ("osk", "клавиатура"),
    ("cpu", "процессор"),
    ("ram", "память"),
    ("swap", "подкачка"),
    ("temp", "температура"),
    ("gpu", "видеокарта"),
    ("disk", "диск"),
    ("weather", "погода"),
    ("vol", "звук"),
    ("bright", "яркость"),
    ("bat", "батарея"),
    ("profile", "профиль питания"),
    ("night", "ночной свет"),
    ("caffeine", "не засыпать"),
    ("newyear", "до нового года"),
    ("privacy", "приватность"),
    ("clock", "часы"),
    ("drawer", "свернуть модули"),
    ("notif", "уведомления"),
    ("control", "панель управления"),
    ("settings", "настройки"),
    ("power", "питание"),
    ("sep", "разделитель"),
];

/// виды всплывашки музыки (#13): обложка с эквалайзером, обложка и текст, текст, коротко
/// чужие программы в цветах палитры (themeApps): id, имя, что пишется. По умолчанию список пуст
/// (ничего чужого не трогаем); всё опционально, курсор — отдельный ключ cursor
pub const THEME_APPS: &[(&str, &str, &str)] = &[
    ("gtk", "GTK", "@import yami.css в gtk.css"),
    ("qt", "Qt и KDE", "qt6ct и kdeglobals"),
    ("niri", "niri", "рамки окон в yami/niri/colors.kdl"),
    ("hyprland", "Hyprland", "рамки через IPC, без правки конфига"),
    ("kitty", "kitty", "строка include в kitty.conf"),
    ("ghostty", "Ghostty", "config-file в ghostty"),
    ("foot", "foot", "include в foot.ini"),
    ("alacritty", "Alacritty", "import в alacritty.toml"),
    ("fuzzel", "fuzzel", "include в fuzzel.ini"),
    ("tmux", "tmux", "source-file в tmux.conf"),
    ("fastfetch", "fastfetch", "свой конфиг с логотипом"),
    ("btop", "btop", "тема yami"),
    ("firefox", "Firefox", "меню: userChrome.css"),
    ("mangohud", "MangoHud", "только наш конфиг"),
    ("cava", "cava", "градиент полос"),
    ("starship", "starship", "палитра приглашения"),
    ("nvim", "Neovim", "colors/yami.lua (:colorscheme yami)"),
    ("zed", "Zed", "themes/yami.json (выбрать в Zed)"),
    ("vscode", "VS Code", "тема yami-theme (в редакторе)"),
    ("yazi", "Yazi", "флейвор flavors/yami.yazi"),
    ("bat", "bat", "тема yami.tmTheme"),
    ("discord", "Discord", "тема yami.theme.css для клиента"),
    ("telegram", "Telegram", "палитра yami.tdesktop-palette"),
    ("spicetify", "Spicetify", "папка Themes/yami/color.ini"),
];
/// ключи прошлых версий: их читает миграция (load), `config check` не зовёт их незнакомыми
const RETIRED: &[&str] = &["appThemes", "shotDir", "shotCopy", "shotSave", "shotLoupe", "shotNotify", "shotDelay", "shotConfirm", "agentPolkit", "automount", "automountOpen", "portalCast", "wallMask", "wallMaskThresh", "wallMaskGrow", "wallMaskFeather", "wallMaskInvert"];

pub const MEDIA_VIEWS: &[(&str, &str)] = &[("cover", "обложка"), ("both", "обложка и текст"), ("lyrics", "текст"), ("minimal", "коротко")];

/// программы, которые рисуют шапку с кнопками сами, что им ни говори: Discord и его клиенты, Electron-редакторы,
/// Steam, Spotify, всё на libadwaita
pub const TITLE_OFF: &str = "discord, vesktop, equibop, legcord, webcord, spotify, steam, code, code-oss, codium, vscodium, cursor, antigravity, windsurf, obsidian, dev.zed.*, org.gnome.*";

/// числа в пикселях, что меняются стрелками в настройках: ключ, от, до, шаг
pub const NUMS: &[(&str, i32, i32, i32)] = &[
    ("win_gap", 0, 64, 2),
    ("launcher_w", 648, 1408, 20),
    ("launcher_rows", 5, 24, 1),
    ("launcher_top", 0, 12, 1),
    ("wall_cols", 3, 8, 1),
    ("wall_rows", 2, 8, 1),
    ("win_left", 0, 128, 2),
    ("win_right", 0, 128, 2),
    ("win_top", 0, 128, 2),
    ("win_bottom", 0, 128, 2),
    ("wall_fx_density", 1, 3, 1),
    ("wall_fx_fps", 5, 20, 5),
    ("bar_pad_l", 0, 64, 2),
    ("bar_pad_r", 0, 64, 2),
    ("bar_gap", 0, 32, 2),
    ("bar_sep_w", 2, 32, 2),
    ("bar_mid", 0, 64, 2),
    ("bar_task_gap", 0, 16, 2),
    ("task_width", 60, 400, 10),
    ("bar_width_pc", 30, 100, 5),
    ("bar_margin", 0, 32, 2),
    ("win_radius", 0, 24, 2),
    ("win_border", 0, 8, 1),
    ("reveal_grain", 1, 4, 1),
    ("night_temp", 2500, 6000, 250),
    ("night_on_h", 0, 23, 1),
    ("night_off_h", 0, 23, 1),
    ("notif_offset", 0, 400, 2),
    ("osd_offset", 0, 400, 4),
    ("finger_tries", 1, 10, 1),
    ("mus_cell", 1, 4, 1),
    ("mus_bar_width", 100, 480, 20),
    ("mus_lyr_shift", -5000, 5000, 100),
];

impl Default for Settings {
    fn default() -> Self {
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Settings {
            lang: String::new(),
            palette: "blood".into(),
            accent: String::new(),
            tint: 1.0,
            light: false,
            glass: 0.78,
            lift: 0.0,
            inner: 1.0,
            dim: 0.5,
            blur_shell: true,
            blur_term: true,
            animations: true,
            anim_speed: 1.0,
            reveal: "dither".into(),
            reveal_grain: 1,
            preset: "yami".into(),
            corners: String::new(),
            radius: -1,
            shadow: String::new(),
            style_icons: String::new(),
            style_stroke: String::new(),
            style_gauges: String::new(),
            style_bevel: String::new(),
            colors: Default::default(),
            anim_close: true,
            theme_wave: false,
            anims: Default::default(),
            scanlines: false,
            lite: false,
            niri_look: true,
            niri_keys: true,
            niri_rules: true,
            niri_colors: true,
            niri_screens: true,
            stacking: false,
            focus_follows_mouse: true,
            edge_scroll: false,
            touchpad_tap: true,
            touchpad_natural: true,
            touchpad_dwt: false,
            touchpad_drag: true,
            touchpad_middle: false,
            touchpad_click_method: "clickfinger".into(),
            touchpad_scroll_method: "two-finger".into(),
            touchpad_accel: 0.0,
            pointer_natural: false,
            pointer_left: false,
            pointer_accel: 0.0,
            titlebars: true,
            title_style: "classic".into(),
            title_left: false,
            title_snap: true,
            title_off: TITLE_OFF.into(),
            desk_icons: false,
            desk_dir: String::new(),
            desk_icon_size: 44,
            desk_grid: 96,
            desk_align: "left".into(),
            desk_sort: "name".into(),
            desk_label_bg: false,
            desk_hidden: false,
            desk_single_click: false,
            desk_trash: true,
            desk_home: true,
            icon_theme: String::new(),
            icon_pixel: true,
            icon_tint: false,
            icon_tone: String::new(),
            icon_mix: 1.0,
            icon_edge: "soft".into(),
            icon_cell: 0,
            icon_vivid: 1.1,
            icon_shade: true,
            wallpaper: String::new(),
            wall_outputs: Default::default(),
            festive: "auto".into(),
            wall_fx: "off".into(),
            wall_fx_density: 2,
            wall_fx_fps: 20,
            wall_dir: String::new(),
            wall_pixel: 1,
            wall_kanji: true,
            wall_fit: "fill".into(),
            wall_tone: String::new(),
            cut_on: false,
            cut_auto: true,
            cut_over: Default::default(),
            cut_tier: "normal".into(),
            cut_edge: 0.0,
            cut_soft: 0.0,
            wall_dim: 0.0,
            wall_accent: false,
            wall_scheme: "tonal".into(),
            templates_off: vec![],
            theme_gtk4: true,
            wall_skwd: false,
            wall_skwd_colors: true,
            bar_left: v(&["launcher", "sep", "workspaces", "sep", "mode"]),
            bar_center: v(&["tasks"]),
            bar_right: v(&["tray", "sep", "net", "kb", "osk", "cpu", "ram", "bat", "profile", "sep", "vol", "bright", "sep", "clock", "sep", "control", "settings", "power"]),
            cpu_style: "gauge".into(),
            temp_style: "full".into(),
            tray_mode: "icons".into(),
            tray_pixel: false,
            bat_hide_full: false,
            bar_osk: true,
            privacy_mic: true,
            privacy_cam: true,
            privacy_screen: true,
            rec_bar: true,
            shelf_on: true,
            shelf_image: "webp".into(),
            shelf_video: "mp4".into(),
            shelf_audio: "opus".into(),
            shelf_pack: "zip".into(),
            shelf_quality: "normal".into(),
            shelf_power: "normal".into(),
            shelf_side: 0,
            shelf_height: 0,
            shelf_gif_w: 640,
            shelf_gif_fps: 15,
            shelf_fit: 0,
            shelf_strip: true,
            shelf_mute: false,
            shelf_anon: false,
            shelf_dir: String::new(),
            shelf_trash: false,
            shelf_copy: false,
            shelf_now: false,
            shelf_keep: false,
            shelf_hold: 60,
            shelf_notify: true,
            theme_apps: Vec::new(),
            clock_seconds: false,
            clock_date: true,
            clock_12: false,
            vol_boost: false,
            task_width: 190,
            bar_sep: "dots".into(),
            bar_sep_w: 10,
            bar_sep_color: "border".into(),
            bar_gap: 8,
            bar_pad_l: 6,
            bar_pad_r: 6,
            bar_mid: 12,
            bar_task_gap: 4,
            bar_v: 1,
            bar_float: false,
            bar_islands: false,
            bar_split: false,
            bar_drawer_closed: false,
            bar_width_pc: 100,
            bar_outputs: vec![],
            bar_margin: 6,
            bar_center_align: "center".into(),
            bar_pos: "top".into(),
            greet_users: "list".into(),
            greet_wall: "desktop".into(),
            greet_dim: 0.55,
            greet_clock: true,
            greet_host: true,
            greet_power: true,
            greet_off: 2,
            greet_numlock: true,
            lock_after: 10,
            lock_sleep: true,
            finger_lock: true,
            finger_tries: 5,
            auto_rotate: false,
            osd_bright: true,
            osd_volume: true,
            osd_layout: true,
            osd_curtain: true,
            control_tiles: ["wifi", "bt", "dnd", "night", "mic", "theme"].map(String::from).to_vec(),
            workspaces: Default::default(),
            phone_buttons: v(&["send", "clip", "ring", "browse"]),
            phone_widget: v(&["send", "clip", "ring", "browse"]),
            phone_custom: vec![],
            screen_off_after: 15,
            dnd: false,
            notif_timeout: 7,
            notif_pos: "top-right".into(),
            osd_pos: "bottom".into(),
            notif_offset: 10,
            osd_offset: 64,
            curtain_style: "blur".into(),
            curtain_cell: 24,
            float_media: true,
            float_pip: true,
            float_apps: String::new(),
            cast_hide: String::new(),
            float_w: 0.62,
            float_h: 0.78,
            win_gap: 8,
            win_left: 8,
            win_right: 8,
            win_top: 8,
            win_bottom: 8,
            win_radius: 0,
            win_border: 2,
            win_frame: "border".into(),
            win_frame_color: "accent".into(),
            win_frame_fade: false,
            win_frame_idle: "line".into(),
            win_shadow: "off".into(),
            win_idle_opacity: crate::winlook::IDLE_OPACITY,
            solid_apps: crate::winlook::SOLID.into(),
            win_center: "never".into(),
            win_column: 50,
            sway_look: false,
            dock: true,
            dock_side: "bottom".into(),
            dock_output: String::new(),
            dock_hide: "smart".into(),
            dock_size: 40,
            dock_anim: "wave".into(),
            dock_zoom: 64,
            dock_shape: "auto".into(),
            dock_radius: 12,
            dock_bg: "glass".into(),
            dock_opacity: 1.0,
            dock_blur: true,
            dock_border: true,
            dock_shadow: true,
            dock_gap: 12,
            dock_pad: 12,
            dock_margin: 6,
            dock_fill: false,
            dock_marks: "squares".into(),
            dock_sep: true,
            dock_label_style: "box".into(),
            dock_urgent: true,
            dock_badges: true,
            dock_bounce: true,
            dock_locked: false,
            launcher_grid: false,
            launcher_size: "normal".into(),
            launcher_place: "center".into(),
            launcher_order: "often".into(),
            launcher_pick: "fade".into(),
            launcher_top: 7,
            launcher_sub: true,
            launcher_match: true,
            launcher_marks: true,
            launcher_nums: false,
            launcher_hint: true,
            launcher_focus: false,
            launcher_skip: vec![],
            launcher_pins: vec![],
            launcher_hidden: vec![],
            dock_labels: true,
            dock_running: true,
            dock_launcher: true,
            dock_trash: true,
            cursor: "system".into(),
            cursor_size: 24,
            settings_w: 0,
            settings_h: 0,
            launcher_w: crate::launcher::SIZE.0,
            launcher_rows: 11,
            wall_cols: 4,
            wall_rows: 4,
            font_size: 0,
            font_shell: String::new(),
            font_files: String::new(),
            font_view: String::new(),
            font_ui: String::new(),
            font_lock: String::new(),
            font_mono: String::new(),
            kitty_pixel: true,
            font_pt: 0,
            font_mono_pt: 0,
            browser_menus: true,
            browser_font: false,
            dock_pins: ["yami-files", "kitty", "librewolf", "firefox", "chromium", "org.telegram.desktop", "steam", "yami-view"].iter().map(|s| s.to_string()).collect(),
            widgets: vec![
                Widget { id: 1, x: 48, y: 72, frame: false, ..Widget::new(1, "clock") },
            ],
            widget_contrast: true,
            binds: Default::default(),
            custom_binds: vec![],
            flows: vec![],
            fetch_full: true,
            fetch_spin: true,
            kb_layout: String::new(),
            kb_switch: "grp:alt_shift_toggle".into(),
            game_fullscreen: true,
            game_vrr: true,
            game_tearing: false,
            game_cache: true,
            game_dnd: true,
            game_profile: true,
            game_ntsync: true,
            game_gamemode: true,
            session_restore: false,
            night: false,
            night_temp: 4000,
            night_geo: String::new(),
            weather_city: String::new(),
            weather_units: "c".into(),
            night_on_h: 20,
            night_off_h: 7,
            game_apps: String::new(),
            agent_notif: true,
            agent_tray: true,
            notif_max: 4,
            notif_history: 50,
            notif_images: true,
            notif_cast: false,
            media_art_net: true,
            lyrics_net: true,
            bt_reconnect: true,
            backup_daily: true,
            backup_keep: 7,
            media_viz: "bars".into(),
            media_view: "cover".into(),
            music: Default::default(),
            audio_names: Default::default(),
            portal_files: true,
            manage_portals: false,
            show_all_tabs: false,
            update_check: true,
            update_every: 6,
            update_channel: "release".into(),
            update_mode: "auto".into(),
            update_power: "all".into(),
            update_verify: "auto".into(),
            update_auto_rollback: true,
            update_skip: String::new(),
            update_repo: String::new(),
        }
    }
}

/// пружина окон на «столе»: критическое затухание, жёсткость — GLIDE
pub const GLIDE: f32 = 900.0;
/// строки внутри `animations { … }`: блок в файле один, второй niri не примет вместе со всем конфигом
pub const GLIDE_KDL: &str = "    window-movement { spring damping-ratio=1.0 stiffness=900 epsilon=0.001; }\n    window-resize { spring damping-ratio=1.0 stiffness=900 epsilon=0.001; }";
pub const STILL_KDL: &str = "    window-movement { off; }\n    window-resize { off; }";

impl Settings {
    pub fn theme_enabled(&self, app: &str) -> bool {
        self.theme_apps.iter().any(|a| a == app)
    }

    pub fn set_theme_app(&mut self, app: &str, enabled: bool) {
        if enabled && !self.theme_enabled(app) {
            self.theme_apps.push(app.to_owned());
        } else if !enabled {
            self.theme_apps.retain(|a| a != app);
        }
    }

    /// прочитать настройки с диска (shell.json + conf.d/*.json); None — файл отсутствует или сломан JSON
    /// (для перечитывания на лету: синтаксическая ошибка в редакторе не сбрасывает настройки на дефолты)
    pub fn try_load() -> Option<Settings> {
        let p = settings_path();
        let dir = conf_dir();
        let layered = layered_json_from(&p, &dir)?;
        Some(Self::from_text(&layered))
    }

    fn from_text(t: &str) -> Settings {
        let mut s = Settings::lenient(t);
        s.migrate(t);
        s.migrate_theme_apps(t);
        s.migrate_seps();
        // Bibata больше не ставится: свой пиксельный курсор
        if s.cursor == "bibata" {
            s.cursor = "yami".into();
        }
        // виджета агента больше нет
        s.widgets.retain(|w| w.kind != "agent");
        s.sanitize();
        s
    }

    /// путь к последней заведомо валидной копии настроек (для самовосстановления при битом JSON)
    pub fn last_good_path() -> PathBuf {
        state_dir().join("shell.last-good.json")
    }

    /// сохранить резервную валидную копию настроек рядом со state
    pub fn save_last_good(json: &str) {
        if serde_json::from_str::<serde_json::Value>(json).ok().is_some_and(|v| v.is_object()) {
            let _ = write_atomic(&Self::last_good_path(), json);
        }
    }

    pub fn load() -> Settings {
        Self::load_from_with_conf(&settings_path(), &conf_dir(), &Self::last_good_path())
    }

    #[cfg(test)]
    fn load_from(p: &std::path::Path, last_good: &std::path::Path) -> Settings {
        let empty = std::path::Path::new("");
        Self::load_from_with_conf(p, empty, last_good)
    }

    fn load_from_with_conf(p: &std::path::Path, conf_d: &std::path::Path, last_good: &std::path::Path) -> Settings {
        let mut base = match std::fs::read_to_string(p) {
            Ok(t) => {
                let clean = strip_jsonc(&t);
                // если файл не разбирается как JSON-объект (обрыв питания/правка руками) — не сбрасываем
                // всё к умолчаниям: откладываем битый файл рядом и поднимаем последнюю валидную копию
                let valid = serde_json::from_str::<serde_json::Value>(&clean).ok().and_then(|v| v.as_object().cloned());
                match valid {
                    Some(obj) => obj,
                    None => {
                        let broken = p.with_extension("json.broken");
                        let _ = std::fs::write(&broken, &t);
                        if let Ok(good) = std::fs::read_to_string(last_good) {
                            let good_clean = strip_jsonc(&good);
                            if let Some(obj) = serde_json::from_str::<serde_json::Value>(&good_clean).ok().and_then(|v| v.as_object().cloned()) {
                                eprintln!("yami-shell: {} is corrupt (saved to {}), restored last good copy", p.display(), broken.display());
                                let _ = write_atomic(p, &good);
                                obj
                            } else {
                                return Self::from_text(&clean);
                            }
                        } else {
                            return Self::from_text(&clean);
                        }
                    }
                }
            }
            Err(_) => serde_json::Map::new(),
        };
        let extra = if conf_d.as_os_str().is_empty() { vec![] } else { conf_files(conf_d) };
        if base.is_empty() && extra.is_empty() && !p.exists() {
            return Settings::default();
        }
        for f in extra {
            if let Some(obj) = read_json_obj(&f) {
                for (k, v) in obj {
                    base.insert(k, v);
                }
            } else {
                log_warn!("{} is not valid JSON, skipped", f.display());
            }
        }
        let merged = serde_json::to_string(&serde_json::Value::Object(base)).unwrap_or_else(|_| "{}".into());
        Self::from_text(&merged)
    }

    /// строки из файла (правка руками, `yami import`, чужая тема) уходят в конфиги niri, kitty,
    /// GTK и Qt: имена — без управляющих символов, кавычек и разделителей (иначе перевод строки
    /// в имени шрифта дописал бы в kitty.conf свою команду), акцент — только #rrggbb
    pub fn sanitize(&mut self) {
        for (v, lo, hi) in [(&mut self.settings_w, 860, 2400), (&mut self.settings_h, 400, 1600)] {
            *v = if *v <= 0 { 0 } else { (*v).clamp(lo, hi) };
        }
        // шрифты могут нести fontconfig-суффикс вида «Inter:style=SemiBold», а темы/курсоры — только имена папок
        let font_name = |s: &mut String| {
            s.retain(|c| !c.is_control() && !"\"\\'`$;,{}<>|&#".contains(c));
            if s.chars().count() > 64 {
                *s = s.chars().take(64).collect();
            }
        };
        let name = |s: &mut String| {
            s.retain(|c| !c.is_control() && !"\"\\'`$;,{}<>|&#=:".contains(c));
            if s.chars().count() > 64 {
                *s = s.chars().take(64).collect();
            }
        };
        for f in [&mut self.font_shell, &mut self.font_files, &mut self.font_view, &mut self.font_ui, &mut self.font_mono, &mut self.font_lock] {
            font_name(f);
        }
        for w in self.widgets.iter_mut() {
            font_name(&mut w.clock_font);
        }
        font_name(&mut self.music.lyr_font);
        self.music.sanitize();
        for f in [&mut self.icon_theme, &mut self.cursor] {
            name(f);
        }
        crate::shelf::sanitize(self);
        crate::launchlook::sanitize(self);
        if !matches!(self.icon_tone.as_str(), "" | "duo" | "mono") && crate::theme::parse_hex(&self.icon_tone).is_none() {
            self.icon_tone.clear();
        }
        if !matches!(self.icon_edge.as_str(), "soft" | "dark" | "none") {
            self.icon_edge = "soft".into();
        }
        self.icon_mix = if self.icon_mix.is_finite() { self.icon_mix.clamp(0.0, 1.0) } else { 1.0 };
        self.icon_vivid = if self.icon_vivid.is_finite() { self.icon_vivid.clamp(0.0, 2.0) } else { 1.1 };
        self.icon_cell = self.icon_cell.clamp(0, 6);
        self.lang = yami_px::i18n::normalize(&self.lang).into();
        // плитки панели: только известные, без повторов, не больше ряда
        let mut seen = std::collections::HashSet::new();
        self.control_tiles.retain(|k| crate::control::TILES.iter().any(|t| t.0 == k) && seen.insert(k.clone()));
        self.control_tiles.truncate(crate::control::MAX);
        // кубики столов: известные композиторы, числа в пределах
        self.workspaces.retain(|k, _| matches!(k.as_str(), "niri" | "hyprland" | "sway" | "wlr"));
        for c in self.workspaces.values_mut() {
            c.sanitize();
        }
        crate::phone::sanitize(self);
        if !self.accent.is_empty() && crate::theme::parse_hex(&self.accent).is_none() {
            self.accent.clear();
        }
        // app-id: то, что бывает в app-id, и разделители списка
        let ids = |s: &mut String| s.retain(|c| c.is_alphanumeric() || "._-*!+, ".contains(c));
        ids(&mut self.float_apps);
        ids(&mut self.title_off);
        ids(&mut self.cast_hide);
        ids(&mut self.solid_apps);
        crate::winlook::sanitize(self);
        ids(&mut self.game_apps);
        self.kb_switch.retain(|c| c.is_ascii_alphanumeric() || "_:,()-".contains(c));
        for o in self.bar_outputs.iter_mut() {
            o.retain(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
            o.truncate(32);
        }
        self.bar_outputs.retain(|o| !o.is_empty());
        self.weather_city.retain(|c| !c.is_control());
        self.weather_city = self.weather_city.chars().take(64).collect::<String>().trim().to_string();
        if self.weather_units != "f" {
            self.weather_units = "c".into();
        }
        // виджет-скрипт: только имя файла в папке модулей (как модули бара `x:`); дедуплицируем id
        let mut wids = std::collections::HashSet::new();
        self.widgets.retain(|w| w.id > 0 && wids.insert(w.id));
        self.widgets.truncate(32);
        for w in self.widgets.iter_mut() {
            if w.kind == "script" && !crate::plugins::name_ok(&w.source) {
                w.source.clear();
            }
            if w.w != 0 {
                w.w = w.w.clamp(120, 1600);
            }
            if w.h != 0 {
                w.h = w.h.clamp(56, 1000);
            }
            if !matches!(w.clock_style.as_str(), "digits" | "stack" | "outline" | "day" | "analog" | "arc") {
                w.clock_style = "digits".into();
            }
            if !matches!(w.plate_shape.as_str(), "square" | "round" | "line") {
                w.plate_shape = "square".into();
            }
            if !matches!(w.plate_tone.as_str(), "glass" | "solid" | "tint" | "clear") {
                w.plate_tone = "glass".into();
            }
            if !matches!(w.plate_shadow.as_str(), "hard" | "soft" | "none") {
                w.plate_shadow = "hard".into();
            }
            w.opacity = if w.opacity.is_finite() { w.opacity.clamp(0.2, 1.0) } else { 1.0 };
        }
        if !crate::cutout::TIERS.iter().any(|t| t.id == self.cut_tier) {
            self.cut_tier = "normal".into();
        }
        self.cut_over.retain(|k, _| !k.is_empty() && k.len() <= 64 && !k.chars().any(char::is_control));
        self.wall_outputs.retain(|k, v| !v.trim().is_empty() && !k.is_empty() && k.len() <= 32 && k.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)) && !v.chars().any(char::is_control));
        self.bar_outputs.dedup();
        self.bar_outputs.truncate(16);
        self.dock_output.retain(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
        self.dock_output.truncate(32);
        self.cursor_size = self.cursor_size.clamp(16, 96);
        self.dock_size = self.dock_size.clamp(24, 96);
        self.dock_zoom = self.dock_zoom.clamp(24, 160);
        self.dock_radius = self.dock_radius.clamp(0, 48);
        self.dock_gap = self.dock_gap.clamp(0, 32);
        self.dock_pad = self.dock_pad.clamp(4, 24);
        self.dock_margin = self.dock_margin.clamp(0, 48);
        self.dock_opacity = if self.dock_opacity.is_finite() { self.dock_opacity.clamp(0.1, 1.0) } else { 1.0 };
        let known = |v: &mut String, all: &[&str]| {
            if !all.contains(&v.as_str()) {
                *v = all[0].into();
            }
        };
        known(&mut self.dock_side, &["bottom", "top", "left", "right"]);
        known(&mut self.dock_hide, &["smart", "never", "always"]);
        known(&mut self.dock_anim, &["wave", "grow", "lift", "none"]);
        known(&mut self.dock_shape, &["auto", "notch", "steps", "round", "square"]);
        known(&mut self.dock_bg, &["glass", "solid", "none"]);
        known(&mut self.dock_marks, &["squares", "dot", "line", "none"]);
        known(&mut self.dock_label_style, &["box", "round", "plain"]);
        if !matches!(self.title_style.as_str(), "classic" | "compact" | "accent") {
            self.title_style = "classic".into();
        }
        self.desk_icon_size = self.desk_icon_size.clamp(28, 72);
        self.desk_grid = self.desk_grid.clamp(76, 148);
        if !matches!(self.desk_align.as_str(), "left" | "right" | "top") {
            self.desk_align = "left".into();
        }
        if !matches!(self.desk_sort.as_str(), "name" | "kind" | "mtime" | "size") {
            self.desk_sort = "name".into();
        }
        self.desk_dir.retain(|c| !c.is_control());
        self.desk_dir = self.desk_dir.chars().take(256).collect();
        self.lock_after = self.lock_after.min(1440);
        self.screen_off_after = self.screen_off_after.min(1440);
        self.notif_timeout = self.notif_timeout.clamp(2, 600);
        self.notif_max = self.notif_max.clamp(1, 20);
        self.notif_history = self.notif_history.clamp(10, 500);
        self.backup_keep = self.backup_keep.clamp(1, 100);
        self.update_every = self.update_every.clamp(1, 168);
        if !matches!(self.update_channel.as_str(), "release" | "beta" | "main") {
            self.update_channel = "release".into();
        }
        if !matches!(self.update_mode.as_str(), "auto" | "prebuilt" | "source") {
            self.update_mode = "auto".into();
        }
        if !matches!(self.update_power.as_str(), "all" | "half" | "one") {
            self.update_power = "all".into();
        }
        if !matches!(self.update_verify.as_str(), "auto" | "require" | "off") {
            self.update_verify = "auto".into();
        }
        self.update_skip = self.update_skip.trim().chars().filter(|c| !c.is_control()).take(48).collect();
        self.curtain_cell = self.curtain_cell.clamp(4, 128);
        self.wall_pixel = self.wall_pixel.clamp(1, 64);
        let fin = |v: f32, d: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.cut_edge = fin(self.cut_edge, 0.0, -6.0, 6.0);
        self.cut_soft = fin(self.cut_soft, 0.0, 0.0, 6.0);
        // как у ползунка: ниже 0.15 панели почти невидимы, а тень и размытие под ними — «битые рамки» (#8)
        self.glass = fin(self.glass, 0.78, 0.15, 1.0);
        self.tint = fin(self.tint, 1.0, 0.0, 2.0);
        self.lift = fin(self.lift, 0.0, 0.0, 1.0);
        self.inner = fin(self.inner, 0.0, 0.0, 1.0);
        self.dim = fin(self.dim, 0.55, 0.0, 1.0);
        self.anim_speed = fin(self.anim_speed, 1.0, 0.25, 3.0);
        self.float_w = fin(self.float_w, 0.65, 0.2, 0.98);
        self.float_h = fin(self.float_h, 0.75, 0.2, 0.98);
        self.wall_dim = fin(self.wall_dim, 0.0, 0.0, 0.9);
        self.touchpad_accel = fin(self.touchpad_accel, 0.0, -1.0, 1.0);
        self.pointer_accel = fin(self.pointer_accel, 0.0, -1.0, 1.0);
        if self.touchpad_click_method != "button-areas" {
            self.touchpad_click_method = "clickfinger".into();
        }
        if !matches!(self.touchpad_scroll_method.as_str(), "two-finger" | "edge" | "on-button-down") {
            self.touchpad_scroll_method = "two-finger".into();
        }
        for w in &mut self.widgets {
            if !matches!(w.align.as_str(), "left" | "center" | "right") {
                w.align = "left".into();
            }
        }
        self.font_pt = self.font_pt.clamp(0, 48);
        self.font_mono_pt = self.font_mono_pt.clamp(0, 48);
        self.binds.retain(|_, k| k.is_empty() || crate::keys::key_ok(k));
        self.custom_binds.retain(|c| c.key.is_empty() || crate::keys::key_ok(&c.key));
        self.custom_binds.truncate(crate::keys::MAX_CUSTOM);
        crate::flow::sanitize(&mut self.flows);
        // модули-скрипты: только имя файла в ~/.config/yami/scripts; «rec» (повтор) убран
        for l in [&mut self.bar_left, &mut self.bar_center, &mut self.bar_right] {
            l.retain(|m| m != "rec" && m.strip_prefix("x:").is_none_or(crate::plugins::name_ok));
        }
        if self.bar_center_align != "after-left" {
            self.bar_center_align = "center".into();
        }
        if !crate::bar::EDGES.iter().any(|(k, _)| *k == self.bar_pos) {
            self.bar_pos = "top".into();
        }
        if self.temp_style != "compact" {
            self.temp_style = "full".into();
        }
        self.theme_apps.retain(|a| THEME_APPS.iter().any(|t| t.0 == a));
        self.theme_apps.sort_by_key(|a| THEME_APPS.iter().position(|t| t.0 == a));
        self.theme_apps.dedup();
        if self.tray_mode != "arrow" {
            self.tray_mode = "icons".into();
        }
        if self.media_viz != "off" && !crate::viz::STYLES.iter().any(|(k, _)| *k == self.media_viz) {
            self.media_viz = "bars".into();
        }
        if !MEDIA_VIEWS.iter().any(|(k, _)| *k == self.media_view) {
            self.media_view = "cover".into();
        }
        if !crate::notif::POS.iter().any(|(k, _)| *k == self.notif_pos) {
            self.notif_pos = "top-right".into();
        }
        if !crate::notif::OSD_POS.iter().any(|(k, _)| *k == self.osd_pos) {
            self.osd_pos = "bottom".into();
        }
        if !crate::festive::MODES.iter().any(|(k, _)| *k == self.festive) {
            self.festive = "auto".into();
        }
        if !crate::festive::FX.iter().any(|(k, _)| *k == self.wall_fx) {
            self.wall_fx = "off".into();
        }
        if !crate::wall::SCHEMES.iter().any(|x| x.0 == self.wall_scheme) {
            self.wall_scheme = "tonal".into();
        }
        // анимации: только известные группы и узоры, длительность в разумных пределах
        self.anims.retain(|k, _| ANIM_GROUPS.iter().any(|g| g.0 == k));
        for a in self.anims.values_mut() {
            for v in [&mut a.open, &mut a.close] {
                if !REVEALS.contains(&v.as_str()) {
                    v.clear();
                }
            }
            a.speed = if a.speed.is_finite() { a.speed.clamp(0.25, 3.0) } else { 1.0 };
        }
    }

    /// анимация группы (своя или та, что везде)
    pub fn anim_of(&self, g: &str) -> Anim {
        self.anims.get(g).cloned().unwrap_or_default()
    }

    /// узор группы при открытии или закрытии: свой, иначе общий `reveal`
    pub fn reveal_for(&self, g: &str, closing: bool) -> &str {
        let a = self.anims.get(g);
        let own = a.map(|a| if closing { &a.close } else { &a.open }).filter(|v| !v.is_empty());
        own.map(|v| v.as_str()).unwrap_or(&self.reveal)
    }

    /// открытие группы в мс: общая скорость × своя
    pub fn anim_ms(&self, g: &str) -> f32 {
        anim_base(g) * self.anim_speed.max(0.1) * self.anims.get(g).map_or(1.0, |a| a.speed)
    }

    /// разбор, прощающий ошибки: ключ с негодным значением берётся по умолчанию, а не весь
    /// файл (руками правят по одному ключу — одна опечатка не должна сбросить всё)
    pub fn lenient(text: &str) -> Settings {
        // всегда через Value: разбор Settings прямо из текста — ещё ~100 КБ кода в бинаре (второй
        // экземпляр serde-посетителя на ~200 полей) ради микросекунд на файл в несколько КБ
        let Some(user) = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| if let serde_json::Value::Object(m) = v { Some(m) } else { None }) else {
            eprintln!("yami-shell: {} is not JSON, defaults used", settings_path().display());
            return Settings::default();
        };
        if let Ok(s) = serde_json::from_value::<Settings>(serde_json::Value::Object(user.clone())) {
            return s;
        }
        let (bad, _) = Settings::problems(&user);
        let mut v = serde_json::Map::new();
        for (k, x) in user {
            if !bad.contains(&k) {
                v.insert(k, x);
            }
        }
        for k in &bad {
            eprintln!("yami-shell: bad value for {k} in the settings, default used");
        }
        serde_json::from_value(serde_json::Value::Object(v)).unwrap_or_default()
    }

    /// ключи файла с негодным значением и неизвестные ключи
    pub fn problems(user: &serde_json::Map<String, serde_json::Value>) -> (Vec<String>, Vec<String>) {
        let base = serde_json::to_value(Settings::default()).unwrap_or_default();
        let known = base.as_object().cloned().unwrap_or_default();
        let (mut bad, mut unknown) = (vec![], vec![]);
        for (k, x) in user {
            if !known.contains_key(k) {
                if !RETIRED.contains(&k.as_str()) {
                    unknown.push(k.clone());
                }
                continue;
            }
            let mut one = base.clone();
            one[k] = x.clone();
            match serde_json::from_value::<Settings>(one) {
                Err(_) => bad.push(k.clone()),
                Ok(parsed) => {
                    // ловим заведомо неверные строковые перечисления и кривой hex, которые sanitize() иначе тихо сбросит
                    let invalid = match k.as_str() {
                        "accent" => !parsed.accent.is_empty() && crate::theme::parse_hex(&parsed.accent).is_none(),
                        "barPos" => !crate::bar::EDGES.iter().any(|(e, _)| *e == parsed.bar_pos),
                        "notifPos" => !crate::notif::POS.iter().any(|(e, _)| *e == parsed.notif_pos),
                        "osdPos" => !crate::notif::OSD_POS.iter().any(|(e, _)| *e == parsed.osd_pos),
                        "updateChannel" => !matches!(parsed.update_channel.as_str(), "release" | "beta" | "main"),
                        "updateMode" => !matches!(parsed.update_mode.as_str(), "auto" | "prebuilt" | "source"),
                        "updateVerify" => !matches!(parsed.update_verify.as_str(), "auto" | "require" | "off"),
                        "weatherUnits" => !matches!(parsed.weather_units.as_str(), "c" | "f"),
                        _ => false,
                    };
                    if invalid {
                        bad.push(k.clone());
                    }
                }
            }
        }
        (bad, unknown)
    }

    /// число в своих пределах (NUMS): в JSON руками можно вписать что угодно
    pub fn num(&self, k: &str) -> i32 {
        let v = match k {
            "wall_fx_density" => self.wall_fx_density,
            "wall_fx_fps" => self.wall_fx_fps,
            "bar_pad_l" => self.bar_pad_l,
            "bar_pad_r" => self.bar_pad_r,
            "bar_gap" => self.bar_gap,
            "bar_sep_w" => self.bar_sep_w,
            "bar_mid" => self.bar_mid,
            "bar_task_gap" => self.bar_task_gap,
            "task_width" => self.task_width,
            "reveal_grain" => self.reveal_grain,
            "night_temp" => self.night_temp,
            "night_on_h" => self.night_on_h,
            "night_off_h" => self.night_off_h,
            "win_gap" => self.win_gap,
            "launcher_w" => self.launcher_w,
            "launcher_rows" => self.launcher_rows,
            "launcher_top" => self.launcher_top,
            "wall_cols" => self.wall_cols,
            "wall_rows" => self.wall_rows,
            "win_left" => self.win_left,
            "win_right" => self.win_right,
            "win_top" => self.win_top,
            "win_bottom" => self.win_bottom,
            "bar_width_pc" => self.bar_width_pc,
            "bar_margin" => self.bar_margin,
            "win_radius" => self.win_radius,
            "win_border" => self.win_border,
            "notif_offset" => self.notif_offset,
            "osd_offset" => self.osd_offset,
            "finger_tries" => self.finger_tries,
            "mus_cell" => self.music.cell,
            "mus_bar_width" => self.music.bar_width,
            "mus_lyr_shift" => self.music.lyr_shift,
            _ => 0,
        };
        NUMS.iter().find(|n| n.0 == k).map(|n| v.clamp(n.1, n.2)).unwrap_or(v)
    }

    /// шаг числа стрелкой или колесом: d = ±1 шаг
    pub fn step_num(&mut self, k: &str, d: i32) {
        let Some(&(_, lo, hi, step)) = NUMS.iter().find(|n| n.0 == k) else { return };
        let v = (self.num(k) + d * step).clamp(lo, hi);
        match k {
            "wall_fx_density" => self.wall_fx_density = v,
            "wall_fx_fps" => self.wall_fx_fps = v,
            "bar_pad_l" => self.bar_pad_l = v,
            "bar_pad_r" => self.bar_pad_r = v,
            "bar_gap" => self.bar_gap = v,
            "bar_sep_w" => self.bar_sep_w = v,
            "bar_mid" => self.bar_mid = v,
            "bar_task_gap" => self.bar_task_gap = v,
            "task_width" => self.task_width = v,
            "reveal_grain" => self.reveal_grain = v,
            "night_temp" => self.night_temp = v,
            "night_on_h" => self.night_on_h = v,
            "night_off_h" => self.night_off_h = v,
            "win_gap" => self.win_gap = v,
            "launcher_w" => self.launcher_w = v,
            "launcher_rows" => self.launcher_rows = v,
            "launcher_top" => self.launcher_top = v,
            "wall_cols" => self.wall_cols = v,
            "wall_rows" => self.wall_rows = v,
            "win_left" => self.win_left = v,
            "win_right" => self.win_right = v,
            "win_top" => self.win_top = v,
            "win_bottom" => self.win_bottom = v,
            "bar_width_pc" => self.bar_width_pc = v,
            "bar_margin" => self.bar_margin = v,
            "win_radius" => self.win_radius = v,
            "win_border" => self.win_border = v,
            "notif_offset" => self.notif_offset = v,
            "osd_offset" => self.osd_offset = v,
            "finger_tries" => self.finger_tries = v,
            "mus_cell" => self.music.cell = v,
            "mus_bar_width" => self.music.bar_width = v,
            "mus_lyr_shift" => self.music.lyr_shift = v,
            _ => {}
        }
    }

    /// модуль m есть в баре (с любой стороны)
    pub fn on_bar(&self, m: &str) -> bool {
        self.bar_left.iter().chain(&self.bar_center).chain(&self.bar_right).any(|x| x == m)
    }

    /// плеер виден и без всплывашки звука: модуль `media` в баре или виджет музыки
    pub fn media_placed(&self) -> bool {
        self.on_bar("media") || self.widgets.iter().any(|w| w.on && matches!(w.kind.as_str(), "media" | "scene"))
    }

    /// эквалайзер рисуется вне всплывашек: в модуле `media` (если не выключен) или в виджете музыки
    pub fn viz_placed(&self) -> bool {
        (self.on_bar("media") && self.media_viz != "off") || self.widgets.iter().any(|w| w.on && crate::widgets::plays(&w.kind))
    }

    /// модули стороны бара: 0 — слева, 1 — по центру, 2 — справа
    pub fn side_mut(&mut self, i: usize) -> &mut Vec<String> {
        match i {
            0 => &mut self.bar_left,
            1 => &mut self.bar_center,
            _ => &mut self.bar_right,
        }
    }

    /// раньше бар сам ставил разделитель между группами модулей; теперь это модуль "sep"
    fn migrate_seps(&mut self) {
        if self.bar_v >= 1 {
            return;
        }
        self.bar_v = 1;
        if self.bar_left.iter().chain(&self.bar_right).any(|m| m == "sep") {
            return;
        }
        for l in [&mut self.bar_left, &mut self.bar_right] {
            let mut out: Vec<String> = vec![];
            for m in l.drain(..) {
                if out.last().map(|p| group(p) != group(&m)).unwrap_or(false) {
                    out.push("sep".into());
                }
                out.push(m);
            }
            *l = out;
        }
    }

    /// старый формат настроек: clockOn/clockX… → список виджетов. Только когда старые ключи есть:
    /// файл установщика (палитра, язык) и написанный руками тоже без `widgets`, но они новые —
    /// иначе barRight заменялся старым набором (без батареи, профиля и разделителей)
    /// appThemes (≤ 2.6: foot, cava, starship сверх постоянных) → themeApps (все, кого красить)
    fn migrate_theme_apps(&mut self, raw: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        if v.get("themeApps").is_some() {
            return;
        }
        let Some(old) = v.get("appThemes").and_then(|x| x.as_array()) else { return };
        let had = |id: &str| old.iter().any(|x| x.as_str() == Some(id));
        self.theme_apps = THEME_APPS.iter().map(|a| a.0).filter(|id| !matches!(*id, "foot" | "cava" | "starship") || had(id)).map(String::from).collect();
    }

    fn migrate(&mut self, raw: &str) {
        const MODS: &[(&str, &str)] = &[("tray", "barTray"), ("net", "barNet"), ("kb", "barKb"), ("cpu", "barCpu"), ("ram", "barRam"), ("vol", "barVol"), ("clock", "barClock")];
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        // стиль — основа, остальное его уточняет: в файле, написанном руками или из Nix, есть только он,
        // и чего там нет, берётся из гладкого вида (так же считают модули, look.rs)
        if self.preset == "plain" {
            if v.get("iconPixel").is_none() {
                self.icon_pixel = false;
            }
            if v.get("reveal").is_none() {
                self.reveal = "fade".into();
            }
            if v.get("glass").is_none() {
                self.glass = 1.0;
            }
        }
        let old = ["clockOn", "clockX", "clockY", "barTasks"].iter().chain(MODS.iter().map(|(_, k)| k)).any(|k| v.get(*k).is_some());
        if v.get("widgets").is_some() || !old {
            return;
        }
        let num = |k: &str| v.get(k).and_then(|x| x.as_f64()).map(|x| x as i32);
        let flag = |k: &str| v.get(k).and_then(|x| x.as_bool());
        let mut ws = vec![];
        let mut c = Widget::new(1, "clock");
        c.on = flag("clockOn").unwrap_or(true);
        c.x = num("clockX").unwrap_or(48);
        c.y = num("clockY").unwrap_or(72);
        ws.push(c);
        self.widgets = ws;
        let mut right = vec![];
        for &(m, k) in MODS {
            if flag(k).unwrap_or(true) {
                right.push(m.to_string());
            }
        }
        right.push("settings".into());
        right.push("power".into());
        self.bar_right = right;
        if flag("barTasks") == Some(false) {
            self.bar_center.clear();
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default() + "\n"
    }

    /// то, что шелл отдаёт всем модулям (~/.config/yami/style.json); те же ключи читает yami_px::look.
    /// Необязательное выкладывается, только когда задано: иначе решает пресет
    pub fn style_value(&self) -> serde_json::Value {
        const KEYS: [&str; 29] = [
            "preset", "palette", "accent", "tint", "glass", "lift", "inner", "dim", "scanlines", "light", "lang", "reveal", "revealGrain", "animations", "animSpeed", "lite", "iconTheme", "blurShell", "iconPixel", "iconTint", "iconTone", "iconMix", "iconEdge", "iconCell",
            "iconVivid", "iconShade",
            "fontShell", "fontFiles", "fontView",
        ];
        let all = serde_json::to_value(self).unwrap_or_default();
        let mut o = serde_json::Map::new();
        for k in KEYS {
            if let Some(v) = all.get(k) {
                o.insert(k.to_string(), v.clone());
            }
        }
        if !self.corners.is_empty() {
            o.insert("corners".into(), self.corners.clone().into());
        }
        if !self.shadow.is_empty() {
            o.insert("shadow".into(), self.shadow.clone().into());
        }
        // модулям — готовые значения, которые look.rs знает с первой версии
        for (key, id, yes, no) in [("smooth", &self.style_icons, "line", "pixel"), ("cells", &self.style_gauges, "cells", "solid"), ("bevel", &self.style_bevel, "on", "off")] {
            if id == yes || id == no {
                o.insert(key.into(), (id == yes).into());
            }
        }
        if let Some(w) = match self.style_stroke.as_str() { "thin" => Some(9), "bold" => Some(18), _ => None } {
            o.insert("stroke".into(), w.into());
        }
        if self.radius >= 0 {
            o.insert("radius".into(), self.radius.into());
        }
        if !self.colors.is_empty() {
            o.insert("colors".into(), serde_json::to_value(&self.colors).unwrap_or_default());
        }
        serde_json::Value::Object(o)
    }

    /// весь вид разом: пиксельный или гладкий. Своё поверх прошлого стиля (углы, тень, значки)
    /// сбрасывается: оно подбиралось к нему. Шрифты и курсор меняются, только если стоят обычные
    pub fn set_plain(&mut self, plain: bool) {
        self.preset = if plain { "plain" } else { "yami" }.into();
        self.reveal = if plain { "fade" } else { "dither" }.into();
        self.glass = if plain { 1.0 } else { 0.55 };
        self.icon_pixel = !plain;
        if plain {
            self.tray_pixel = false;
        }
        self.radius = -1;
        for f in [&mut self.corners, &mut self.shadow, &mut self.style_icons, &mut self.style_stroke, &mut self.style_gauges, &mut self.style_bevel] {
            f.clear();
        }
        // пустой шрифт шелла и модулей у гладкого вида и так системный (font_family)
        for f in [&mut self.font_shell, &mut self.font_files, &mut self.font_view] {
            if f == "sans" || yami_px::font::is_pixel_family(f) {
                f.clear();
            }
        }
        if plain && (self.font_ui.is_empty() || yami_px::font::is_pixel_family(&self.font_ui)) {
            self.font_ui = "sans".into();
        } else if !plain && self.font_ui == "sans" {
            self.font_ui.clear();
        }
        match (plain, self.cursor.as_str()) {
            (true, "yami" | "") => self.cursor = "system".into(),
            (false, "system") => self.cursor = "yami".into(),
            _ => {}
        }
        // углы окон — в тон панелям
        match (plain, self.win_radius) {
            (true, 0) => self.win_radius = 8,
            (false, 8) => self.win_radius = 0,
            _ => {}
        }
    }

    /// цвета шелла из этих настроек (тем же разбором, что у модулей), без перекраски чего бы то ни было
    pub fn theme(&self) -> crate::theme::Theme {
        yami_px::look::Look::theme_from(&self.style_value(), Some(self.light))
    }

    /// вид пиксельных значков — тем же разбором, что у модулей
    pub fn pix(&self, t: &crate::theme::Theme) -> yami_px::pixel::PixStyle {
        yami_px::pixel::PixStyle::from_json(&self.style_value(), t)
    }

    /// шрифт шелла: свой; у нейтрального вида пустой — системный, а не Tiny5
    pub fn font_family(&self) -> String {
        if self.font_shell.is_empty() && self.preset == "plain" {
            "sans".into()
        } else {
            self.font_shell.clone()
        }
    }

    pub fn accent_rgb(&self) -> u32 {
        if let Some(h) = crate::theme::parse_hex(&self.accent) {
            return h;
        }
        crate::theme::PRESETS.iter().find(|p| p.id == self.palette).unwrap_or(&crate::theme::PRESETS[0]).accent
    }

    pub fn next_widget_id(&self) -> u32 {
        self.widgets.iter().map(|w| w.id).max().unwrap_or(0) + 1
    }

    pub fn widget_mut(&mut self, id: u32) -> Option<&mut Widget> {
        self.widgets.iter_mut().find(|w| w.id == id)
    }

    /// плавающие окна для просмотра фото и видео (settings → окна)
    fn float_kdl(&self, l: &mut Vec<String>) {
        let size = |l: &mut Vec<String>, w: f32, h: f32| {
            l.push(format!("    default-column-width {{ proportion {:.2}; }}", w));
            l.push(format!("    default-window-height {{ proportion {:.2}; }}", h));
        };
        if self.float_media {
            l.push("// photo and video viewers open as a floating window, not as a new column".into());
            l.push("window-rule {".into());
            l.push("    match app-id=r#\"(?i)(telegram|ayugram|64gram|kotatogram)\"# title=r#\"^(Media viewer|Просмотр медиа|Медиапросмотрщик)$\"#".into()); // i18n-ok
            for id in ["yami-view", "yami-play", "imv", "feh", "nsxiv", "sxiv", "org\\.gnome\\.Loupe", "org\\.gnome\\.eog", "org\\.kde\\.gwenview", "qimgv", "swayimg", "mpv", "vlc", "org\\.gnome\\.Showtime"] {
                l.push(format!("    match app-id=r#\"^{id}$\"#"));
            }
            l.push("    open-floating true".into());
            l.push("    open-fullscreen false".into());
            l.push("    open-focused true".into());
            size(l, self.float_w, self.float_h);
            l.push("}".into());
            l.push(String::new());
        }
        if self.float_pip {
            l.push("window-rule {".into());
            l.push("    match title=r#\"^(Picture-in-Picture|Картинка в картинке)$\"#".into()); // i18n-ok
            l.push("    open-floating true".into());
            l.push("    default-floating-position x=24 y=56 relative-to=\"bottom-right\"".into());
            l.push("    default-column-width { fixed 480; }".into());
            l.push("    default-window-height { fixed 270; }".into());
            l.push("}".into());
            l.push(String::new());
        }
        let extra = crate::games::id_regexes(&self.float_apps);
        if !extra.is_empty() {
            l.push("// your own floating apps (settings → windows)".into());
            l.push("window-rule {".into());
            for re in extra {
                l.push(format!("    match app-id=r#\"{re}\"#"));
            }
            l.push("    open-floating true".into());
            size(l, self.float_w, self.float_h);
            l.push("}".into());
            l.push(String::new());
        }
    }

    /// отступы и рамка окон: gaps — между окнами и у краёв; struts добирают край до заданного
    /// (бывают и отрицательными, если край уже промежутка). struts в niri не сливаются между
    /// файлами: свои в user.kdl заменят эти целиком. Рамка — толщина (цвета — yami-colors.kdl)
    fn layout_kdl(&self, l: &mut Vec<String>) {
        let g = self.num("win_gap");
        l.push("// window gaps and border (settings → windows): between windows, from the screen edges".into());
        l.push("layout {".into());
        l.push(format!("    gaps {g}"));
        l.push("    struts {".into());
        for (side, k) in [("left", "win_left"), ("right", "win_right"), ("top", "win_top"), ("bottom", "win_bottom")] {
            l.push(format!("        {side} {}", self.num(k) - g));
        }
        l.push("    }".into());
        crate::winlook::niri_layout(self, l);
        l.push("}".into());
        l.push(String::new());
    }

    /// углы окон: скругление по геометрии окна (рамка niri идёт по нему же). Окна на весь экран и
    /// развёрнутые niri и так рисует прямыми, игры — прямые правилом games::kdl. В режиме «стол»
    /// над плавающим окном — пиксельный заголовок шелла: у таких окон скруглены только нижние углы,
    /// и заголовок прилегает без щели
    fn corners_kdl(&self, l: &mut Vec<String>) {
        let r = self.num("win_radius");
        if r == 0 {
            return;
        }
        l.push("// window corners (settings → windows)".into());
        l.push("window-rule {".into());
        l.push(format!("    geometry-corner-radius {r}"));
        l.push("    clip-to-geometry true".into());
        l.push("}".into());
        if self.stacking && self.titlebars {
            l.push("window-rule {".into());
            l.push("    match is-floating=true".into());
            l.push(format!("    geometry-corner-radius 0 0 {r} {r}"));
            l.push("}".into());
        }
        l.push(String::new());
    }

    /// анимации на деле: выключены и сами, и в лёгком режиме
    pub fn anim(&self) -> bool {
        self.animations && !self.lite
    }
    /// размытие под панелями шелла и под терминалами на деле (лёгкий режим их снимает)
    pub fn blur_on(&self) -> bool {
        self.blur_shell && !self.lite
    }
    pub fn blur_term(&self) -> bool {
        self.blur_term && !self.lite
    }

    /// программы из castHide (настройки → окна): зрители трансляций видят на их месте чёрное, у тебя на
    /// экране всё как обычно; снимки экрана их видят — это не трансляция
    fn cast_hide_kdl(&self, l: &mut Vec<String>) {
        // как в правилах игр: «steam*» — все app-id с этим началом, остальное — буквально; одна «*»
        // спрятала бы все окна — пропускается (и правило без match тоже: оно легло бы на все окна)
        let res = crate::games::id_regexes(&self.cast_hide);
        if res.is_empty() {
            return;
        }
        l.push("// hidden from screen sharing (settings → windows): black for viewers, as usual on your screen".into());
        l.push("window-rule {".into());
        for re in res {
            l.push(format!("    match app-id=r#\"{re}\"#"));
        }
        l.push("    block-out-from \"screencast\"".into());
        l.push("}".into());
        l.push(String::new());
    }

    /// rules.kdl для niri уровня `lvl` (0 — сток, иначе наш форк: allow-tearing; ≥ 4 —
    /// `show-only-in`; ≥ 5 — `hide-from`); curtain — шторка опущена (без `show-only-in` тогда
    /// прячутся окна). Матовость — размытие под терминалами (панели шелла — своим регионом)
    pub fn fx_kdl(&self, lvl: u32, curtain: bool) -> String {
        let mut l: Vec<String> = vec!["// yami: written by the shell (settings → look, windows, games, services). Do not edit by hand: it is rewritten.".into(), String::new()];
        self.float_kdl(&mut l);
        self.layout_kdl(&mut l);
        self.corners_kdl(&mut l);
        crate::winlook::niri_rules(self, &mut l);
        crate::winanim::kdl(self, &mut l);
        crate::games::kdl(self, lvl > 0, &mut l);
        crate::skwd::kdl(self, &mut l);
        crate::curtain::kdl(lvl, curtain, self.notif_cast, &mut l);
        self.cast_hide_kdl(&mut l);
        if self.lite {
            crate::lite::kdl(&mut l);
        }
        if !self.blur_term() && !self.blur_on() {
            l.push("blur { off; }".into());
            return l.join("\n") + "\n";
        }
        for s in ["blur {", "    passes 3", "    offset 3", "    noise 0.03", "    saturation 1.2", "}", ""] {
            l.push(s.into());
        }
        if self.blur_term() {
            for s in ["window-rule {", "    match app-id=r#\"^(kitty|foot|Alacritty|org\\.wezfurlong\\.wezterm|com\\.mitchellh\\.ghostty)$\"#", "    background-effect { blur true; }", "}", ""] {
                l.push(s.into());
            }
        }
        // панели шелла niri размывает по региону, который шелл отдаёт через ext-background-effect:
        // правило на всю поверхность захватило бы и прозрачные поля под тенью
        l.join("\n") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    fn load(raw: &str) -> Settings {
        let mut s = Settings::lenient(raw);
        s.migrate(raw);
        s.migrate_seps();
        s
    }

    /// в файле один стиль: остальное из него, а названное явно сильнее
    #[test]
    fn a_bare_smooth_preset_is_smooth_whole() {
        let s = load(r#"{"preset":"plain"}"#);
        assert_eq!((s.icon_pixel, s.reveal.as_str(), s.glass), (false, "fade", 1.0));
        let s = load(r#"{"preset":"plain","iconPixel":true,"reveal":"scan","glass":0.5}"#);
        assert_eq!((s.icon_pixel, s.reveal.as_str(), s.glass), (true, "scan", 0.5));
        let (s, d) = (load("{}"), Settings::default());
        assert_eq!((s.icon_pixel, s.reveal, s.glass), (d.icon_pixel, d.reveal, d.glass));
    }

    #[test]
    fn the_style_switch_keeps_own_fonts_and_cursor_and_comes_back() {
        let d = Settings::default();
        let mut s = d.clone();
        s.set_plain(true);
        assert_eq!((s.preset.as_str(), s.font_ui.as_str(), s.icon_pixel), ("plain", "sans", false));
        s.set_plain(false);
        assert_eq!((s.preset == d.preset, s.win_radius == d.win_radius, s.icon_pixel), (true, true, true));
        // своё не трогается, а значения для модулей пишутся, только когда заданы
        s.font_shell = "Inter".into();
        s.font_ui = "Inter".into();
        s.cursor = "Breeze".into();
        s.set_plain(true);
        assert_eq!((s.font_shell.as_str(), s.font_ui.as_str(), s.cursor.as_str()), ("Inter", "Inter", "Breeze"));
        assert!(s.style_value().get("smooth").is_none());
        s.style_icons = "pixel".into();
        s.style_stroke = "bold".into();
        let v = s.style_value();
        assert_eq!((v["smooth"].as_bool(), v["stroke"].as_i64()), (Some(false), Some(18)));
    }

    #[test]
    fn cast_hide_is_one_rule_of_clean_ids() {
        let mut s = load(r#"{"castHide": "org.telegram.desktop, \"x\"; spawn \"sh\", discord"}"#);
        s.sanitize();
        let k = s.fx_kdl(0, false);
        let rule = k.split("// hidden from screen sharing").nth(1).and_then(|r| r.split("\n}\n").next()).unwrap_or("");
        assert!(rule.contains(r##"match app-id=r#"^org\.telegram\.desktop$"#"##), "{rule}");
        assert!(rule.contains(r##"match app-id=r#"^discord$"#"##), "{rule}");
        assert!(rule.contains("block-out-from \"screencast\""), "{rule}");
        // кавычки и точка с запятой из чужого файла не доходят до конфига niri
        assert!(!k.contains("spawn \"sh\"") && !rule.contains(';'), "{k}");
        assert!(!load("{}").fx_kdl(0, false).contains("hidden from screen sharing"));
        // «*» в конце — начало app-id, одиночная «*» и прочие знаки регулярок — буквально (иначе niri отверг бы весь rules.kdl)
        let mut s = load(r#"{"castHide": "steam*, *, a+b"}"#);
        s.sanitize();
        let k = s.fx_kdl(0, false);
        assert!(k.contains(r##"match app-id=r#"^steam"#"##), "{k}");
        assert!(k.contains(r##"match app-id=r#"^a\+b$"#"##), "{k}");
        assert!(!k.contains(r##"r#"^"#"##) && !k.contains(r##"^*$"##), "{k}");
    }

    #[test]
    fn migrate_only_old_files() {
        // файл установщика: бар по умолчанию, со всеми модулями и разделителями
        let s = load(r#"{"palette": "ash", "lang": "en", "fontUi": ""}"#);
        assert_eq!(s.bar_right, Settings::default().bar_right);
        // свой barRight без widgets — как написан
        assert_eq!(load(r#"{"barRight": ["vol", "settings"]}"#).bar_right, ["vol", "settings"]);
        // настоящий старый формат: флаги модулей и часы → список
        let s = load(r#"{"barKb": false, "barCpu": false, "clockX": 10}"#);
        assert_eq!(s.widgets.len(), 1);
        assert_eq!(s.widgets[0].x, 10);
        assert!(!s.bar_right.iter().any(|m| m == "kb" || m == "cpu"));
    }

    #[test]
    fn brazilian_portuguese_survives_sanitizing_and_saving() {
        for tag in ["pt-BR", "pt_BR", "pt_BR.UTF-8", "pt"] {
            let mut s = Settings { lang: tag.into(), ..Settings::default() };
            s.sanitize();
            assert_eq!(s.lang, "pt-BR");
            let saved = serde_json::to_string(&s).unwrap();
            let mut restored = Settings::lenient(&saved);
            restored.sanitize();
            assert_eq!(restored.lang, "pt-BR");
        }
    }

    #[test]
    fn tint_keeps_full_slider_range() {
        let mut s = load(r#"{"tint": 2.0}"#);
        s.sanitize();
        assert_eq!(s.tint, 2.0);
        let mut over = load(r#"{"tint": 5.0}"#);
        over.sanitize();
        assert_eq!(over.tint, 2.0);
    }

    #[test]
    fn font_sanitize_preserves_fontconfig_style_and_strips_injection() {
        let mut s = load(r#"{"fontUi": "Inter:style=SemiBold", "fontMono": "JetBrains Mono;rm -rf /"}"#);
        s.sanitize();
        assert_eq!(s.font_ui, "Inter:style=SemiBold");
        assert!(!s.font_mono.contains(';'));
    }

    #[test]
    fn corrupt_settings_restores_last_good_copy() {
        let d = yami_px::paths::private_tmp("yami-test-heal").unwrap();
        let cfg = d.join("shell.json");
        let good = d.join("shell.last-good.json");
        std::fs::write(&good, r#"{"palette": "sakura", "lang": "en"}"#).unwrap();
        std::fs::write(&cfg, "{broken json").unwrap();
        let s = Settings::load_from(&cfg, &good);
        assert_eq!(s.palette, "sakura");
        assert_eq!(s.lang, "en");
        assert!(d.join("shell.json.broken").exists());
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), r#"{"palette": "sakura", "lang": "en"}"#);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn jsonc_strips_comments_and_trailing_commas() {
        let src = "{\n  // line comment\n  \"url\": \"https://example.com//not-comment\",\n  /* block\n     comment */\n  \"palette\": \"ash\",\n  \"arr\": [1, 2, ],\n}\n";
        let clean = super::strip_jsonc(src);
        let v: serde_json::Value = serde_json::from_str(&clean).expect(&clean);
        assert_eq!(v["url"], "https://example.com//not-comment");
        assert_eq!(v["palette"], "ash");
        assert_eq!(v["arr"], serde_json::json!([1, 2]));
    }

    #[test]
    fn conf_d_layers_override_shell_json_in_lexical_order() {
        let d = yami_px::paths::private_tmp("yami-test-confd").unwrap();
        let cfg = d.join("shell.json");
        let good = d.join("shell.last-good.json");
        let confd = d.join("conf.d");
        std::fs::create_dir_all(&confd).unwrap();
        std::fs::write(&cfg, r#"{"palette": "blood", "barSplit": false}"#).unwrap();
        std::fs::write(confd.join("10-look.json"), "// look override\n{\"palette\": \"ash\",}\n").unwrap();
        std::fs::write(confd.join("20-bar.jsonc"), "/* split */\n{\"barSplit\": true, \"palette\": \"sakura\"}\n").unwrap();
        let s = Settings::load_from_with_conf(&cfg, &confd, &good);
        assert_eq!(s.palette, "sakura");
        assert!(s.bar_split);
        let _ = std::fs::remove_dir_all(&d);
    }
}
