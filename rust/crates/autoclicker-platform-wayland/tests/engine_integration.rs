#![cfg(all(
    target_os = "linux",
    feature = "wayland-wlr",
    feature = "evdev-backend"
))]

use std::io::Write;
use std::mem::size_of;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use autoclicker_core::{
    AutoClickEngine, ClickConfiguration, EngineEvent, MouseBackend, MouseButton, MouseClickType,
    PlatformError, Point,
};
use autoclicker_platform_wayland::capabilities::{
    mouse_button_evdev_code, parse_function_key_evdev,
};
use autoclicker_platform_wayland::evdev_hotkey::EvdevHotkeyDriver;
use autoclicker_platform_wayland::uinput_pointer::{make_input_event, EV_KEY};
use autoclicker_platform_wayland::wlr_pointer::WlrVirtualPointerDriver;
use wayland_protocols::xdg::xdg_output::zv1::server::{zxdg_output_manager_v1, zxdg_output_v1};
use wayland_protocols_wlr::virtual_pointer::v1::server::{
    zwlr_virtual_pointer_manager_v1, zwlr_virtual_pointer_v1,
};
use wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use wayland_server::protocol::{wl_output, wl_seat};
use wayland_server::{
    Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, New, WEnum,
};

struct TestClientData;

impl ClientData for TestClientData {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

#[derive(Default)]
struct Recorded {
    motions: Vec<(u32, u32, u32, u32)>,
    presses: usize,
    releases: usize,
    buttons: Vec<(u32, u32)>,
}

struct ServerState {
    recorded: Arc<Mutex<Recorded>>,
    output: Option<wl_output::WlOutput>,
}

impl GlobalDispatch<wl_seat::WlSeat, ()> for ServerState {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<wl_seat::WlSeat>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for ServerState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_seat::WlSeat,
        _: wl_seat::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl GlobalDispatch<wl_output::WlOutput, ()> for ServerState {
    fn bind(
        state: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<wl_output::WlOutput>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let output = data_init.init(resource, ());
        output.geometry(
            0,
            0,
            500,
            300,
            wl_output::Subpixel::Unknown,
            "Test".to_string(),
            "Main".to_string(),
            wl_output::Transform::Normal,
        );
        output.mode(wl_output::Mode::Current, 1920, 1080, 60_000);
        output.done();
        state.output = Some(output);
    }
}

impl Dispatch<wl_output::WlOutput, ()> for ServerState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_output::WlOutput,
        _: wl_output::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl GlobalDispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for ServerState {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for ServerState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &zxdg_output_manager_v1::ZxdgOutputManagerV1,
        request: zxdg_output_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let zxdg_output_manager_v1::Request::GetXdgOutput { id, .. } = request {
            let xdg = data_init.init(id, ());
            xdg.logical_position(0, 0);
            xdg.logical_size(1920, 1080);
            xdg.done();
        }
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, ()> for ServerState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &zxdg_output_v1::ZxdgOutputV1,
        _: zxdg_output_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl GlobalDispatch<zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, ()>
    for ServerState
{
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, ()> for ServerState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
        request: zwlr_virtual_pointer_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_virtual_pointer_manager_v1::Request::CreateVirtualPointer { id, .. } = request {
            data_init.init(id, ());
        }
    }
}

impl Dispatch<zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1, ()> for ServerState {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
        request: zwlr_virtual_pointer_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let mut rec = state.recorded.lock().unwrap();
        match request {
            zwlr_virtual_pointer_v1::Request::MotionAbsolute {
                x,
                y,
                x_extent,
                y_extent,
                ..
            } => {
                rec.motions.push((x, y, x_extent, y_extent));
            }
            zwlr_virtual_pointer_v1::Request::Button { button, state, .. } => {
                let raw = match state {
                    WEnum::Value(v) => v as u32,
                    WEnum::Unknown(v) => v,
                };
                if raw == 1 {
                    rec.presses += 1;
                } else {
                    rec.releases += 1;
                }
                rec.buttons.push((button, raw));
            }
            _ => {}
        }
    }
}

struct CompositorServer {
    stop: Arc<AtomicBool>,
    recorded: Arc<Mutex<Recorded>>,
    handle: Option<JoinHandle<()>>,
}

impl CompositorServer {
    fn start() -> (Self, UnixStream) {
        let (client_stream, server_stream) = UnixStream::pair().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop);
        let recorded = Arc::new(Mutex::new(Recorded::default()));
        let rec_bg = Arc::clone(&recorded);

        let handle = thread::spawn(move || {
            let mut display: Display<ServerState> = Display::new().unwrap();
            let mut dh = display.handle();
            dh.create_global::<ServerState, wl_seat::WlSeat, _>(1, ());
            dh.create_global::<ServerState, wl_output::WlOutput, _>(4, ());
            dh.create_global::<ServerState, zxdg_output_manager_v1::ZxdgOutputManagerV1, _>(3, ());
            dh.create_global::<
                ServerState,
                zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
                _,
            >(2, ());
            dh.insert_client(server_stream, Arc::new(TestClientData))
                .unwrap();

            let mut state = ServerState {
                recorded: rec_bg,
                output: None,
            };
            while !stop_bg.load(Ordering::SeqCst) {
                let _ = display.dispatch_clients(&mut state);
                let _ = display.flush_clients();
                thread::sleep(Duration::from_millis(5));
            }
        });

        (
            Self {
                stop,
                recorded,
                handle: Some(handle),
            },
            client_stream,
        )
    }

    fn wait_for(&self, timeout: Duration, mut pred: impl FnMut(&Recorded) -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if pred(&self.recorded.lock().unwrap()) {
                return true;
            }
            thread::sleep(Duration::from_millis(5));
        }
        pred(&self.recorded.lock().unwrap())
    }
}

impl Drop for CompositorServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

struct WlrMouseAdapter {
    driver: Mutex<WlrVirtualPointerDriver>,
}

impl MouseBackend for WlrMouseAdapter {
    fn click(
        &self,
        button: MouseButton,
        click_type: MouseClickType,
        position: Option<Point>,
        cancel: &AtomicBool,
    ) -> Result<(), PlatformError> {
        self.driver
            .lock()
            .unwrap()
            .click(button, click_type, position, cancel)
    }

    fn cursor_position(&self) -> Result<Point, PlatformError> {
        Err(PlatformError::Unsupported(
            "not exposed on Wayland".to_string(),
        ))
    }
}

fn send_key_press(stream: &mut UnixStream, code: u16) {
    let ev = make_input_event(EV_KEY, code, 1);
    let len = size_of::<libc::input_event>();
    // SAFETY: `ev` is valid plain C data.
    let bytes =
        unsafe { std::slice::from_raw_parts((&ev as *const libc::input_event).cast::<u8>(), len) };
    stream.write_all(bytes).unwrap();
    stream.flush().unwrap();
}

#[test]
fn engine_runs_fixed_double_click_repeat_count_over_wlr_compositor() {
    let (compositor, stream) = CompositorServer::start();
    let driver = WlrVirtualPointerDriver::connect_stream(stream)
        .unwrap()
        .with_timings(Duration::from_millis(5), Duration::from_millis(5));
    let mouse = Arc::new(WlrMouseAdapter {
        driver: Mutex::new(driver),
    });
    let engine = AutoClickEngine::new(mouse);
    let events = Arc::new(Mutex::new(Vec::new()));
    let events_cb = Arc::clone(&events);

    let cfg = ClickConfiguration {
        base_interval: Duration::from_millis(10),
        is_random_offset_enabled: false,
        random_offset_ms: 0.0,
        button: MouseButton::Left,
        click_type: MouseClickType::DoubleClick,
        repeat_until_stopped: false,
        repeat_count: 3,
        fixed_position: Some(Point::new(640, 360)),
    };

    engine.start(cfg, move |ev| {
        events_cb.lock().unwrap().push(ev);
    });
    engine.wait();

    assert!(compositor.wait_for(Duration::from_secs(2), |r| {
        r.presses == 6 && r.releases == 6 && r.motions.len() == 3
    }));

    let rec = compositor.recorded.lock().unwrap();
    assert_eq!(rec.motions, vec![(640, 360, 1920, 1080); 3]);
    let left = mouse_button_evdev_code(MouseButton::Left) as u32;
    assert!(rec.buttons.iter().all(|(b, _)| *b == left));

    let evs = events.lock().unwrap();
    assert_eq!(evs.first(), Some(&EngineEvent::RunningChanged(true)));
    assert_eq!(evs.last(), Some(&EngineEvent::RunningChanged(false)));
    assert!(!evs.iter().any(|e| matches!(e, EngineEvent::Faulted(_))));
}

#[test]
fn engine_starts_and_stops_via_evdev_hotkey_with_balanced_button_events() {
    let (compositor, stream) = CompositorServer::start();
    let driver = WlrVirtualPointerDriver::connect_stream(stream)
        .unwrap()
        .with_timings(Duration::from_millis(10), Duration::from_millis(10));
    let mouse = Arc::new(WlrMouseAdapter {
        driver: Mutex::new(driver),
    });
    let engine = Arc::new(AutoClickEngine::new(mouse));

    let (mut key_tx, key_rx) = UnixStream::pair().unwrap();
    let hotkey = EvdevHotkeyDriver::new();
    let engine_cb = Arc::clone(&engine);

    hotkey
        .start_with_fds(
            vec![key_rx.into()],
            Arc::new(move || {
                if engine_cb.is_running() {
                    engine_cb.request_stop();
                } else {
                    let cfg = ClickConfiguration {
                        base_interval: Duration::from_millis(15),
                        is_random_offset_enabled: false,
                        random_offset_ms: 0.0,
                        button: MouseButton::Left,
                        click_type: MouseClickType::SingleClick,
                        repeat_until_stopped: true,
                        repeat_count: 1,
                        fixed_position: None,
                    };
                    engine_cb.start(cfg, |_| {});
                }
            }),
        )
        .unwrap();

    let f6 = parse_function_key_evdev("F6").unwrap();
    // First F6 starts the engine.
    send_key_press(&mut key_tx, f6);
    assert!(compositor.wait_for(Duration::from_secs(2), |r| r.presses >= 2));

    // Second F6 stops the engine cleanly.
    send_key_press(&mut key_tx, f6);
    let deadline = Instant::now() + Duration::from_secs(2);
    while engine.is_running() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!engine.is_running());
    engine.wait();

    assert!(compositor.wait_for(Duration::from_secs(2), |r| r.presses == r.releases));
    let rec = compositor.recorded.lock().unwrap();
    assert!(rec.presses >= 2);
    assert_eq!(rec.presses, rec.releases);

    hotkey.stop();
}
