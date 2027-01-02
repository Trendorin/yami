// Действия панелей шелла. Сам немедленный UI (кнопки, поля, зоны) — общий, в yami-px:
// им же рисуют файловый менеджер и диалоги.

pub use yami_px::ui::{Cur, Field, Tone};

pub type Ui<'a, 'b> = yami_px::ui::Ui<'a, 'b, Act>;
pub type Zone = yami_px::ui::Zone<Act>;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// глушит клики (фон панели)
    Block,
    CloseModal,
    // бар
    Launcher,
    Power,
    Settings,
    Ws(u64),
    /// пустое место под стол с этим номером (кубики «всегда N», workspaces.rs)
    WsAt(u32),
    Task(u64),
    Tray(String),
    Mode,
    Kb,
    Osk,
    Popup(&'static str),
    // лаунчер
    LRun(usize),
    /// вернуть спрятанную программу
    LShow(usize),
    LTab(bool),
    LPin(usize),
    LDel(usize),
    LWipe,
    // питание
    PowerDo(usize),
    // настройки
    STab(&'static str),
    /// первая настройка (welcome.rs): шаг, назад/дальше, язык, стиль, модуль, установка, niri, чужая программа
    WStep(usize),
    WBack,
    WNext,
    WLang(&'static str),
    WPlain(bool),
    WMod(usize),
    WInstall,
    WNiri(&'static str),
    WOther(usize),
    /// «все настройки» шага: номер вкладки, u8::MAX — обратно к шагу
    WMore(u8),
    /// выбор на странице мастера: что именно, см. wizpages::set
    WSet(&'static str),
    /// вопрос при закрытии мастера: 0 — продолжить, 1 — закрыть и вернуться позже, 2 — больше не показывать
    WLeave(u8),
    /// настройки → вид: набор значков / курсоров по номеру карточки (iconsets.rs)
    SIconSet(usize),
    SCursorSet(usize),
    /// убрать свой набор: спросить на карточке (пусто — передумал), убрать
    SSetAsk(String),
    /// шрифты: открыть список (номер места, dialfont.rs), выбрать, начертание вперёд-назад, закрыть
    FPick(u32),
    FSet(String),
    FStyle(i32),
    FClose,
    /// свой файл, загрузка Monocraft, спросить об удалении своего (пусто — передумал), убрать
    FAdd,
    FGet,
    FAsk(String),
    FDel(String),
    SSetDel(String),
    /// окраска пиксельных значков: own — свои цвета, иначе iconTone
    SIconTone(String),
    /// найденная строка настройки: вкладка и высота в ней (setsearch.rs)
    SHit(&'static str, i32),
    /// настройки → что нового (newstab.rs)
    News(crate::newstab::NewsAct),
    /// настройки → журнал (logtab.rs)
    Logs(crate::logtab::LogAct),
    /// колесо над содержимым вкладки и над списком вкладок
    SScroll,
    SSideScroll,
    /// ползунок прокрутки: 0 — вкладка, 1 — список вкладок, 2 — список клавиш
    SBar(u8),
    /// размер окна настроек за край: 1 — правый, 2 — нижний, 3 — угол
    MSize(u8),
    SPreset(usize),
    SBool(&'static str),
    /// плитка выбора в настройках дока (dockset.rs): ключ и значение
    SPick(&'static str, &'static str),
    /// настройки → цвет → программы: красить ли эту программу (config::THEME_APPS)
    SThemeApp(&'static str),
    /// свой шаблон, изменённый руками, — перезаписать (#27)
    STplForce(usize),
    /// свой шаблон: включить или выключить (#31, templatesOff)
    STplToggle(usize),
    /// готовый шаблон из каталога (catalog.rs) — в свои
    STplAdd(usize),
    SSlider(&'static str, f32, f32, i32),
    SCycle(&'static str),
    /// место на схеме экрана: бар (bar_pos), карточки уведомлений (notif_pos), OSD (osd_pos) — сразу значение
    SPlace(&'static str, &'static str),
    /// настройки → анимации: группа (config::ANIM_GROUPS) и что в ней менять (animtab.rs)
    SAnim(u8, u8),
    /// число в пикселях (config::NUMS): на шаг вниз (-1) или вверх (+1); колесо — тоже
    SNum(&'static str, i32),
    /// вкладка «обновления»: выбрать, куда откатиться («prev» — прошлая сборка, иначе версия)
    UpdSel(String),
    /// шторка для трансляций: опустить / поднять
    Curtain,
    /// вкладка «обои» (wall.rs)
    SWall(&'static str),
    /// своя картинка монитора (номер в wall::outputs): выбрать или вернуть общую
    SWallOut(usize, bool),
    /// эффект поверх обоев (номер в festive::FX) и салют
    /// правило автоматизации: что сделать и с каким
    Flow(&'static str, usize),
    WallFx(usize),
    Fireworks,
    /// пункт панели скриншотов: показать или убрать (shotcfg::ITEMS)
    ShotItem(&'static str),
    /// редактор вырезки объекта для часов за объектом (maskedit.rs)
    MaskCanvas,
    MaskOp(&'static str),
    /// выбор обоев (walls.rs): клетка, колесо над сеткой, другая папка, другой файл, назад
    WallPick(usize),
    WallsScroll,
    WallsDir,
    WallsFile,
    WallsBack,
    /// модуль бара во вкладке «бар»: тащить (сторона, индекс), новый, убрать
    SModDrag(usize, usize),
    SModNew(String),
    /// щелчок по модулю-скрипту: его команда
    Plug(String),
    NightToggle,
    Caffeine,
    BarDrawer,
    ReplySend,
    SModDel(usize, usize),
    /// свои темы: применить, удалить (themetab.rs)
    STheme(usize),
    SThemeDel(usize),
    SWidgetAdd(&'static str),
    SWidgetDel(u32),
    SWidgetOpt(u32, &'static str),
    SWidgetSel(u32),
    SEdit,
    SResetPos,
    SField(&'static str),
    /// настройки → бар → столы: поле и шаг (±1), чей набор правим (workspaces.rs)
    SWs(&'static str, i32),
    SWsComp(&'static str),
    // меню
    Menu(usize),
    MenuChip(usize, usize),
    MenuBack,
    // всплывашки
    CalMonth(i32),
    /// действия погоды (weather.rs): search | locate | refresh | picker | units
    WeatherOp(&'static str),
    /// выбрать город из найденных (weather.rs)
    WeatherHit(usize),
    /// ползунок яркости во всплывашке: -1 — подсветка ноутбука, N — монитор N по DDC/CI (ddc.rs)
    Bright(i32),
    /// панель управления: открыть её страницу (net bt sound bright) или вкладку с рейки (#39)
    CtlPage(&'static str),
    CtlTab(&'static str),
    VolSlider,
    /// панель управления (control.rs): вертикальные ползунки громкости и яркости
    CtlVol,
    CtlBright,
    /// пустое место бара: ПКМ — панель управления
    BarBg,
    /// запереть экран сейчас (плитка панели)
    LockNow,
    /// настройки → бар: плитка панели управления вкл-выкл
    SCtlTile(&'static str),
    VolMute,
    Sink(String),
    /// разъём выхода (выход, разъём): колонки или наушники одной карты
    SinkPort(String, String),
    /// профиль звуковой карты (карта, профиль)
    CardProfile(String, String),
    /// микрофон по умолчанию (всплывашка звука, #10)
    Source(String),
    MicSlider,
    MicMute,
    AppVol(u32),
    AppMute(u32),
    /// перебросить поток программы на следующий выход звука (soundtab.rs)
    StreamSink(u32),
    MediaPlay,
    MediaNext,
    MediaPrev,
    /// перемотка по полосе позиции (тянуть; сама перемотка — при отпускании)
    MediaSeek,
    /// вид всплывашки музыки — следующий (#13)
    MediaView,
    /// другой из похожих текстов песни
    LyrNext,
    /// шапка всплывашки музыки: другой плеер (#24)
    MediaPlayer,
    Wifi(bool),
    WifiNet(String),
    WifiRescan,
    /// сохранённый профиль сети: подключить/отключить, автоподключение, забыть (nettab.rs)
    NetConn(String, bool),
    /// показать или спрятать QR текущей сети Wi-Fi
    WifiQr,
    NetAuto(String, bool),
    NetForget(String),
    BtPower(bool),
    BtDev(String),
    BtScan,
    /// забыть сопряжённое устройство (#36)
    BtForget(String),
    /// настройки → службы: забыть глобальные клавиши приложения (agents.rs)
    KeysForget(String),
    /// настройки → bluetooth: все устройства (#36)
    BtSettings,
    /// телефон (phone.rs): кнопка с командой (ring, clip, send, accept…)
    Phone(&'static str),
    /// сопрячь устройство из списка «рядом» (id)
    PhonePair(String),
    /// принять или отклонить/отменить сопряжение конкретного устройства (cmd, id)
    PhoneDev(&'static str, String),
    /// уведомление телефона: ключ и что сделать (reply, dismiss)
    PhoneNote(String, &'static str),
    /// отменить передачу (id)
    PhoneCancel(u64),
    /// забыть сопряжённое устройство (id)
    PhoneForget(String),
    /// переключить ключ connect.json (вкладка «телефон»)
    PhoneCfg(&'static str),
    /// команда с телефона: удалить n-ю / добавить из полей
    PhoneCmdDel(usize),
    PhoneCmdAdd,
    /// своя кнопка телефона: запустить её команду (номер в phoneCustom)
    PhoneRun(usize),
    /// вкладка «телефон»: место кнопки (0 — всплывашка, 1 — виджет; номер места) — следующая кнопка
    PhoneSlot(u8, usize),
    /// своя кнопка: добавить из полей, удалить, сменить значок (usize::MAX — у новой)
    PhoneBtnAdd,
    PhoneBtnDel(usize),
    PhoneBtnIcon(usize),
    /// резервные копии (backups.rs): сохранить, сама каждый день, сколько хранить, «вернуть» (спросить
    /// и вернуть), сохранить в файл (пусто — снять сейчас), удалить, вернуть из файла
    BakSave,
    BakAuto,
    /// отпустить чужие конфиги: первое нажатие спрашивает, второе делает
    BakOutside,
    BakKeep,
    BakSure(String),
    BakRestore(String),
    BakExport(String),
    BakDelete(String),
    BakImport,
    /// закрыть всплывашку и открыть вкладку настроек (панель управления → «настроить бар»)
    OpenTab(&'static str),
    /// запись экрана: go, stop, pause (recmod.rs)
    Rec(&'static str),
    /// папка записей из поля настроек
    RecDir,
    /// полка файлов (shelf.rs): кнопка, выбранный формат, сам файл и крестик на нём
    Shelf(&'static str),
    ShelfFmt(&'static str),
    ShelfTile(usize),
    ShelfDrop(usize),
    /// остановить трансляцию PipeWire (сеанс niri)
    CastStop(u64),
    /// щелчком по окну спрятать его программу из трансляций (или вернуть)
    CastPick,
    /// прицел: программа, которая не просвечивает без фокуса (winlook.rs)
    SolidPick,
    /// выбор эмодзи (emoji.rs)
    EmojiOpen,
    EmojiCat(usize),
    EmojiPick(String),
    Dnd,
    NotifClear,
    NotifDel(u32),
    #[allow(clippy::enum_variant_names)]
    NotifAct(u32, String),
    NotifClick(u32),
    SysMon,
    /// завершить программу из списка «кто ест»: по имени
    TaskEnd(String),
    /// снять таймер: время его конца
    TimerDrop(u64),
    // заголовки окон
    TDrag(u64),
    TMin(u64),
    TMax(u64),
    TClose(u64),
    /// угол плавающего окна на «столе»: тянуть — размер
    TSize(u64),
    /// заголовок окна настроек: тянуть — окно едет
    MDrag,
    // рабочий стол DE (desktop.rs)
    DeskBg,
    /// поле нового имени значка: щелчок ставит курсор, протяжка выделяет
    DeskName,
    DeskItem(String),
    // виджеты
    WDrag(u32),
    WResize(u32),
    WMenu(u32),
    WQuickMenu(u32),
    EditDone,
    /// id программы: номера в ряду сдвигаются, пока кнопка нажата
    DockItem(String),
    /// пустое место панели дока
    DockBg,
    DockLauncher,
    DockTrash,
    DockPin(String, i32),
    LockField,
    LockKey(char),
    LockBack,
    LockEnter,
    LockOskToggle,
    LockOskMode,
    Prof(String),
    BatLimit(u8),
    BatGraph(&'static str),
    FingerPick(&'static str),
    FingerOp(&'static str),
    Disp(&'static str),
    DispSel(usize),
    DispDrag(usize),
    // клавиши (keys.rs)
    KeyCat(&'static str),
    KeyRec(String),
    KeyReset(String),
    KeyDel(usize),
    KeyAdd,
    KeyScroll,
}

impl Act {
    pub fn is_drag(&self) -> bool {
        matches!(self, Act::SSlider(..) | Act::VolSlider | Act::CtlVol | Act::CtlBright | Act::Bright(_) | Act::MicSlider | Act::AppVol(_) | Act::MediaSeek | Act::TDrag(_) | Act::TSize(_) | Act::MDrag | Act::MSize(_) | Act::SBar(_) | Act::WDrag(_) | Act::WResize(_) | Act::DispDrag(_) | Act::SModDrag(..) | Act::SModNew(_) | Act::MaskCanvas | Act::DeskItem(_) | Act::DeskBg | Act::DeskName | Act::DockItem(_) | Act::ShelfTile(_))
    }
}

impl yami_px::ui::Action for Act {
    fn block() -> Self {
        Act::Block
    }
}
