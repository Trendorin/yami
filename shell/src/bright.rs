// Яркость экрана для OSD (из yami-lite: там нить опрашивает sysfs раз в 150 мс). Здесь опроса нет:
// ядро шлёт событие udev при каждой смене подсветки (клавиши, brightnessctl, сама прошивка), фильтр в
// ядре пропускает только подсистему backlight — в простое нить спит. Без подсветки (настольный
// монитор) нить не заводится вовсе. Поставить яркость (ползунок панели управления) — через logind
// SetBrightness: без root и без brightnessctl.

use crate::app::Msg;
use calloop::channel::Sender;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const NETLINK_KOBJECT_UEVENT: i32 = 15;
const SO_ATTACH_FILTER: i32 = 26;
/// «libudev» + магия заголовка
const MAGIC: u32 = 0xfeed_cafe;
/// MurmurHash2 слова «backlight» — так libudev кладёт подсистему в заголовок (тест ниже)
const BACKLIGHT: u32 = 0xc370_b302;

/// подсветка есть: хоть одно устройство в /sys/class/backlight
pub fn present() -> bool {
    std::fs::read_dir("/sys/class/backlight").is_ok_and(|mut d| d.next().is_some())
}

/// подсветка, которой управлять (имя, папка): как у systemd — прошивка, потом платформа, потом «сырая»
pub fn device() -> Option<(String, PathBuf)> {
    let mut v: Vec<(u8, String, PathBuf)> = std::fs::read_dir("/sys/class/backlight")
        .ok()?
        .flatten()
        .map(|e| {
            let p = e.path();
            let rank = match std::fs::read_to_string(p.join("type")).unwrap_or_default().trim() {
                "firmware" => 0,
                "platform" => 1,
                _ => 2,
            };
            (rank, e.file_name().to_string_lossy().into_owned(), p)
        })
        .collect();
    v.sort();
    v.into_iter().next().map(|(_, n, p)| (n, p))
}

static WANT: Mutex<Option<f32>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

/// поставить яркость 0..1. Тянут ползунок — значения копятся, нить берёт последнее; не ниже 1 %:
/// чёрный экран ползунком не вернуть
pub fn set(v: f32) {
    if let Ok(mut w) = WANT.lock() {
        *w = Some(v.clamp(0.01, 1.0));
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| loop {
        let next = WANT.lock().ok().and_then(|mut w| w.take());
        let Some(v) = next else {
            BUSY.store(false, Ordering::SeqCst);
            // пока гасли, пришло новое — взять его самим, если никто не взял
            if WANT.lock().is_ok_and(|w| w.is_some()) && !BUSY.swap(true, Ordering::SeqCst) {
                continue;
            }
            return;
        };
        let (Some((name, dir)), Some(c)) = (device(), crate::net::system()) else { continue };
        let max = std::fs::read_to_string(dir.join("max_brightness")).ok().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
        if max == 0 {
            continue;
        }
        let val = ((v * max as f32).round() as u32).clamp(1, max);
        if let Ok(p) = zbus::blocking::Proxy::new(&c, "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session") {
            let _ = p.call_method("SetBrightness", &("backlight", name.as_str(), val));
        }
    });
}

/// доля яркости устройства (папка в /sys): brightness / max_brightness
fn level(dir: &Path) -> Option<f32> {
    let n = |f: &str| std::fs::read_to_string(dir.join(f)).ok()?.trim().parse::<f32>().ok();
    let max = n("max_brightness").filter(|m| *m > 0.0)?;
    Some((n("brightness")? / max).clamp(0.0, 1.0))
}

/// сокет событий udev, только backlight; None — нет netlink (контейнер)
fn open() -> Option<OwnedFd> {
    // SAFETY: обычные вызовы сокетов; структуры — наши, на стеке, на время вызова
    unsafe {
        let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_RAW | libc::SOCK_CLOEXEC, NETLINK_KOBJECT_UEVENT);
        if fd < 0 {
            return None;
        }
        let fd = OwnedFd::from_raw_fd(fd);
        let mut sa: libc::sockaddr_nl = std::mem::zeroed();
        sa.nl_family = libc::AF_NETLINK as u16;
        // группа 2 — события после udev (в заголовке libudev есть хеш подсистемы — по нему фильтр)
        sa.nl_groups = 2;
        if libc::bind(fd.as_raw_fd(), &sa as *const _ as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_nl>() as u32) < 0 {
            return None;
        }
        let f = |code: u16, jt: u8, jf: u8, k: u32| libc::sock_filter { code, jt, jf, k };
        let (ld, jeq, ret) = (0x20, 0x15, 0x06);
        let prog = [f(ld, 0, 0, 8), f(jeq, 1, 0, MAGIC), f(ret, 0, 0, 0), f(ld, 0, 0, 24), f(jeq, 1, 0, BACKLIGHT), f(ret, 0, 0, 0), f(ret, 0, 0, 0xffff_ffff)];
        let fp = libc::sock_fprog { len: prog.len() as u16, filter: prog.as_ptr() as *mut _ };
        // фильтр не встал — тогда не будить шелл на каждое событие системы: без него не работаем
        if libc::setsockopt(fd.as_raw_fd(), libc::SOL_SOCKET, SO_ATTACH_FILTER, &fp as *const _ as *const libc::c_void, std::mem::size_of::<libc::sock_fprog>() as u32) < 0 {
            return None;
        }
        Some(fd)
    }
}

/// DEVPATH события (свойства — строки «КЛЮЧ=значение» через \0)
fn devpath(msg: &[u8]) -> Option<String> {
    msg.split(|b| *b == 0).find_map(|p| p.strip_prefix(b"DEVPATH=")).map(|p| String::from_utf8_lossy(p).into_owned())
}

/// нить: событие подсветки → её новая доля, если изменилась
pub fn spawn(tx: Sender<Msg>) {
    if !present() {
        return;
    }
    let _ = std::thread::Builder::new().name("bright".into()).spawn(move || {
        // начальная яркость — для ползунка панели управления, без OSD
        let mut last = device().and_then(|d| level(&d.1));
        if let Some(v) = last {
            let _ = tx.send(Msg::Bright(v, false));
        }
        let Some(fd) = open() else { return };
        let mut b = [0u8; 8192];
        loop {
            // SAFETY: читаем в свой буфер его длины
            let n = unsafe { libc::recv(fd.as_raw_fd(), b.as_mut_ptr() as *mut libc::c_void, b.len(), 0) };
            if n <= 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return;
            }
            let Some(dp) = devpath(&b[..n as usize]) else { continue };
            let Some(v) = level(&Path::new("/sys").join(dp.trim_start_matches('/'))) else { continue };
            if last.is_some_and(|l| (l - v).abs() < 0.001) {
                continue;
            }
            last = Some(v);
            if tx.send(Msg::Bright(v, true)).is_err() {
                return;
            }
        }
    });
}

// ── внешние мониторы: DDC/CI через ddcutil ─────────────────────────────────────────────────────
// У настольного монитора подсветки в /sys нет — яркость меняет сам монитор по команде DDC/CI (шина
// i2c видеовыхода). ddcutil нет или нет доступа к /dev/i2c-* (модуль i2c-dev, группа i2c или udev-правило
// пакета) — список пуст, и всё как раньше. Опроса нет: список и значения читаются при старте и при
// открытии всплывашки экрана или панели управления; ddcutil медленный (до секунды на монитор), поэтому
// всё — в нитях, а значения ползунка копятся, как у подсветки.

/// монитор с DDC/CI: шина i2c, выход (как у niri: DP-1), модель, доля яркости, максимум VCP 10
#[derive(Clone, Debug, PartialEq)]
pub struct Ddc {
    pub bus: u32,
    pub out: String,
    pub model: String,
    pub max: u32,
    pub val: f32,
}

impl Ddc {
    /// подпись ползунка: выход, а без него — модель
    pub fn label(&self) -> String {
        match (self.out.is_empty(), self.model.is_empty()) {
            (false, false) => format!("{} · {}", self.out, self.model),
            (false, true) => self.out.clone(),
            (true, false) => self.model.clone(),
            (true, true) => format!("i2c-{}", self.bus),
        }
    }
}

/// `ddcutil detect --brief`: блоки «Display N» (у «Invalid display» DDC нет) → (шина, выход, модель)
fn parse_detect(s: &str) -> Vec<(u32, String, String)> {
    let mut v = vec![];
    let mut cur: Option<(u32, String, String)> = None;
    let mut ok = false;
    for l in s.lines() {
        if !l.starts_with(' ') && !l.trim().is_empty() {
            if let Some(c) = cur.take().filter(|_| ok) {
                v.push(c);
            }
            ok = l.starts_with("Display ");
            cur = Some((u32::MAX, String::new(), String::new()));
            continue;
        }
        let Some(c) = cur.as_mut() else { continue };
        let Some((k, val)) = l.trim().split_once(':') else { continue };
        let val = val.trim();
        match k {
            "I2C bus" => c.0 = val.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(u32::MAX),
            // card1-DP-1 → DP-1, как зовёт выход niri
            "DRM connector" => c.1 = val.split_once('-').map_or(val, |(_, o)| o).to_string(),
            // «GSM:LG ULTRAGEAR:SERIAL» — производитель:модель:серийник
            "Monitor" => c.2 = val.split(':').nth(1).unwrap_or(val).trim().to_string(),
            _ => {}
        }
    }
    if let Some(c) = cur.filter(|_| ok) {
        v.push(c);
    }
    v.retain(|c| c.0 != u32::MAX);
    v
}

/// `ddcutil getvcp 10 --brief`: «VCP 10 C 50 100» → (текущее, максимум)
fn parse_vcp(s: &str) -> Option<(u32, u32)> {
    let w: Vec<&str> = s.lines().find(|l| l.starts_with("VCP 10 "))?.split_whitespace().collect();
    match w.as_slice() {
        ["VCP", "10", "C", cur, max] => Some((cur.parse().ok()?, max.parse().ok().filter(|m| *m > 0)?)),
        _ => None,
    }
}

fn ddcutil(args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("ddcutil").args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

static DDC_SCAN: AtomicBool = AtomicBool::new(false);
/// растёт с каждой установкой яркости монитора: скан, начатый раньше, не затирает новое значение
pub static DDC_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// найти мониторы с DDC/CI и их яркость → Msg::Ddc; без ddcutil — ничего, второй скан поверх идущего — тоже
pub fn ddc_scan(tx: Sender<Msg>) {
    if !crate::doctor::which("ddcutil") || DDC_SCAN.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("ddc".into()).spawn(move || {
        let gen = DDC_GEN.load(Ordering::SeqCst);
        let found = ddcutil(&["detect", "--brief"]).map(|s| parse_detect(&s)).unwrap_or_default();
        let list: Vec<Ddc> = found
            .into_iter()
            .filter_map(|(bus, out, model)| {
                let (cur, max) = parse_vcp(&ddcutil(&["--bus", &bus.to_string(), "getvcp", "10", "--brief"])?)?;
                Some(Ddc { bus, out, model, max, val: (cur as f32 / max as f32).clamp(0.0, 1.0) })
            })
            .collect();
        DDC_SCAN.store(false, Ordering::SeqCst);
        let _ = tx.send(Msg::Ddc(list, gen));
    });
}

static DDC_WANT: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());
static DDC_BUSY: AtomicBool = AtomicBool::new(false);

/// поставить яркость монитора; как у подсветки: нить берёт последнее значение каждой шины
pub fn ddc_set(d: &Ddc) {
    DDC_GEN.fetch_add(1, Ordering::SeqCst);
    let raw = (d.val.clamp(0.0, 1.0) * d.max as f32).round() as u32;
    if let Ok(mut w) = DDC_WANT.lock() {
        w.retain(|(b, _)| *b != d.bus);
        w.push((d.bus, raw));
    }
    if DDC_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| loop {
        let next = DDC_WANT.lock().ok().and_then(|mut w| (!w.is_empty()).then(|| w.remove(0)));
        let Some((bus, raw)) = next else {
            DDC_BUSY.store(false, Ordering::SeqCst);
            if DDC_WANT.lock().is_ok_and(|w| !w.is_empty()) && !DDC_BUSY.swap(true, Ordering::SeqCst) {
                continue;
            }
            return;
        };
        let _ = ddcutil(&["--bus", &bus.to_string(), "setvcp", "10", &raw.to_string()]);
    });
}

/// яркость для OSD, бара и панели управления: подсветка, а без неё — первый монитор с DDC/CI
pub fn shown(st: &crate::app::State) -> Option<f32> {
    st.bright.or_else(|| st.ddc.first().map(|d| d.val))
}

/// все экраны разом (клавиши, `msg bright`, панель управления, колесо над значком бара): подсветка
/// и каждый монитор с DDC/CI получают f(своя доля); false — менять нечего
pub fn change_all(st: &mut crate::app::State, f: impl Fn(f32) -> f32) -> bool {
    let mut any = false;
    if let Some(v) = st.bright {
        let n = f(v).clamp(0.01, 1.0);
        st.bright = Some(n);
        set(n);
        any = true;
    }
    for d in &mut st.ddc {
        d.val = f(d.val).clamp(0.0, 1.0);
        ddc_set(d);
        any = true;
    }
    any
}

pub fn step_all(st: &mut crate::app::State, delta: f32) -> bool {
    change_all(st, |v| v + delta)
}

impl crate::app::App {
    pub fn bright_cmd(&mut self, arg: &str) {
        let a = arg.trim();
        let delta = match a {
            "up" => Some(0.05),
            "down" => Some(-0.05),
            _ => a.trim_end_matches('%').parse::<f32>().ok().map(|n| n / 100.0),
        };
        let Some(d) = delta else { return };
        let changed = if matches!(a, "up" | "down") || a.starts_with('+') || a.starts_with('-') {
            step_all(&mut self.st, d)
        } else {
            change_all(&mut self.st, |_| d)
        };
        if changed {
            self.bright_changed(true);
        }
    }

    /// яркость сменили отсюда: перерисовать, что её показывает; osd — показать OSD, если панели не видно
    pub fn bright_changed(&mut self, osd: bool) {
        if self.st.popup_is("bright") || self.st.popup_is("control") {
            self.dirty(&crate::app::SKind::Popup);
        } else if osd && self.st.set.osd_bright {
            self.show_osd("bright");
        }
        if self.st.set.on_bar("bright") {
            self.dirty(&crate::app::SKind::Bar);
        }
    }

    /// список мониторов с DDC/CI из нити; установка после начала скана — оставить свои значения
    pub fn ddc_found(&mut self, mut list: Vec<Ddc>, gen: u64) {
        if gen != DDC_GEN.load(Ordering::SeqCst) {
            for d in &mut list {
                if let Some(o) = self.st.ddc.iter().find(|o| o.bus == d.bus) {
                    d.val = o.val;
                }
            }
        }
        if list != self.st.ddc {
            self.st.ddc = list;
            self.bright_changed(false);
        }
    }
}

#[cfg(test)]
mod tests {
    /// хеш подсистемы, как его считает libudev (MurmurHash2, seed 0) — тот же, что в yami-agents
    fn murmur2(b: &[u8]) -> u32 {
        let m = 0x5bd1_e995u32;
        let mut h = b.len() as u32;
        let mut c = b.chunks_exact(4);
        for k in &mut c {
            let mut k = u32::from_le_bytes([k[0], k[1], k[2], k[3]]).wrapping_mul(m);
            k ^= k >> 24;
            h = h.wrapping_mul(m) ^ k.wrapping_mul(m);
        }
        let r = c.remainder();
        if !r.is_empty() {
            for (i, x) in r.iter().enumerate() {
                h ^= (*x as u32) << (8 * i);
            }
            h = h.wrapping_mul(m);
        }
        h ^= h >> 13;
        h = h.wrapping_mul(m);
        h ^ (h >> 15)
    }

    #[test]
    fn backlight_hash() {
        assert_eq!(murmur2(b"block"), 0xf003_1db7);
        assert_eq!(murmur2(b"backlight"), super::BACKLIGHT);
    }

    #[test]
    fn devpath_from_message() {
        let m = b"libudev\0\xfe\xed\xca\xfe....ACTION=change\0DEVPATH=/devices/pci0000:00/0000:00:02.0/drm/card1/card1-eDP-1/intel_backlight\0SUBSYSTEM=backlight\0";
        assert_eq!(super::devpath(m).as_deref(), Some("/devices/pci0000:00/0000:00:02.0/drm/card1/card1-eDP-1/intel_backlight"));
    }

    #[test]
    fn step_all_updates_sysfs() {
        let mut st = crate::app::State::new(Default::default(), Default::default());
        st.bright = Some(0.5);
        assert!(super::step_all(&mut st, 0.05));
        assert!((st.bright.unwrap() - 0.55).abs() < 0.001);
    }

    #[test]
    fn step_all_reaches_ddc_monitors() {
        let mut st = crate::app::State::new(Default::default(), Default::default());
        assert!(!super::step_all(&mut st, 0.05));
        st.ddc = vec![super::Ddc { bus: 99, out: "DP-1".into(), model: String::new(), max: 100, val: 0.98 }];
        assert!(super::step_all(&mut st, 0.05));
        assert_eq!(st.ddc[0].val, 1.0);
        assert_eq!(super::shown(&st), Some(1.0));
        super::DDC_WANT.lock().unwrap().clear();
    }

    #[test]
    fn ddcutil_detect() {
        let s = "Display 1\n   I2C bus:  /dev/i2c-6\n   DRM connector:           card1-DP-1\n   Monitor:                 GSM:LG ULTRAGEAR:0x0001\n\nInvalid display\n   I2C bus:  /dev/i2c-4\n   DRM connector:           card1-eDP-1\n   Monitor:                 BOE::\n\nDisplay 2\n   I2C bus:  /dev/i2c-7\n   DRM connector:           card1-HDMI-A-1\n   Monitor:                 DEL:DELL U2415:XYZ\n";
        assert_eq!(super::parse_detect(s), vec![(6, "DP-1".into(), "LG ULTRAGEAR".into()), (7, "HDMI-A-1".into(), "DELL U2415".into())]);
        assert_eq!(super::parse_detect("No displays found.\n"), vec![]);
    }

    #[test]
    fn ddcutil_getvcp() {
        assert_eq!(super::parse_vcp("VCP 10 C 50 100\n"), Some((50, 100)));
        assert_eq!(super::parse_vcp("VCP 10 ERR\n"), None);
        assert_eq!(super::parse_vcp("VCP 10 C 50 0\n"), None);
    }
}
