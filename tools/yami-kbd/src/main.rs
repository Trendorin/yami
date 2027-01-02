mod keymap;
mod layout;
mod render;
mod theme;

use std::collections::HashMap;
use std::env;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use calloop::generic::Generic;
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, Interest, Mode as LoopMode, PostAction};
use calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::registry_handlers;
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::touch::TouchHandler;
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm, delegate_touch,
};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface, wl_touch};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2,
    zwp_input_method_v2::ZwpInputMethodV2,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

use crate::keymap::{Keymap, KEY_BACKSPACE, KEY_ENTER, KEY_SPACE};
use crate::layout::{build_keys, KeyAction, KeyDef, Layout, Mode};
use crate::render::Renderer;
use crate::theme::{load_theme, theme_stamp, Theme, ThemeStamp};

static SIG_TOGGLE: AtomicBool = AtomicBool::new(false);
static SIG_SHOW: AtomicBool = AtomicBool::new(false);
static SIG_QUIT: AtomicBool = AtomicBool::new(false);
static mut SIG_WRITE_FD: i32 = -1;

extern "C" fn handle_signal(sig: libc::c_int) {
    match sig {
        libc::SIGUSR1 => SIG_TOGGLE.store(true, Ordering::Release),
        libc::SIGUSR2 => SIG_SHOW.store(true, Ordering::Release),
        libc::SIGINT | libc::SIGTERM => SIG_QUIT.store(true, Ordering::Release),
        _ => return,
    }
    let fd = unsafe { SIG_WRITE_FD };
    if fd >= 0 {
        let byte: u8 = 1;
        unsafe {
            libc::write(fd, &byte as *const u8 as *const libc::c_void, 1);
        }
    }
}

fn setup_signals() -> OwnedFd {
    let mut fds = [0i32; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
        panic!("pipe2 failed");
    }
    unsafe {
        SIG_WRITE_FD = fds[1];
        for sig in [libc::SIGUSR1, libc::SIGUSR2, libc::SIGINT, libc::SIGTERM] {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = handle_signal as *const () as usize;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
        OwnedFd::from_raw_fd(fds[0])
    }
}

struct ActivePress {
    key_idx: usize,
    emitted: Option<(u32, bool)>,
}

struct App {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor_state: CompositorState,
    shm: Shm,
    layer_shell: LayerShell,
    vkbd_mgr: Option<ZwpVirtualKeyboardManagerV1>,
    vkbd: Option<ZwpVirtualKeyboardV1>,
    im_mgr: Option<ZwpInputMethodManagerV2>,
    im: Option<ZwpInputMethodV2>,
    im_pending_active: bool,
    im_active: bool,
    pool: SlotPool,
    layer: Option<LayerSurface>,
    pointer: Option<wl_pointer::WlPointer>,
    touch: Option<wl_touch::WlTouch>,
    keymap: Keymap,
    theme: Theme,
    theme_stamp: ThemeStamp,
    renderer: Renderer,
    layout: Layout,
    mode: Mode,
    shift: bool,
    visible: bool,
    configured: bool,
    width: u32,
    height: u32,
    default_w: u32,
    default_h: u32,
    keys: Vec<KeyDef>,
    pointer_pos: (i32, i32),
    pointer_press: Option<ActivePress>,
    touch_presses: HashMap<i32, ActivePress>,
    start: Instant,
    exit: bool,
}

impl App {
    fn now_ms(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    fn ensure_im(&mut self, seat: &wl_seat::WlSeat, qh: &QueueHandle<Self>) {
        if self.im.is_some() {
            return;
        }
        let Some(ref mgr) = self.im_mgr else {
            return;
        };
        self.im = Some(mgr.get_input_method(seat, qh, ()));
    }

    fn ensure_vkbd(&mut self, seat: &wl_seat::WlSeat, qh: &QueueHandle<Self>) {
        if self.vkbd.is_some() {
            return;
        }
        let Some(ref mgr) = self.vkbd_mgr else {
            return;
        };
        let vkbd = mgr.create_virtual_keyboard(seat, qh, ());
        if let Some((file, len)) = self.keymap.to_memfd() {
            vkbd.keymap(1, file.as_fd(), len);
        }
        self.vkbd = Some(vkbd);
    }

    fn refresh_theme(&mut self, force: bool) -> bool {
        let stamp = theme_stamp();
        if !force && stamp == self.theme_stamp {
            return false;
        }
        self.theme_stamp = stamp;
        let next = load_theme();
        if next == self.theme {
            return false;
        }
        let lang_changed = next.lang != self.theme.lang;
        self.theme = next;
        if lang_changed {
            self.rebuild_keys();
        }
        true
    }

    fn show(&mut self, qh: &QueueHandle<Self>, reload_theme: bool) {
        if reload_theme {
            self.refresh_theme(true);
        }
        if self.layer.is_some() {
            self.visible = true;
            self.redraw();
            return;
        }
        let surface = self.compositor_state.create_surface(qh);
        let layer = self.layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some("yami-kbd"),
            None,
        );
        layer.set_anchor(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, self.default_h);
        layer.set_exclusive_zone(0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        self.width = self.default_w;
        self.height = self.default_h;
        self.configured = false;
        self.visible = true;
        self.layer = Some(layer);
        self.reset_press_state();
        self.rebuild_keys();
    }

    fn hide(&mut self) {
        self.release_all();
        self.layer = None;
        self.visible = false;
        self.configured = false;
    }

    fn toggle(&mut self, qh: &QueueHandle<Self>) {
        if self.visible {
            self.hide();
        } else {
            self.show(qh, true);
        }
    }

    fn rebuild_keys(&mut self) {
        self.keys = build_keys(
            self.width as i32,
            self.height as i32,
            self.layout,
            self.mode,
            self.shift,
            self.theme.lang,
        );
    }

    fn active_press_idx(&self) -> Option<usize> {
        self.pointer_press
            .as_ref()
            .map(|p| p.key_idx)
            .or_else(|| self.touch_presses.values().next().map(|p| p.key_idx))
            .filter(|&i| i < self.keys.len())
    }

    fn redraw(&mut self) {
        if !self.visible || !self.configured {
            return;
        }
        let Some(ref layer) = self.layer else {
            return;
        };
        let w = self.width as i32;
        let h = self.height as i32;
        if w <= 0 || h <= 0 {
            return;
        }
        let stride = w * 4;
        let pressed = self.active_press_idx();
        let Ok((buffer, canvas)) = self.pool.create_buffer(w, h, stride, wl_shm::Format::Argb8888) else {
            return;
        };
        self.renderer.draw(canvas, w, h, &self.theme, &self.keys, pressed);
        let surf = layer.wl_surface();
        if buffer.attach_to(surf).is_ok() {
            surf.damage_buffer(0, 0, w, h);
            surf.commit();
        }
    }

    fn hit_test(&self, x: i32, y: i32) -> Option<usize> {
        self.keys.iter().position(|k| k.contains(x, y))
    }

    fn emit_press(&self, code: u32, need_shift: bool) {
        let Some(ref vkbd) = self.vkbd else {
            return;
        };
        let t = self.now_ms();
        if need_shift {
            vkbd.modifiers(1, 0, 0, 0);
        }
        vkbd.key(t, code, 1);
    }

    fn emit_release(&self, code: u32, need_shift: bool) {
        let Some(ref vkbd) = self.vkbd else {
            return;
        };
        let t = self.now_ms();
        vkbd.key(t, code, 0);
        if need_shift {
            vkbd.modifiers(0, 0, 0, 0);
        }
    }

    fn handle_press(&mut self, x: i32, y: i32) -> Option<ActivePress> {
        let idx = self.hit_test(x, y)?;
        let action = self.keys[idx].action;
        match action {
            KeyAction::Char(ch) => {
                let emitted = self.keymap.lookup(ch);
                if let Some((code, need_shift)) = emitted {
                    self.emit_press(code, need_shift);
                }
                Some(ActivePress { key_idx: idx, emitted })
            }
            KeyAction::Backspace => {
                self.emit_press(KEY_BACKSPACE, false);
                Some(ActivePress {
                    key_idx: idx,
                    emitted: Some((KEY_BACKSPACE, false)),
                })
            }
            KeyAction::Enter => {
                self.emit_press(KEY_ENTER, false);
                Some(ActivePress {
                    key_idx: idx,
                    emitted: Some((KEY_ENTER, false)),
                })
            }
            KeyAction::Space => {
                self.emit_press(KEY_SPACE, false);
                Some(ActivePress {
                    key_idx: idx,
                    emitted: Some((KEY_SPACE, false)),
                })
            }
            KeyAction::Shift => {
                self.reset_press_state();
                self.shift = !self.shift;
                self.rebuild_keys();
                None
            }
            KeyAction::ToggleLayout => {
                self.reset_press_state();
                self.layout = match self.layout {
                    Layout::En => Layout::Ru,
                    Layout::Ru => Layout::En,
                };
                self.mode = Mode::Alpha;
                self.shift = false;
                self.rebuild_keys();
                None
            }
            KeyAction::ToggleMode => {
                self.reset_press_state();
                self.mode = match self.mode {
                    Mode::Alpha => Mode::Symbols,
                    Mode::Symbols => Mode::Alpha,
                };
                self.shift = false;
                self.rebuild_keys();
                None
            }
            KeyAction::Hide => {
                self.hide();
                None
            }
        }
    }

    fn reset_press_state(&mut self) {
        if let Some(p) = self.pointer_press.take() {
            if let Some((code, need_shift)) = p.emitted {
                self.emit_release(code, need_shift);
            }
        }
        let presses: Vec<ActivePress> = self.touch_presses.drain().map(|(_, p)| p).collect();
        for p in presses {
            if let Some((code, need_shift)) = p.emitted {
                self.emit_release(code, need_shift);
            }
        }
    }

    fn handle_release(&mut self, press: ActivePress) {
        if let Some((code, need_shift)) = press.emitted {
            self.emit_release(code, need_shift);
            if self.shift && !matches!(code, KEY_BACKSPACE | KEY_ENTER) {
                self.shift = false;
                self.rebuild_keys();
                if self.pointer_press.as_ref().is_some_and(|p| p.key_idx >= self.keys.len()) {
                    self.pointer_press = None;
                }
                let max = self.keys.len();
                self.touch_presses.retain(|_, p| p.key_idx < max);
            }
        }
    }

    fn release_all(&mut self) {
        if let Some(p) = self.pointer_press.take() {
            self.handle_release(p);
        }
        let ids: Vec<i32> = self.touch_presses.keys().copied().collect();
        for id in ids {
            if let Some(p) = self.touch_presses.remove(&id) {
                self.handle_release(p);
            }
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.hide();
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (cw, ch) = configure.new_size;
        self.width = if cw > 0 { cw } else { self.default_w };
        self.height = if ch > 0 { ch } else { self.default_h };
        self.configured = true;
        self.reset_press_state();
        self.rebuild_keys();
        self.redraw();
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        self.ensure_vkbd(&seat, qh);
        self.ensure_im(&seat, qh);
    }

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        cap: Capability,
    ) {
        self.ensure_vkbd(&seat, qh);
        self.ensure_im(&seat, qh);
        if cap == Capability::Pointer && self.pointer.is_none() {
            if let Ok(ptr) = self.seat_state.get_pointer(qh, &seat) {
                self.pointer = Some(ptr);
            }
        }
        if cap == Capability::Touch && self.touch.is_none() {
            if let Ok(t) = self.seat_state.get_touch(qh, &seat) {
                self.touch = Some(t);
            }
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        cap: Capability,
    ) {
        if cap == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
        if cap == Capability::Touch {
            if let Some(t) = self.touch.take() {
                t.release();
            }
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        let mut dirty = false;
        for ev in events {
            match ev.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    self.pointer_pos = (ev.position.0 as i32, ev.position.1 as i32);
                }
                PointerEventKind::Press { button, .. } if button == 272 => {
                    let (x, y) = (ev.position.0 as i32, ev.position.1 as i32);
                    self.pointer_pos = (x, y);
                    if let Some(p) = self.pointer_press.take() {
                        self.handle_release(p);
                    }
                    self.pointer_press = self.handle_press(x, y);
                    dirty = true;
                }
                PointerEventKind::Release { button, .. } if button == 272 => {
                    if let Some(p) = self.pointer_press.take() {
                        self.handle_release(p);
                        dirty = true;
                    }
                }
                PointerEventKind::Leave { .. } => {
                    if let Some(p) = self.pointer_press.take() {
                        self.handle_release(p);
                        dirty = true;
                    }
                }
                _ => {}
            }
        }
        if dirty {
            self.redraw();
        }
    }
}

impl TouchHandler for App {
    fn down(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: u32,
        _: u32,
        _: wl_surface::WlSurface,
        id: i32,
        position: (f64, f64),
    ) {
        if let Some(p) = self.touch_presses.remove(&id) {
            self.handle_release(p);
        }
        if let Some(p) = self.handle_press(position.0 as i32, position.1 as i32) {
            self.touch_presses.insert(id, p);
        }
        self.redraw();
    }

    fn up(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: u32,
        _: u32,
        id: i32,
    ) {
        if let Some(p) = self.touch_presses.remove(&id) {
            self.handle_release(p);
            self.redraw();
        }
    }

    fn motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: u32,
        _: i32,
        _: (f64, f64),
    ) {
    }

    fn shape(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: i32,
        _: f64,
        _: f64,
    ) {
    }

    fn orientation(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: i32,
        _: f64,
    ) {
    }

    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch) {
        self.release_all();
        self.redraw();
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardManagerV1,
        _: wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardV1,
        _: wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpInputMethodManagerV2, ()> for App {
    fn event(
        _: &mut Self,
        _: &ZwpInputMethodManagerV2,
        _: wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_manager_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpInputMethodV2, ()> for App {
    fn event(
        state: &mut Self,
        _: &ZwpInputMethodV2,
        event: wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_v2::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_v2::Event;
        match event {
            Event::Activate => state.im_pending_active = true,
            Event::Deactivate => state.im_pending_active = false,
            Event::Done => {
                if state.im_pending_active && !state.im_active {
                    state.im_active = true;
                    state.show(qh, true);
                } else if !state.im_pending_active && state.im_active {
                    state.im_active = false;
                    state.hide();
                }
            }
            Event::Unavailable => {
                state.im = None;
                state.im_active = false;
                state.im_pending_active = false;
            }
            _ => {}
        }
    }
}

delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_seat!(App);
delegate_pointer!(App);
delegate_touch!(App);
delegate_layer!(App);
delegate_registry!(App);

fn parse_args() -> (bool, u32, u32) {
    let mut hidden = false;
    let mut w = 1280u32;
    let mut h = 260u32;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--hidden" => hidden = true,
            "--width" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    w = v;
                }
            }
            "--height" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    h = v;
                }
            }
            _ => {}
        }
    }
    (hidden, w, h)
}

fn main() {
    let (start_hidden, default_w, default_h) = parse_args();
    let sig_read_fd = setup_signals();

    let conn = Connection::connect_to_env().expect("wayland connection failed");
    let (globals, event_queue) = registry_queue_init(&conn).expect("registry init failed");
    let qh = event_queue.handle();

    let compositor_state = CompositorState::bind(&globals, &qh).expect("wl_compositor missing");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("zwlr_layer_shell_v1 missing");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm missing");
    let pool = SlotPool::new((default_w * default_h * 4) as usize, &shm).expect("shm pool failed");
    let vkbd_mgr = globals
        .bind::<ZwpVirtualKeyboardManagerV1, _, _>(&qh, 1..=1, ())
        .ok();
    let im_mgr = globals
        .bind::<ZwpInputMethodManagerV2, _, _>(&qh, 1..=1, ())
        .ok();

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        compositor_state,
        shm,
        layer_shell,
        vkbd_mgr,
        vkbd: None,
        im_mgr,
        im: None,
        im_pending_active: false,
        im_active: false,
        pool,
        layer: None,
        pointer: None,
        touch: None,
        keymap: Keymap::build(),
        theme: load_theme(),
        theme_stamp: theme_stamp(),
        renderer: Renderer::new(),
        layout: Layout::En,
        mode: Mode::Alpha,
        shift: false,
        visible: false,
        configured: false,
        width: default_w,
        height: default_h,
        default_w,
        default_h,
        keys: Vec::new(),
        pointer_pos: (0, 0),
        pointer_press: None,
        touch_presses: HashMap::new(),
        start: Instant::now(),
        exit: false,
    };

    if !start_hidden {
        app.show(&qh, false);
    }

    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("event loop failed");
    let loop_handle = event_loop.handle();
    let wl_source = WaylandSource::new(conn.clone(), event_queue);
    loop_handle
        .insert_source(wl_source, |_, queue, state| queue.dispatch_pending(state))
        .expect("wayland source failed");

    let qh_sig = qh.clone();
    loop_handle
        .insert_source(
            Generic::new(sig_read_fd, Interest::READ, LoopMode::Level),
            move |_, fd, state| {
                let mut buf = [0u8; 64];
                loop {
                    let n = unsafe {
                        libc::read(
                            fd.as_raw_fd(),
                            buf.as_mut_ptr() as *mut libc::c_void,
                            buf.len(),
                        )
                    };
                    if n <= 0 {
                        break;
                    }
                }
                if SIG_QUIT.swap(false, Ordering::AcqRel) {
                    state.release_all();
                    state.exit = true;
                }
                if SIG_TOGGLE.swap(false, Ordering::AcqRel) {
                    state.toggle(&qh_sig);
                }
                if SIG_SHOW.swap(false, Ordering::AcqRel) {
                    state.show(&qh_sig, true);
                }
                Ok(PostAction::Continue)
            },
        )
        .expect("signal source failed");

    loop_handle
        .insert_source(
            Timer::from_duration(Duration::from_millis(250)),
            |_, _, state| {
                if state.refresh_theme(false) && state.visible && state.configured {
                    state.redraw();
                }
                TimeoutAction::ToDuration(Duration::from_millis(250))
            },
        )
        .expect("timer source failed");

    while !app.exit {
        event_loop.dispatch(None, &mut app).expect("dispatch failed");
    }
}
