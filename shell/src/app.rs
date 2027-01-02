// Ядро: Wayland (layer-shell, ввод, кадры), поверхности шелла, цикл событий, маршрутизация
// кликов в действия. Состояние, которое рисуется, — в State; ресурсы (шрифты, иконки) — в Res.

use crate::config::{self, Settings};
use crate::gfx::R;
use crate::icons::{self, Icons};
use crate::niri::{self, Niri};
use crate::sys::Sys;
use crate::theme::Theme;
use crate::ui::{Act, Field, Zone};
use crate::{audio, dbus, font::Fonts, launcher, media, menu, net, notif};

use calloop::{
    channel::{self, Sender},
    timer::{TimeoutAction, Timer},
    EventLoop, LoopHandle,
};
use calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::{
    compositor::{CompositorState, Region},
    output::OutputState,
    registry::RegistryState,
    seat::{
        keyboard::Modifiers,
        pointer::cursor_shape::CursorShapeManager, SeatState,
    },
    session_lock::{SessionLock, SessionLockState, SessionLockSurface},
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface},
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm},
};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_touch},
    Connection, QueueHandle,
};
use wayland_protocols::ext::background_effect::v1::client::{ext_background_effect_manager_v1, ext_background_effect_surface_v1};
use wayland_protocols::ext::idle_notify::v1::client::{ext_idle_notification_v1, ext_idle_notifier_v1};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1};
use wayland_protocols::wp::fractional_scale::v1::client::{wp_fractional_scale_manager_v1 as frac_mgr, wp_fractional_scale_v1 as frac};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{zwp_keyboard_shortcuts_inhibit_manager_v1 as ksi_mgr, zwp_keyboard_shortcuts_inhibitor_v1 as ksi};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};

pub const BAR_H: i32 = 32;
pub const TITLE_H: i32 = 26;
/// наблюдатели простоя (wayland.rs): 0 — замок, 1 — гашение экрана

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modal {
    Launcher,
    Emoji,
    Power,
    Settings,
    /// ответ из уведомления (reply.rs)
    Reply,
    /// выбор обоев (walls.rs)
    Walls,
    /// интерактивная обводка объекта для часов за объектом (maskedit.rs)
    MaskEdit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SKind {
    Wall,
    /// снег, дождь, листья поверх обоев и салют (festive.rs): рисуются мимо общего пути
    WallFx,
    Fireworks,
    /// вырезанный передний план обоев поверх часов «за объектом» (wallobj.rs)
    WallObj,
    /// рабочий стол DE: файлы, папки и ярлыки ~/Desktop (desktop.rs)
    Desktop,
    /// полка файлов: жидкость из бара (shelf.rs)
    Shelf,
    /// поле нового имени значка (desktop.rs): поверх всего и с клавиатурой сразу
    DeskName,
    Bar,
    Dim,
    Catcher,
    Modal,
    Popup,
    Menu,
    Notifs,
    Osd,
    Widget(u32),
    Title(u64),
    /// ручка размера в правом нижнем углу плавающего окна (titles.rs)
    Grip(u64),
    EditBar,
    /// сетка под виджетами, пока их расставляют (widgets.rs)
    EditGrid,
    /// шторка для трансляций и значок «скрыто» (curtain.rs)
    Curtain,
    CurtainBadge,
    /// снимок прежнего экрана, который стирает смена темы (wave.rs)
    Wave,
    Dock,
    DockEdge,
    /// значок дока, который тащат мышью (dock.rs)
    DockDrag,
    /// подсказка, куда встанет окно у края экрана (titles.rs)
    Snap,
    /// прозрачный слой, пока окно тащат за Mod (windrag.rs)
    Hold,
}

pub struct Surf {
    pub kind: SKind,
    pub layer: LayerSurface,
    pub output: String,
    pub w: i32,
    pub h: i32,
    /// запрошенный set_size, ожидающий configure (пока Some — старый размер не рендерим)
    pub pending_size: Option<(i32, i32)>,
    pub configured: bool,
    pub pool: Option<SlotPool>,
    pub dirty: bool,
    pub frame_pending: bool,
    pub anim: bool,
    pub zones: Vec<Zone>,
    pub closing: bool,
    pub born: Instant,
    pub viewport: Option<wp_viewport::WpViewport>,
    pub margin: (i32, i32),
    /// где поверхность сейчас у композитора (подтверждено wl_display.sync): события
    /// курсора приходят относительно именно этого места, а не только что запрошенного
    pub applied: (i32, i32),
    pub input: Option<Vec<R>>,
    pub input_set: Option<Vec<R>>,
    /// обои: буфер отдан и больше не нужен
    pub release_pool: bool,
    /// когда рисовалась последний раз: большой буфер простаивающей поверхности отдаётся (render.rs)
    pub used: Instant,
    /// ещё ни разу не рисовалась: анимация появления считается от первого кадра
    pub fresh: bool,
    /// размытие фона через ext-background-effect: объект и отданный композитору регион
    pub fx: Option<ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1>,
    pub blur_set: Vec<R>,
    /// док: у какого края стоит
    pub anchor_side: String,
    /// физических пикселей на логический (wp_fractional_scale): буфер рисуется в нём,
    /// панели рисуются сразу в физических пикселях (Canvas::scaled) — на HiDPI всё чётко
    pub scale: f64,
    pub frac: Option<frac::WpFractionalScaleV1>,
    /// отпечаток последнего отданного кадра (0 — не было): тот же кадр второй раз не отдаётся —
    /// бар перерисовывается раз в секунду, а меняется обычно раз в минуту
    pub drawn: u64,
}

pub struct LockSurf {
    /// None — монитор ушёл: место в списке остаётся (номера поверхностей — индексы) и достанется следующему
    pub s: Option<SessionLockSurface>,
    /// монитор: по нему видно, у какого вывода экрана блокировки ещё нет
    pub wl: wl_output::WlOutput,
    pub output: String,
    pub w: i32,
    pub h: i32,
    pub pool: Option<SlotPool>,
    pub zones: Vec<Zone>,
    pub dirty: bool,
    pub scale: f64,
    pub frac: Option<frac::WpFractionalScaleV1>,
    pub vp: Option<wp_viewport::WpViewport>,
}

impl LockSurf {
    pub fn surface(&self) -> Option<&smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface> {
        self.s.as_ref().map(|s| s.wl_surface())
    }
    /// убрать с экрана: сначала то, что висит на поверхности, потом её саму
    pub fn end(&mut self) {
        if let Some(f) = self.frac.take() {
            f.destroy();
        }
        if let Some(v) = self.vp.take() {
            v.destroy();
        }
        self.s = None;
        self.pool = None;
        self.zones.clear();
        self.dirty = false;
        (self.w, self.h) = (0, 0);
    }
}

pub enum Msg {
    Niri(serde_json::Value),
    /// журналы прочитаны (logtab.rs)
    Logs(Vec<crate::logs::Row>),
    /// logind: система засыпает (sleep.rs)
    PrepareSleep,
    Ipc(String),
    Audio(audio::AudioState),
    Viz(Option<Box<crate::spectrum::Frame>>),
    Media(media::MediaState),
    /// живые плееры MPRIS (имена без «org.mpris.MediaPlayer2.»)
    Players(Vec<String>),
    Notif(notif::Incoming),
    NotifClose(u32),
    Tray(dbus::TrayEv),
    TrayMenu(String, Vec<menu::MItem>),
    /// счётчик программы на значке дока: id .desktop; None — ушёл с шины владелец этого имени
    Badge(String, Option<crate::dock::Badge>),
    Net(net::NetState),
    /// QR текущей сети Wi-Fi (qr.rs): имя сети и код; None — пароля не дали
    WifiQr(String, Option<crate::qr::Qr>),
    Bt(net::BtState),
    /// индикатор приватности: кто пишет микрофон, кто держит камеру, кто смотрит трансляцию
    Mic(Vec<String>),
    /// яркость подсветки 0..1 (bright.rs); true — сменилась, показать OSD
    Bright(f32, bool),
    /// подсветка клавиатуры 0..1 (bright.rs, /sys/class/leds/*kbd_backlight*)
    KbdBright(f32),
    /// внешние мониторы по DDC/CI (ddc.rs): найдены / яркость одного перечитана
    Ddc(crate::ddc::Ddc),
    DdcVal(u32, f32),
    Camera(Vec<String>),
    CastWho(u64, String),
    /// чем кончилась проверка диалога файлов (portals.rs)
    PortalTest(crate::portals::Test),
    /// прицел niri: app-id выбранного окна (пусто — отменили)
    CastPicked(String),
    /// цвет под пипеткой (dropper.rs); None — отменили
    Picked(Result<Option<[u8; 3]>, String>),
    Pam(u64, bool),
    Prof(crate::profile::Prof),
    /// предел заряда батареи после фоновой записи (sys.rs): фактическое значение из sysfs
    BatLimit(Option<u8>),
    /// дескриптор logind Inhibit для режима «не засыпать» (caffeine, #52)
    CaffeineFd(u64, Option<zbus::zvariant::OwnedFd>),
    /// события сканера отпечатков (fprintd, #55)
    Finger(crate::finger::FEv),
    /// события акселерометра для автоповорота экрана (#64)
    Gyro(crate::gyro::Ev),
    Clip(u64, Option<Vec<String>>, HashMap<String, String>),
    /// миниатюра картинки из буфера (launcher.rs thumbs_start)
    ClipThumb(String, Option<crate::gfx::Img>),
    /// строка модуля-скрипта бара (plugins.rs)
    Plugin(String, crate::plugins::Plug),
    /// файлы для «/» в лаунчере: запрос и найденное
    LFiles(String, Vec<std::path::PathBuf>),
    Art(String, Option<Box<crate::cover::Data>>),
    /// текст песни нашёлся (или нет) для трека Lyrics.key
    Lyrics(crate::lyrics::Lyrics),
    /// ответ Open-Meteo (weather.rs)
    Weather(u64, crate::weather::Weather),
    /// результаты поиска городов (weather.rs)
    WeatherHits(u64, Result<Vec<crate::weather::CityHit>, String>),
    /// автоопределение города по IP (weather.rs)
    WeatherGeo(Result<crate::weather::CityHit, String>),
    /// состояние yami-connect (phone.rs); None — служба пропала
    Phone(Option<Box<crate::phone::PState>>),
    /// команда службе телефона не вышла: почему
    PhoneErr(String),
    /// папка для присланного с телефона выбрана (yami-files --pick dir)
    PhoneDir(String),
    /// резервные копии: список и итог дела (None — просто обновление списка, busy не трогаем)
    Backups(Vec<crate::backups::Entry>, Option<Result<String, String>>),
    /// свои темы (themetab.rs): список, что сделано, применена ли тема (перечитать настройки)
    Themes(Vec<crate::bundle::Card>, String, bool),
    /// yami подключён к конфигу niri или убран из него (нить кнопки во вкладке «система»)
    NiriLink(crate::compcfg::Status, String),
    /// ход установки модулей из первой настройки (wizinst.rs)
    Install(crate::wizinst::Ev),
    Theme,
    /// recolor --templates закончил: итог в restyle.json (restyle.rs)
    Restyled,
    /// превью наборов значков и курсоров (iconsets.rs)
    Sets(Box<crate::iconsets::Sets>),
    /// установленные шрифты для открытого списка (dialfont.rs)
    Dials(u32, Vec<crate::dialfont::Family>),
    /// свой файл шрифта или Monocraft поставлен: кому он, что вышло (None — передумали), закрывались ли
    /// настройки (fontfiles.rs)
    FontAdded(Option<u32>, Option<Result<Vec<String>, String>>, bool),
    FontGone(String, Result<(), String>),
    /// свой набор поставлен (имена) или нет; None — выбор отменён
    SetAdded(Option<Result<Vec<String>, String>>),
    /// кадры шторки готовы: номер включения, картинки по мониторам
    Curtain(u64, HashMap<String, crate::gfx::Img>),
    /// прежний экран снят для смены темы (wave.rs): номер волны, картинки по мониторам
    Wave(u64, HashMap<String, crate::gfx::Img>),
    /// обои готовы (wall.rs): номер задания, картинка, акцент из неё
    /// и картинки мониторов, которым общая не подходит (другой размер, масштаб или своя картинка)
    Wall(u64, Option<crate::gfx::Img>, Option<u32>, Vec<(Vec<String>, crate::gfx::Img)>),
    /// вырезка объектов на обоях готова (cutout.rs): номер задания, (маска + глубина, устройство) или ошибка
    Cut(u64, Result<(crate::cutout::Cut, String), String>),
    /// ход или завершение скачивания ONNX-моделей (cutout.rs)
    CutDl(Option<u64>, Result<(), String>),
    /// папка выбора обоев прочитана (walls.rs): номер открытия, папка, картинки, сколько сверх MAX
    WallsListed(u64, std::path::PathBuf, Vec<std::path::PathBuf>, usize),
    /// миниатюра для выбора обоев (walls.rs): номер открытия, клетка, картинка
    WallThumb(u64, usize, Option<crate::gfx::Img>),
    /// ответ окна выбора yami-files из выбора обоев: папка ли, что выбрано, вернуться ли в настройки
    /// yami-shot, запущенный поверх настроек, закрылся: клавиатура — снова им
    ShotDone,
    WallsAsked(bool, Option<String>, bool, String),
    /// папка обоев из окна выбора, открытого из настроек (None — отменили)
    WallDir(Option<String>),
    /// мониторы, где обои рисует skwd-paper (skwd.rs, слои niri)
    SkwdLayers(Vec<String>),
    /// проверка обновлений (update.rs)
    Update(crate::update::Info),
    /// корзина очищена (или нет): что не вышло
    TrashWiped(Option<String>),
    /// содержимое папки рабочего стола изменилось (inotify, desktop.rs)
    DesktopChanged,
    /// папка стола прочитана: номер чтения, папка, содержимое; потом миниатюры по одной
    DeskScan(u64, std::path::PathBuf, Vec<crate::desktop::DeskItem>),
    DeskThumb(String, u64, Option<crate::gfx::Img>),
    /// операция с файлами кончилась (deskops.rs)
    DeskDone(crate::deskops::Done),
    /// файлы из буфера и перетаскивания (dnd.rs)
    DeskPasted(Vec<std::path::PathBuf>, std::path::PathBuf, bool, Option<(i32, i32)>),
    DeskDropped(Vec<std::path::PathBuf>, crate::dnd::DropAt, bool),
    /// полка (shelf.rs): выбраны файлы, известен их вес, готова картинка, дело сделано; число — номер захода
    ShelfFiles(Vec<std::path::PathBuf>),
    ShelfWeighed(u64, Vec<(std::path::PathBuf, u64)>),
    ShelfThumb(u64, std::path::PathBuf, crate::gfx::Img),
    /// что файл расскажет о хозяине (scour.rs)
    ShelfTells(u64, std::path::PathBuf, u8),
    ShelfDone(u64, Box<crate::squeeze::Done>, Duration),
    /// история батареи загружена в фоне (bathist.rs)
    BatHist(Vec<crate::bathist::BatSample>),
}

pub struct Res {
    pub fonts: Fonts,
    pub icons: Icons,
    /// семейство, из которого собраны fonts (fontShell)
    pub font: String,
    /// набор, из которого собраны icons (iconTheme, «авто» — уже разрешённый в системный)
    pub iset: String,
}

pub struct Popup {
    pub kind: &'static str,
    /// откуда открыта: монитор и точка у модуля бара (panels.rs `popup_place`)
    pub at: (String, i32, i32),
    /// страница панели управления (#39): Wi-Fi, bluetooth, звук, яркость открыты из неё — «назад» ведёт туда
    pub back: Option<&'static str>,
}

pub struct State {
    pub set: Settings,
    pub t: Theme,
    pub niri: Niri,
    pub sys: Sys,
    pub apps: Vec<icons::App>,
    /// отпечаток .desktop на диске: без перемен список не перечитывается
    pub apps_stamp: u64,
    pub modal: Option<Modal>,
    pub popup: Option<Popup>,
    pub menu: Option<menu::MenuState>,
    pub bar_hidden: bool,
    pub launcher: launcher::LState,
    pub emoji: crate::emoji::Emoji,
    pub power_cur: usize,
    pub stab: &'static str,
    /// прокрутка содержимого настроек: сдвиг и вкладка, к которой он относится
    pub sscroll: (i32, &'static str),
    /// высота содержимого открытой вкладки и списка вкладок с прошлого кадра
    pub sscroll_h: std::cell::Cell<i32>,
    /// видимая высота вкладки и списка вкладок с прошлого кадра (окно бывает разного размера)
    pub sview_h: std::cell::Cell<i32>,
    pub stab_view: std::cell::Cell<i32>,
    pub stab_scroll: i32,
    pub stab_h: std::cell::Cell<i32>,
    /// полоса вкладок раздела: какая выбрана и когда её выбрали (settings.rs strip)
    pub strip_at: std::cell::Cell<(&'static str, Option<Instant>)>,
    pub hex: Field,
    pub field_focus: Option<&'static str>,
    pub prof: crate::profile::Prof,
    pub disp: crate::displays::Disp,
    pub bar_ed: crate::settings::BarEd,
    pub sel_widget: u32,
    pub editing: bool,
    /// к какой линии креста (по x, по y) прилип виджет, который тащат: она горит на сетке
    pub snap_cross: (bool, bool),
    pub notifs: notif::Notifs,
    /// образец во вкладке анимаций: группа и когда пошёл (animtab.rs)
    pub anim_demo: Option<(u8, std::time::Instant)>,
    pub osd: Option<(&'static str, Instant)>,
    /// шторка для трансляций опущена
    pub curtain: Option<crate::curtain::Curtain>,
    /// индикатор приватности (privacy.rs): кто пишет микрофон, кто держит камеру, у каких потоков
    /// PipeWire уже спрошено, кто смотрит
    pub mic: Vec<String>,
    /// доля яркости экрана (ноутбук; None — подсветки нет или ещё не менялась)
    pub bright: Option<f32>,
    pub kbd_bright: Option<f32>,
    /// внешние мониторы (ddc.rs) и команда клавиши, ждущая их поиска
    pub ddc: crate::ddc::Ddc,
    pub ddc_pending: Option<String>,
    pub camera: Vec<String>,
    pub cast_asked: Vec<(u64, u32)>,
    pub audio: audio::AudioState,
    /// показанный плеер (media_pick_sync), все живые и выбранный в шапке всплывашки (#24)
    pub media: media::MediaState,
    pub players: Vec<media::MediaState>,
    pub media_pick: String,
    pub art: HashMap<String, Option<std::rc::Rc<crate::cover::Cover>>>,
    /// текст песни текущего трека (#13): ищется, только когда всплывашка его показывает
    pub lyrics: crate::lyrics::Lyrics,
    /// музыкальная сцена на столе (scene.rs)
    pub scene: crate::scene::Scene,
    pub scene_on: bool,
    /// погода (weather.rs): последний ответ, идёт ли запрос, когда спрашивали, поле города, поиск
    pub weather: crate::weather::Weather,
    pub weather_busy: bool,
    pub weather_try: Option<Instant>,
    pub weather_field: Field,
    pub weather_ui: crate::weather::WeatherUi,
    /// вкладка «шрифты»: поле «свой шрифт» (#42)
    /// итог последней установки шрифта, идёт ли загрузка, о каком спрошено «убрать?»
    pub font_note: String,
    pub font_busy: bool,
    /// когда переписать шрифты программ (fonttab.rs)
    pub fonts_due: Option<Instant>,
    pub font_ask: String,
    /// живой поиск вкладок настроек (settings.rs)
    pub set_search: Field,
    /// телефон: состояние службы yami-connect и поля вкладки (phone.rs, phonetab.rs)
    pub phone: crate::phone::Phone,
    /// вкладка резервных копий (backups.rs)
    pub bak: crate::backups::Bak,
    /// указатель строк настроек, пока ищут (setsearch.rs): язык и найденное
    pub set_hits: crate::setsearch::Index,
    /// строка, на которую привёл поиск: вкладка, высота, когда
    pub sglow: Option<(&'static str, i32, Instant)>,
    /// вкладка «что нового» (newstab.rs)
    pub news: crate::newstab::News,
    /// вкладка «журнал» (logtab.rs)
    pub logs: crate::logtab::Logs,
    /// итог перекраски программ и своих шаблонов (restyle.rs) и слепок папки шаблонов
    pub restyle: crate::restyle::Status,
    pub tpl_stamp: Option<u64>,
    /// наборы значков и курсоров для настроек → вид (None — не собраны), сборка идёт, итог установки своего
    pub sets: Option<crate::iconsets::Sets>,
    pub sets_busy: bool,
    pub sets_note: String,
    /// набор, про который спрашивают «убрать?»
    pub sets_ask: Option<String>,
    /// открытый список шрифтов часов и сами открытые шрифты (dialfont.rs)
    pub dial_pick: Option<crate::dialfont::Pick>,
    pub dials: crate::dialfont::Dials,
    /// снимок для проверки: всё сразу, без догрузки по кадрам
    pub still: bool,
    pub themes: Vec<crate::bundle::Card>,
    pub theme_note: String,
    /// звук для визуализаторов (spectrum.rs)
    pub viz: crate::spectrum::Spectrum,
    /// свой шрифт текста песен (songtext.rs)
    pub lyr_fonts: crate::songtext::Own,
    /// куда тянут полосу позиции (доля трека); перемотка — когда отпустят
    pub seek: Option<f32>,
    pub net: net::NetState,
    pub bt: net::BtState,
    pub wifi_pass: Field,
    pub wifi_target: String,
    pub wifi_qr: crate::qr::Share,
    /// правится поле правила автоматизации: номер и сторона (условие или действие)
    pub flow_field: crate::ui::Field,
    pub flow_at: Option<(usize, bool)>,
    /// о низком заряде уже сказали: 1 — на 10%, 2 — на 5%; сбрасывается на зарядке
    pub bat_warn: u8,
    /// история заряда батареи (24 ч / 6 ч) для графика во всплывашке
    pub bat_hist: crate::bathist::BatHistory,
    pub tray: Vec<dbus::TrayItem>,
    pub locked: bool,
    pub lock_field: Field,
    pub lock_osk: bool,
    pub lock_osk_alpha: bool,
    pub caps: bool,
    pub lock_status: String,
    /// «не засыпать» (caffeine, #52): гасит таймеры простоя и держит logind Inhibit
    pub caffeine: bool,
    pub caffeine_until: Option<Instant>,
    pub timers: Vec<crate::timer::Timer>,
    pub tasks: crate::tasks::Tasks,
    pub caffeine_gen: u64,
    /// момент переключения ящика `drawer` в баре — для короткой анимации искр
    pub bar_drawer_at: Option<Instant>,
    /// датчик ориентации iio-sensor-proxy доступен и последняя ориентация (#64)
    pub gyro_ok: bool,
    pub gyro_orient: String,
    pub lock_fails: u32,
    pub lock_shake: Option<Instant>,
    /// задержка после серии неверных паролей (защита от перебора)
    pub lock_until: Option<Instant>,
    /// сканер отпечатков пальцев (finger.rs, #55)
    pub finger: crate::finger::FState,
    pub cal_month: i32,
    pub blink: bool,
    pub wall: Option<std::rc::Rc<crate::gfx::Img>>,
    /// обои мониторов, где они не те, что в wall: каждому — ровно под его физические пиксели (#83)
    pub wall_by: HashMap<String, std::rc::Rc<crate::gfx::Img>>,
    /// вырезанный передний план обоев для часов «за объектом» (None, когда выключено — 0 RAM)
    pub wall_obj: Option<std::rc::Rc<crate::gfx::Img>>,
    /// вырезка объектов и глубины обоев (cutout.rs + ручной редактор maskedit.rs)
    pub cut: crate::cutout::CutState,
    /// интерактивный редактор обводки объекта (None, когда закрыт — 0 RAM)
    pub mask_ed: Option<crate::maskedit::MaskEdit>,
    /// в wall лежит уменьшенная копия (wall_park): полная уже у niri
    pub wall_parked: bool,
    pub wall_stamp: u64,
    pub started: Instant,
    pub rss: f32,
    pub titles: HashMap<u64, crate::titles::TitleGeo>,
    /// исходная геометрия (x, y, w, h) плавающих окон, развёрнутых в DE-режиме (titles.rs)
    pub saved_max: HashMap<u64, (i32, i32, i32, i32)>,
    /// «стол»: окно с фокусом — над плавающими (lift.rs)
    pub lift: crate::lift::Lift,
    /// окно у края экрана: область, куда оно встанет
    pub snap: Option<crate::gfx::R>,
    /// рабочий стол DE: файлы и ярлыки (desktop.rs)
    pub desk: crate::desktop::DeskState,
    pub wall_field: Field,
    pub keys: crate::keys::KeysUi,
    pub game: crate::games::GameMode,
    /// что есть для игр (проверяется при открытии вкладки «игры»)
    pub game_probe: crate::gameboost::Probe,
    /// конфиг niri: подключён ли yami (вкладка «система» открылась — tab_probe) и что вышло из кнопки
    pub niri_link: crate::compcfg::Status,
    /// первая настройка открыта (окно настроек в виде шагов) и пора ли её открыть (первый вход)
    pub welcome: Option<crate::welcome::Welcome>,
    /// мастер закрыт, но не пройден: следующее открытие настроек вернётся в него, на тот же шаг
    pub welcome_parked: Option<crate::welcome::Welcome>,
    pub welcome_due: bool,
    /// какие модули стоят: вкладки без своего модуля прячутся
    pub mods_here: crate::welcome::Here,
    /// файл порталов этого сеанса наш (узнаём, открывая окно) и проверка диалога файлов
    pub portal_ours: bool,
    pub portal_test: Option<crate::portals::Test>,
    pub niri_note: String,
    pub night: crate::night::Night,
    /// модули бара из скриптов (~/.config/yami/scripts)
    pub plugins: crate::plugins::Plugins,
    pub session: crate::session::Session,
    /// skwd-wall: что выбрано, его палитра, где рисует сам (skwd.rs)
    pub skwd: crate::skwd::Skwd,
    /// skwd-wall стоит на машине (проверяется при открытии настроек)
    pub skwd_here: bool,
    /// экран входа: стоит ли, включён ли greetd, как прошёл последний запуск (вкладка «экран входа»)
    pub login_probe: crate::login::Probe,
    /// виджет без подложки стоит на светлых обоях (widgets.rs, widget_contrast)
    pub widget_bg: HashMap<u32, bool>,
    pub game_field: Field,
    /// окно ответа из уведомления
    pub reply: crate::reply::Reply,
    /// координаты для ночного света
    pub geo_field: Field,
    /// настройки yami-shot (вкладка «скриншоты»)
    pub shot_cfg: crate::shotcfg::ShotCfg,
    pub shot_field: Field,
    /// папка записей и идущая запись экрана (recmod.rs)
    pub rec_field: Field,
    pub rec: Option<crate::recmod::Rec>,
    /// файлы на полке, жидкость, что течёт к ней из бара (liquid.rs), и папка для готового (shelf.rs)
    pub shelf: Option<crate::shelf::Shelf>,
    pub liquid: Option<crate::liquid::Liquid>,
    pub shelf_field: Field,
    pub float_field: Field,
    pub cast_field: Field,
    pub solid_field: Field,
    pub win_hex: Field,
    /// идёт прицел niri «какое окно спрятать из трансляций»; true — потом вернуть настройки
    pub cast_pick: Option<bool>,
    /// тот же прицел, но для списка «не просвечивают»
    pub pick_solid: bool,
    pub dock_hover: bool,
    pub dock_leave: Option<Instant>,
    /// ряд значков, волна под курсором, протяжка, счётчики (dock.rs)
    pub dock: crate::dock::Live,
    pub trash_full: bool,
    pub upd: crate::update::Upd,
    /// выбор обоев: папка, клетки, миниатюры видимых строк
    pub walls: crate::walls::Walls,
}

pub struct Press {
    pub sid: u32,
    pub act: Act,
    pub button: u32,
    pub x: f64,
    pub y: f64,
    pub zone: R,
    /// абсолютная позиция на экране в момент нажатия (для перетаскивания)
    pub ax: f64,
    pub ay: f64,
    pub moved: bool,
    pub start: (i32, i32),
    /// где стояла поверхность при нажатии: пока кнопка зажата, композитор (smithay
    /// ClickGrab) считает координаты курсора от этого места, даже если поверхность уехала
    pub origin: (i32, i32),
}

pub struct App {
    pub conn: Connection,
    pub qh: QueueHandle<App>,
    pub handle: LoopHandle<'static, App>,
    pub tx: Sender<Msg>,
    pub(crate) registry: RegistryState,
    pub(crate) seat: SeatState,
    pub outputs: OutputState,
    /// монитор, который уходит прямо сейчас: библиотека убирает его из списка только после нас
    pub leaving: Option<wl_output::WlOutput>,
    pub(crate) compositor: CompositorState,
    pub(crate) layer_shell: LayerShell,
    pub(crate) shm: Shm,
    pub(crate) cursor_mgr: Option<CursorShapeManager>,
    pub(crate) cursor_dev: Option<WpCursorShapeDeviceV1>,
    pub(crate) cursor_now: Option<Shape>,
    pub(crate) viewporter: Option<wp_viewporter::WpViewporter>,
    pub(crate) fx_mgr: Option<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1>,
    /// запись сочетаний во вкладке «клавиши»: niri отдаёт шеллу все клавиши
    pub(crate) ksi_mgr: Option<ksi_mgr::ZwpKeyboardShortcutsInhibitManagerV1>,
    /// виртуальная мышь: одно отпускание кнопки, чтобы вести окно за Mod (windrag.rs)
    pub(crate) vptr: Option<wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1>,
    pub(crate) hold: Option<crate::windrag::Hold>,
    /// шапки сейчас под окнами: одно из них ведёт сам niri (titles.rs)
    pub(crate) titles_low: bool,
    pub(crate) ksi: Option<ksi::ZwpKeyboardShortcutsInhibitorV1>,
    pub(crate) frac_mgr: Option<frac_mgr::WpFractionalScaleManagerV1>,
    /// когда отдать ядру код, который больше не исполняется (yami_px::shed_code): через 30 с после
    /// старта и после закрытия настроек или выбора обоев (их код велик, а нужен изредка)
    pub(crate) shed_at: Option<Instant>,
    /// номер последнего захода полки (shelf.rs)
    pub(crate) shelf_run: u64,
    /// нить сна ждёт здесь «заперто», чтобы отпустить сон (sleep.rs)
    pub(crate) sleep_ack: Option<std::sync::mpsc::Sender<()>>,
    /// открытый fd блокировки сна/простоя logind для caffeine (#52)
    pub(crate) caffeine_fd: Option<zbus::zvariant::OwnedFd>,
    /// отмена текущей записи/проверки отпечатка (finger.rs, #55)
    pub(crate) finger_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(crate) finger_lock_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(crate) finger_lock_gen: u64,
    /// отмена подписки на акселерометр (gyro.rs, #64)
    pub(crate) gyro_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(crate) lock_state: SessionLockState,
    pub lock: Option<SessionLock>,
    pub lock_surfs: Vec<LockSurf>,
    /// поколение замка (старый PAM-ответ не откроет новый замок) и флаг активной проверки PAM
    pub(crate) lock_gen: u64,
    pub(crate) pam_pending: bool,
    /// отложенная ориентация экрана, если поворот пришёл под замком (#64)
    pub(crate) gyro_pending: Option<String>,
    /// курсор над модулем музыки или его всплывашкой; номер отсчёта (player.rs)
    pub(crate) peek: (bool, u32),
    /// когда закрылось окно музыки: сразу за ним всплывашка из-под курсора не выскакивает
    pub(crate) peek_off: Option<Instant>,
    pub(crate) idle: Option<ext_idle_notifier_v1::ExtIdleNotifierV1>,
    pub(crate) idle_notes: Vec<ext_idle_notification_v1::ExtIdleNotificationV1>,
    pub(crate) idle_cfg: (u32, u32),
    pub(crate) pointer: Option<wl_pointer::WlPointer>,
    pub(crate) keyboard: Option<wl_keyboard::WlKeyboard>,
    /// отключённые клавиатуры: отпустить их можно, только когда кончится таймер повтора
    pub(crate) old_kb: Vec<(wl_keyboard::WlKeyboard, Instant)>,
    pub(crate) touch: Option<wl_touch::WlTouch>,
    /// активное касание сенсорного экрана (#64): (id, sid, x0, y0, last_y, прокрутка)
    pub(crate) touch_pt: Option<(i32, u32, f64, f64, f64, bool)>,
    pub(crate) enter_serial: u32,
    /// номер последнего нажатия кнопки мыши (начать перетаскивание) и любого нажатия (занять буфер)
    pub(crate) press_serial: u32,
    pub(crate) sel_serial: u32,
    pub(crate) dd_mgr: Option<smithay_client_toolkit::data_device_manager::DataDeviceManagerState>,
    pub(crate) data_dev: Option<smithay_client_toolkit::data_device_manager::data_device::DataDevice>,
    pub(crate) dnd: crate::dnd::Dnd,
    pub surfs: HashMap<u32, Surf>,
    pub(crate) next_id: u32,
    /// курсор: (поверхность, x, y); для экрана блокировки sid = u32::MAX - n
    pub ptr: Option<(u32, f64, f64)>,
    pub press: Option<Press>,
    pub(crate) last_click: Option<(Act, Instant)>,
    pub kb_surf: Option<u32>,
    pub mods: Modifiers,
    pub res: Res,
    pub st: State,
    pub set_saved: String,
    /// настройки на момент последней сверки с файлом: пока они те же, JSON не собирается
    /// (flush идёт на каждом проходе цикла — при эквалайзере 30 раз в секунду)
    pub(crate) set_seen: Settings,
    pub(crate) set_mtime: (Option<std::time::SystemTime>, Vec<(std::path::PathBuf, Option<std::time::SystemTime>)>),
    pub(crate) prefs_pending: bool,
    pub(crate) last_sample: Instant,
    pub(crate) tick_5s: Instant,
    pub(crate) tick_15s: Instant,
    pub(crate) tick_60s: Instant,
    pub(crate) tick_bak_due: Instant,
    pub(crate) last_min: u32,
    pub(crate) palette_written: String,
    /// обои: ключ того, из чего собрана текущая картинка, и номер последнего задания
    pub wall_key: String,
    pub wall_job: u64,
    /// живые поверхности festive.rs, что на них сыплется, идёт ли их таймер, год показанного салюта
    pub fx: HashMap<u32, crate::festive::Live>,
    pub fx_key: (Option<crate::festive::Kind>, i32),
    pub fx_timer: bool,
    pub fx_year: i32,
    /// композитор возвращает буфер, не дожидаясь следующего кадра (festive.rs)
    pub fx_gives: bool,
    /// правила автоматизации, которые сейчас держатся (flow.rs); прочитаны ли с прошлого запуска
    pub flow_held: Vec<crate::flow::Held>,
    pub flow_loaded: bool,
    pub wall_obj_key: String,
    /// когда пришла последняя картинка обоев; идёт пересчёт отложенной (wall_need)
    pub wall_at: Instant,
    pub wall_reload: bool,
    /// иероглиф рисуется поверх готовой картинки: его переключение — только перерисовка
    pub wall_kanji: bool,
    /// номер последнего включения шторки (поздний кадр от прошлого — мимо)
    pub curtain_wanted: u64,
    /// смена темы идёт (wave.rs) и номер последней
    pub(crate) wave: Option<crate::wave::Wave>,
    pub(crate) wave_n: u64,
    /// номер задания обоев, ответ на которое пришёл, и из чего обои на экране (волне: сменились ли)
    pub(crate) wall_got: u64,
    pub(crate) wall_src: String,
    pub quit: bool,
    /// выйти и запустить себя заново (тот же путь: после обновления — новый бинарь)
    pub restart: bool,
    /// где открыть меню программы трея: монитор, x, y
    pub tray_anchor: Option<(String, i32, i32)>,
    /// окно, которое тянут за заголовок или угол, и сколько сдвига (размера) niri уже отправлено
    pub tdrag: Option<(u64, (f64, f64))>,
    /// окна, что едут, и куда бросили последнее (glide.rs)
    pub(crate) glides: HashMap<u64, crate::glide::Glide>,
    pub(crate) glide_on: bool,
    /// где мышь держит окно, пока niri не ответил (glide.rs)
    pub(crate) held_at: Option<(f64, f64)>,
    /// пружина окон выключена: с какого мига и сколько конфигов niri прочёл до того
    pub(crate) still: Option<(std::time::Instant, u64)>,
    pub(crate) drop_at: Option<(u64, (i32, i32), std::time::Instant)>,
    /// где окно стояло в начале переноса и где курсор сейчас (в координатах монитора, на котором его взяли)
    pub tdrag_from: Option<(i32, i32)>,
    pub tdrag_at: (i32, i32),
    /// файл порталов сменился, а служба ещё по старому (portals.rs)
    pub portals_late: bool,
    /// чем в последний раз одели окна sway (titles.rs)
    pub sway_deco: String,
    /// отступы, рамки и цвета, последними посланные sway (winlook.rs)
    pub sway_look: String,
    /// окно настроек сдвинуто за заголовок: его поверхность и левый верхний угол; mdrag —
    /// угол в начале текущего перетаскивания
    pub modal_at: Option<(u32, (i32, i32))>,
    pub mdrag: Option<(i32, i32)>,
    /// ползунок пиксельности сменил шрифт программ / курсор, recolor ещё не звали
    pub look_pending: (bool, bool),
    /// окна композитора без своего IPC (wlr-foreign-toplevel, wlr.rs)
    pub wlr: crate::wlr::Wlr,
}

pub(crate) const LOCK_BASE: u32 = u32::MAX - 64;

impl State {
    pub fn new(set: Settings, niri: Niri) -> State {
        let look = yami_px::look::Look::from_json(&set.style_value(), Some(set.light));
        let (mut apps, mut apps_stamp) = (vec![], 0);
        icons::refresh_apps(&mut apps, &mut apps_stamp);
        State {
            t: look.theme,
            niri,
            sys: Sys::new(),
            apps,
            apps_stamp,
            modal: None,
            popup: None,
            menu: None,
            bar_hidden: false,
            launcher: launcher::LState::default(),
            emoji: crate::emoji::Emoji::default(),
            power_cur: 0,
            stab: "home",
            set_hits: Default::default(),
            sglow: None,
            sscroll: (0, ""),
            sscroll_h: Default::default(),
            sview_h: Default::default(),
            stab_view: Default::default(),
            stab_scroll: 0,
            stab_h: Default::default(),
            strip_at: Default::default(),
            hex: Field::default(),
            field_focus: None,
            prof: Default::default(),
            disp: Default::default(),
            bar_ed: Default::default(),
            sel_widget: 0,
            editing: false,
            snap_cross: (false, false),
            notifs: notif::Notifs::default(),
            anim_demo: None,
            osd: None,
            curtain: None,
            mic: vec![],
            bright: None,
            kbd_bright: None,
            ddc: Default::default(),
            ddc_pending: None,
            camera: vec![],
            cast_asked: vec![],
            audio: audio::AudioState::default(),
            media: media::MediaState::default(),
            players: Vec::new(),
            media_pick: String::new(),
            art: HashMap::new(),
            lyrics: Default::default(),
            scene: Default::default(),
            scene_on: false,
            weather: crate::weather::cached(),
            weather_busy: false,
            weather_try: None,
            weather_field: Field::default(),
            weather_ui: Default::default(),
            font_note: String::new(),
            font_busy: false,
            fonts_due: None,
            font_ask: String::new(),
            set_search: Field::default(),
            phone: Default::default(),
            bak: Default::default(),
            restyle: crate::restyle::load(),
            tpl_stamp: None,
            sets: None,
            sets_busy: false,
            sets_note: String::new(),
            sets_ask: None,
            dial_pick: None,
            dials: Default::default(),
            still: false,
            news: Default::default(),
            logs: Default::default(),
            themes: vec![],
            theme_note: String::new(),
            viz: Default::default(),
            lyr_fonts: Default::default(),
            seek: None,
            net: net::NetState::default(),
            bt: net::BtState::default(),
            wifi_pass: Field::default(),
            wifi_target: String::new(),
            wifi_qr: None,
            flow_field: Default::default(),
            flow_at: None,
            bat_warn: 0,
            bat_hist: Default::default(),
            tray: vec![],
            locked: false,
            lock_field: Field::default(),
            lock_osk: false,
            lock_osk_alpha: false,
            caps: false,
            lock_status: String::new(),
            caffeine: false,
            caffeine_until: None,
            timers: vec![],
            tasks: Default::default(),
            caffeine_gen: 0,
            bar_drawer_at: None,
            gyro_ok: false,
            gyro_orient: String::new(),
            lock_fails: 0,
            lock_shake: None,
            lock_until: None,
            finger: Default::default(),
            cal_month: 0,
            blink: true,
            wall: None,
            wall_by: HashMap::new(),
            wall_obj: None,
            cut: Default::default(),
            mask_ed: None,
            wall_parked: false,
            wall_stamp: 0,
            started: Instant::now(),
            rss: 0.0,
            titles: HashMap::new(),
            saved_max: HashMap::new(),
            lift: Default::default(),
            snap: None,
            desk: Default::default(),
            wall_field: Field::default(),
            keys: Default::default(),
            game: Default::default(),
            game_probe: Default::default(),
            niri_link: Default::default(),
            welcome: None,
            welcome_parked: None,
            welcome_due: false,
            mods_here: crate::welcome::Here::probe(),
            portal_ours: true,
            portal_test: None,
            niri_note: String::new(),
            night: Default::default(),
            plugins: Default::default(),
            session: Default::default(),
            skwd: Default::default(),
            skwd_here: false,
            login_probe: Default::default(),
            widget_bg: HashMap::new(),
            game_field: Field::default(),
            reply: Default::default(),
            geo_field: Field::default(),
            shot_cfg: crate::shotcfg::ShotCfg::load(),
            shot_field: Field::default(),
            rec_field: Field::default(),
            rec: None,
            shelf: None,
            liquid: None,
            shelf_field: Field::default(),
            float_field: Field::default(),
            cast_field: Field::default(),
            solid_field: Field::default(),
            win_hex: Field::default(),
            cast_pick: None,
            pick_solid: false,
            dock_hover: false,
            dock_leave: None,
            dock: Default::default(),
            trash_full: false,
            upd: crate::update::Upd::load(),
            walls: Default::default(),
            set,
        }
    }
}

/// набор значков шелла: выбранный (iconTheme) или, при «авто», тот, что сейчас у системы
pub fn icon_set(theme: &str) -> String {
    if theme.is_empty() {
        crate::icons::system_theme()
    } else {
        theme.to_string()
    }
}

pub fn run() {
    crate::proc::note_inherited();
    // второй шелл сейчас выйдет сам (ipc::serve) — в журнале от него останется одна строка
    yami_px::log::init("shell");
    // файлы старых версий — в ~/.config/yami (dirs.rs) до проверки first-run, чтобы обновившиеся с 2.x не получили мастер
    crate::dirs::migrate();
    // настроек ещё нет совсем (шелл поставлен пакетом, установщик не запускался): первый вход —
    // с первой настройкой, как после install.sh
    if !yami_px::paths::shell_settings().exists() && !crate::config::state_dir().join("install.json").exists() {
        let _ = std::fs::create_dir_all(crate::config::state_dir());
        let _ = std::fs::write(crate::config::state_dir().join("first-run"), "");
    }
    // из TTY или по ssh: понятная строка вместо паники
    let Ok(conn) = Connection::connect_to_env() else {
        eprintln!("yami-shell: no Wayland display (start it inside niri, Hyprland, sway or another Wayland compositor, or set WAYLAND_DISPLAY)");
        std::process::exit(1);
    };
    let (globals, mut queue) = registry_queue_init::<App>(&conn).expect("wayland registry");
    let qh = queue.handle();
    let mut ev: EventLoop<'static, App> = EventLoop::try_new().expect("event loop");
    let handle = ev.handle();

    let (tx, rx) = channel::channel::<Msg>();
    handle
        .insert_source(rx, |e, _, app: &mut App| {
            if let channel::Event::Msg(m) = e {
                app.on_msg(m);
            }
        })
        .expect("message channel");

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let Ok(layer_shell) = LayerShell::bind(&globals, &qh) else {
        eprintln!("yami-shell: compositor does not support zwlr_layer_shell_v1 (required for panels)");
        std::process::exit(1);
    };
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let cursor_mgr = CursorShapeManager::bind(&globals, &qh).ok();
    let viewporter: Option<wp_viewporter::WpViewporter> = globals.bind(&qh, 1..=1, ()).ok();
    let fx_mgr: Option<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let idle: Option<ext_idle_notifier_v1::ExtIdleNotifierV1> = globals.bind(&qh, 1..=1, ()).ok();
    let ksi_mgr: Option<ksi_mgr::ZwpKeyboardShortcutsInhibitManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let vptr = globals
        .bind::<wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, _, _>(&qh, 1..=1, ())
        .ok()
        .filter(|_| crate::comp::niri())
        .map(|m| m.create_virtual_pointer(None, &qh, ()));
    let frac_mgr: Option<frac_mgr::WpFractionalScaleManagerV1> = globals.bind(&qh, 1..=1, ()).ok();

    let fresh_cfg = !config::settings_path().exists();
    let mut set = Settings::load();
    if fresh_cfg {
        crate::hw::apply_fresh(&mut set, &crate::hw::Hw::probe_fast());
    }
    crate::i18n::set(&set.lang);
    let iset = icon_set(&set.icon_theme);
    let mut icons = Icons::new(&iset);
    let set_saved = set.to_json();
    let set_font = set.font_family();

    let mut niri = Niri::new();
    niri.stacking = niri.stacking || set.stacking;

    let mut st = State::new(set, niri);
    icons.set_pix(st.set.pix(&st.t), st.set.icon_pixel);
    st.notifs.leave_s = crate::notif::leave_s(&st.set);

    let mut app = App {
        conn: conn.clone(),
        qh: qh.clone(),
        handle: handle.clone(),
        tx: tx.clone(),
        registry: RegistryState::new(&globals),
        seat: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        leaving: None,
        compositor,
        layer_shell,
        shm,
        cursor_mgr,
        cursor_dev: None,
        cursor_now: None,
        viewporter,
        fx_mgr,
        ksi_mgr,
        vptr,
        hold: None,
        titles_low: false,
        ksi: None,
        frac_mgr,
        shed_at: Some(Instant::now() + Duration::from_secs(30)),
        shelf_run: 0,
        sleep_ack: None,
        caffeine_fd: None,
        finger_cancel: None,
        finger_lock_cancel: None,
        finger_lock_gen: 0,
        gyro_cancel: None,
        lock_state: SessionLockState::new(&globals, &qh),
        lock: None,
        lock_surfs: vec![],
        lock_gen: 0,
        pam_pending: false,
        gyro_pending: None,
        peek: (false, 0),
        peek_off: None,
        idle,
        idle_notes: vec![],
        idle_cfg: (0, 0),
        pointer: None,
        keyboard: None,
        old_kb: vec![],
        touch: None,
        touch_pt: None,
        enter_serial: 0,
        press_serial: 0,
        sel_serial: 0,
        dd_mgr: smithay_client_toolkit::data_device_manager::DataDeviceManagerState::bind(&globals, &qh).ok(),
        data_dev: None,
        dnd: Default::default(),
        surfs: HashMap::new(),
        next_id: 1,
        ptr: None,
        press: None,
        last_click: None,
        kb_surf: None,
        mods: Modifiers::default(),
        res: Res { fonts: Fonts::with(&set_font), icons, font: set_font, iset },
        st,
        set_saved,
        set_seen: Settings::default(),
        set_mtime: config::conf_stamp(),
        prefs_pending: false,
        last_sample: Instant::now(),
        tick_5s: Instant::now(),
        tick_15s: Instant::now(),
        tick_60s: Instant::now(),
        tick_bak_due: Instant::now() + Duration::from_secs(120),
        last_min: 99,
        palette_written: String::new(),
        wall_key: String::new(),
        wall_job: 0,
        fx: HashMap::new(),
        fx_key: (None, 0),
        fx_timer: false,
        fx_year: 0,
        fx_gives: false,
        flow_held: vec![],
        flow_loaded: false,
        wall_obj_key: String::new(),
        wall_at: Instant::now(),
        wall_reload: false,
        wall_kanji: true,
        curtain_wanted: 0,
        wave: None,
        wave_n: 0,
        wall_got: 0,
        wall_src: String::new(),
        quit: false,
        restart: false,
        tray_anchor: None,
        tdrag: None,
        glides: HashMap::new(),
        glide_on: false,
        held_at: None,
        still: None,
        drop_at: None,
        tdrag_from: None,
        tdrag_at: (0, 0),
        portals_late: false,
        sway_deco: String::new(),
        sway_look: String::new(),
        look_pending: (false, false),
        modal_at: None,
        mdrag: None,
        wlr: Default::default(),
    };
    app.wlr_bind(&globals);

    // нити: niri, IPC, D-Bus (уведомления, трей), звук, музыка
    {
        let tx = tx.clone();
        niri::spawn_stream(move |v| {
            let _ = tx.send(Msg::Niri(v));
        });
    }
    crate::ipc::serve(tx.clone());
    // шелл перезапустили посреди записи
    app.st.rec = crate::recmod::now();
    dbus::spawn(tx.clone(), app.st.set.agent_notif, app.st.set.agent_tray);
    // первый вход после установки: первая настройка в окне настроек (welcome_tick откроет её, как
    // только есть экран; закрытие снимает метку)
    app.st.welcome_due = crate::config::state_dir().join("first-run").exists();
    // окна паролей, показ экрана и автоподключение — отдельная служба; второй экземпляр выйдет сам
    if crate::proc::have("yami-agents") {
        App::spawn(&["yami-agents".to_string()]);
    }
    // телефон (yami-connect): служба и подписка на её состояние, если модуль стоит
    app.st.mods_here = crate::welcome::Here::probe();
    if app.st.mods_here.hw.fingerprint {
        app.finger_probe();
    }
    app.phone_start();
    crate::profile::refresh(None, tx.clone());
    audio::spawn(tx.clone());
    media::spawn(tx.clone());
    net::spawn_bt(tx.clone());
    crate::bright::spawn(tx.clone());
    crate::ddc::init(tx.clone());
    app.sleep_ack = Some(crate::sleep::spawn(tx.clone()));
    app.write_palette();
    app.sync_hypr_borders();
    crate::prefs::write_style(&app.st.set);
    // кто отвечает за порталы, зависит от поставленных модулей
    app.portals_start();
    app.st.timers = crate::timer::load();
    // обои: при старте палитра обычно та же, recolor не запускается — готовим картинку сами
    app.sync_wall();
    app.write_fx();
    crate::keys::write(&app.st.set, false);
    app.setup_idle();
    app.caffeine_init();
    app.sync_gyro();
    app.side_sync();
    // «стол» при входе включится, когда придёт список окон (см. on_msg)

    handle
        .insert_source(Timer::from_duration(Duration::from_millis(300)), |_, _, app: &mut App| {
            app.tick();
            TimeoutAction::ToDuration(app.tick_interval())
        })
        .expect("timer");

    // мониторы, сиденье: первые события — сразу, до цикла
    let _ = queue.roundtrip(&mut app);
    let _ = queue.roundtrip(&mut app);
    WaylandSource::new(conn.clone(), queue).insert(handle.clone()).expect("wayland source");
    // перезапуск или падение под замком: сеанс у niri заперт, а замка нет — запираем снова, до первого кадра
    if crate::lock::was_locked() {
        app.lock_now();
    } else {
        // метки нет или она от прошлого niri (шелл упал под замком, потом новый вход): yami-agents не должен
        // считать этот сеанс запертым
        crate::lock::flag(false);
    }
    // SIGTERM / SIGINT: чистый выход с Drop (остановка wlsunset/скриптов и сохранённые настройки),
    // если экран не заперт
    static STOP_SIG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    extern "C" fn on_stop(_: libc::c_int) {
        STOP_SIG.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    // SAFETY: обработчик делает только atomic store (async-signal-safe)
    unsafe {
        libc::signal(libc::SIGTERM, on_stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, on_stop as *const () as libc::sighandler_t);
    }
    app.flush();
    log_info!("start: yami-shell {}, {}, ready in {} ms", env!("CARGO_PKG_VERSION"), crate::comp::name(app.st.niri.comp), app.st.started.elapsed().as_millis());
    app.log_outputs();
    crate::displays::sync();
    loop {
        if let Err(e) = ev.dispatch(Some(Duration::from_secs(1)), &mut app) {
            // композитор ушёл или отверг запрос: без этой строки шелл просто исчезал
            log_error!("event loop: {e}{}", conn.protocol_error().map(|p| format!("; protocol error {} on {}: {}", p.code, p.object_interface, p.message)).unwrap_or_default());
            break;
        }
        if STOP_SIG.load(std::sync::atomic::Ordering::Relaxed) && !app.st.locked {
            STOP_SIG.store(false, std::sync::atomic::Ordering::Relaxed);
            app.quit = true;
        }
        app.flush();
        if app.quit || app.restart {
            break;
        }
    }
    if app.quit {
        app.save_now();
    }
    crate::hypr_borders::reset_borders();
    log_info!("{}", if app.restart { "restart" } else { "exit" });
    if app.restart {
        app.save_now();
        // exec вместо выхода: петля автозапуска niri после чистого выхода не перезапускает
        use std::os::unix::process::CommandExt;
        let args: Vec<String> = std::env::args().skip(1).collect();
        drop(app);
        let e = std::process::Command::new(yami_px::paths::self_exe()).args(args).exec();
        eprintln!("restart: {e}");
        std::process::exit(1);
    }
}

impl App {
    /// мониторы без уходящего: на него ничего ставить уже нельзя
    pub(crate) fn live_outputs(&self) -> impl Iterator<Item = wl_output::WlOutput> + '_ {
        self.outputs.outputs().filter(|o| self.leaving.as_ref() != Some(o))
    }
    /// мониторы — в журнал: половина странностей начинается с их набора и масштаба
    pub(crate) fn log_outputs(&self) {
        let l: Vec<String> = self
            .outputs
            .outputs()
            .filter_map(|o| self.outputs.info(&o))
            .map(|i| {
                let (w, h) = i.logical_size.unwrap_or_default();
                let hz = i.modes.iter().find(|m| m.current).map_or(0, |m| m.refresh_rate / 1000);
                format!("{} {w}x{h} scale {} {hz} Hz", i.name.as_deref().unwrap_or("?"), i.scale_factor)
            })
            .collect();
        log_info!("outputs: {}", if l.is_empty() { "none".into() } else { l.join(", ") });
    }

    // ── поверхности ─────────────────────────────────────────────────────────
    pub fn output_obj(&self, name: &str) -> Option<wl_output::WlOutput> {
        self.live_outputs().find(|o| self.outputs.info(o).and_then(|i| i.name.clone()).as_deref() == Some(name))
    }
    pub fn output_names(&self) -> Vec<String> {
        self.live_outputs().filter_map(|o| self.outputs.info(&o).and_then(|i| i.name.clone())).collect()
    }
    pub fn output_size(&self, name: &str) -> (i32, i32) {
        self.outputs
            .outputs()
            .filter_map(|o| self.outputs.info(&o))
            .find(|i| i.name.as_deref() == Some(name))
            .and_then(|i| i.logical_size)
            .unwrap_or((1920, 1080))
    }
    /// левый верхний угол монитора в общей системе координат
    pub fn output_pos(&self, name: &str) -> (i32, i32) {
        self.outputs.outputs().filter_map(|o| self.outputs.info(&o)).find(|i| i.name.as_deref() == Some(name)).and_then(|i| i.logical_position).unwrap_or((0, 0))
    }
    /// монитор, на котором сейчас работает человек
    pub fn focus_out(&self) -> String {
        let f = self.st.niri.focused_output();
        if !f.is_empty() && self.output_names().contains(&f) {
            return f;
        }
        self.output_names().into_iter().next().unwrap_or_default()
    }

    /// монитор рабочего стола: самый левый (верхний). Виджеты и значки за фокусом не ходят, а порядок
    /// в списке композитора меняется после каждого отключения
    pub fn home_out(&self) -> String {
        let all = self.live_outputs().filter_map(|o| self.outputs.info(&o));
        all.filter_map(|i| Some((i.logical_position.unwrap_or((0, 0)), i.name?))).min().map(|(_, n)| n).unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn mk(&mut self, kind: SKind, output: &str, layer: Layer, ns: &str, anchor: Anchor, size: (i32, i32), margin: (i32, i32, i32, i32), excl: i32, kb: KeyboardInteractivity) -> u32 {
        // панель поверх опущенной шторки: шторку — выше неё (см. curtain_raise)
        let over_curtain = layer == Layer::Overlay && !matches!(kind, SKind::Curtain | SKind::CurtainBadge) && self.st.curtain.is_some();
        let surface = self.compositor.create_surface(&self.qh);
        let out = self.output_obj(output);
        let ls = self.layer_shell.create_layer_surface(&self.qh, surface, layer, Some(ns), out.as_ref());
        ls.set_anchor(anchor);
        ls.set_size(size.0.max(0) as u32, size.1.max(0) as u32);
        ls.set_margin(margin.0, margin.1, margin.2, margin.3);
        ls.set_exclusive_zone(excl);
        ls.set_keyboard_interactivity(kb);
        // viewport у всех: Dim/Catcher растягивают буфер 1×1, остальные — буфер в физических пикселях
        let viewport = self.viewporter.as_ref().map(|v| v.get_viewport(ls.wl_surface(), &self.qh, ()));
        let id = self.next_id;
        self.next_id += 1;
        let frac = self.frac_mgr.as_ref().map(|m| m.get_fractional_scale(ls.wl_surface(), &self.qh, id));
        ls.commit();
        self.surfs.insert(
            id,
            Surf {
                kind,
                layer: ls,
                output: output.to_string(),
                w: size.0,
                h: size.1,
                pending_size: None,
                configured: false,
                pool: None,
                dirty: true,
                frame_pending: false,
                anim: false,
                zones: vec![],
                closing: false,
                born: Instant::now(),
                viewport,
                margin: (margin.3, margin.0),
                applied: (margin.3, margin.0),
                input: None,
                input_set: None,
                release_pool: false,
                used: Instant::now(),
                fresh: true,
                fx: None,
                blur_set: vec![],
                anchor_side: String::new(),
                scale: 1.0,
                frac,
                drawn: 0,
            },
        );
        if over_curtain {
            self.curtain_raise();
        }
        id
    }

    pub fn find(&self, k: &SKind) -> Vec<u32> {
        self.surfs.iter().filter(|(_, s)| &s.kind == k && !s.closing).map(|(i, _)| *i).collect()
    }
    pub fn find_on(&self, k: &SKind, out: &str) -> Option<u32> {
        self.surfs.iter().find(|(_, s)| &s.kind == k && s.output == out && !s.closing).map(|(i, _)| *i)
    }
    pub fn dirty(&mut self, k: &SKind) {
        for s in self.surfs.values_mut() {
            if &s.kind == k {
                s.dirty = true;
            }
        }
    }
    pub fn dirty_where(&mut self, f: impl Fn(&SKind) -> bool) {
        for s in self.surfs.values_mut() {
            if f(&s.kind) {
                s.dirty = true;
            }
        }
    }
    /// всё, что рисует состояние (кроме обоев и их маски переднего плана)
    pub fn dirty_all(&mut self) {
        self.dirty_where(|k| !matches!(k, SKind::Wall | SKind::WallObj));
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
    }
    pub fn destroy(&mut self, id: u32) {
        if let Some(s) = self.surfs.remove(&id) {
            if let Some(fx) = s.fx {
                fx.destroy();
            }
            if let Some(f) = s.frac {
                f.destroy();
            }
            if let Some(v) = s.viewport {
                v.destroy();
            }
            if self.ptr.map(|p| p.0) == Some(id) {
                self.ptr = None;
            }
            if self.kb_surf == Some(id) {
                self.kb_surf = None;
            }
            self.drop_press(id);
        }
    }

    /// поверхность ушла: нажатие на ней больше ни к чему, и перемотка/перетаскивание не залипнут
    fn drop_press(&mut self, id: u32) {
        if self.press.as_ref().is_some_and(|p| p.sid == id) {
            self.press = None;
            self.mdrag = None;
            (self.tdrag, self.tdrag_from) = (None, None);
            self.st.seek = None;
            self.dock_drag_reset();
            self.st.desk.band = None;
            self.st.desk.drag = None;
            if self.st.snap.take().is_some() {
                for s in self.find(&SKind::Snap) {
                    self.destroy(s);
                }
            }
        }
    }
    /// закрыть с анимацией (или сразу, если анимации выключены)
    pub fn close(&mut self, id: u32) {
        let anim = self.st.set.anim() && self.st.set.anim_close;
        if let Some(s) = self.surfs.get_mut(&id) {
            // у группы закрытие «сразу» (настройки → анимации)
            let instant = self.st.set.reveal_for(crate::render::anim_group(&s.kind), true) == "none";
            if !anim || instant || !s.configured {
                self.destroy(id);
                return;
            }
            if !s.closing {
                s.closing = true;
                s.born = Instant::now();
                s.dirty = true;
                s.layer.set_keyboard_interactivity(KeyboardInteractivity::None);
                // клики сквозь закрывающееся
                let r = Region::new(&self.compositor).ok();
                if let Some(r) = r {
                    s.layer.wl_surface().set_input_region(Some(r.wl_region()));
                }
                s.layer.commit();
            }
        }
        // закрывается посреди перемотки (Esc): бегунок — назад к игре; само нажатие живёт до
        // отпускания (тянуть заголовок окна можно и через пересоздание его поверхности)
        if self.press.as_ref().is_some_and(|p| p.sid == id) {
            self.st.seek = None;
        }
    }
    pub fn close_kind(&mut self, k: &SKind) {
        for id in self.find(k) {
            self.close(id);
        }
    }

    pub fn ensure_output_surfaces(&mut self) {
        let names = self.output_names();
        // мониторы, которых больше нет: закрываем висячие модалки/всплывашки, чтобы не оставалось битого состояния
        let gone: Vec<(u32, SKind, bool)> = self.surfs.iter().filter(|(_, s)| !names.contains(&s.output)).map(|(i, s)| (*i, s.kind.clone(), s.closing)).collect();
        for (id, kind, closing) in gone {
            if self.modal_at.is_some_and(|(mid, _)| mid == id) {
                self.modal_at = None;
                self.mdrag = None;
            }
            self.destroy(id);
            if !closing && self.find(&kind).is_empty() {
                match kind {
                    SKind::Modal => self.close_modal(),
                    SKind::Popup => self.close_popup(),
                    SKind::Menu => self.close_menu(),
                    SKind::EditBar => self.set_editing(false),
                    SKind::Shelf => self.liquid_gone(),
                    _ => {}
                }
            }
        }
        // обои на этом мониторе рисует skwd-paper — свои убрать
        let skwd: Vec<u32> = self.surfs.iter().filter(|(_, s)| s.kind == SKind::Wall && self.skwd_draws(&s.output)).map(|(i, _)| *i).collect();
        for id in skwd {
            self.destroy(id);
        }
        for n in names {
            if self.find_on(&SKind::Wall, &n).is_none() && !self.skwd_draws(&n) {
                let id = self.mk(SKind::Wall, &n, Layer::Background, "yami-wall", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
                // мышь сквозь обои: щёлкать на них нечего, а вход и выход курсора перерисовывали
                // бы всю картинку
                if let Some(s) = self.surfs.get_mut(&id) {
                    s.input = Some(vec![]);
                }
                // монитор появился: теперь известен его размер (обои режутся под него)
                self.sync_wall();
                // и шторку на него, если она опущена
                self.curtain_show();
            }
        }
        self.sync_bar_outputs();
        // монитор сменил размер: ширина бара в процентах — от новой
        self.sync_bar();
        self.sync_desktop();
        self.sync_widgets();
        self.sync_dock();
        self.sync_lock_surfs();
        self.fx_sync();
    }

    pub fn toggle_bar(&mut self) {
        self.st.bar_hidden = !self.st.bar_hidden;
        if self.st.bar_hidden {
            for id in self.find(&SKind::Bar) {
                self.destroy(id);
            }
        }
        self.ensure_output_surfaces();
    }

    pub fn close_all(&mut self) {
        self.close_modal();
        self.close_popup();
        self.close_menu();
    }
}
