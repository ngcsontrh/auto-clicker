#![cfg(all(target_os = "linux", feature = "wayland-wlr"))]

use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use autoclicker_core::{LocationPickerBackend, MouseButton, MouseClickType, PlatformError, Point};
use autoclicker_platform_wayland::capabilities::{
    mouse_button_evdev_code, WaylandCapabilities, EVDEV_KEY_ESC,
};
use autoclicker_platform_wayland::wlr_picker::pick_location_on_stream;
use autoclicker_platform_wayland::wlr_pointer::WlrVirtualPointerDriver;
use autoclicker_platform_wayland::WaylandLocationPicker;
use wayland_protocols::xdg::xdg_output::zv1::server::{zxdg_output_manager_v1, zxdg_output_v1};
use wayland_protocols_wlr::layer_shell::v1::server::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};
use wayland_protocols_wlr::virtual_pointer::v1::server::{
    zwlr_virtual_pointer_manager_v1, zwlr_virtual_pointer_v1,
};
use wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use wayland_server::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_server::{
    Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, New, WEnum,
};

struct TestClientData;

impl ClientData for TestClientData {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PointerEvent {
    MotionAbsolute {
        x: u32,
        y: u32,
        x_extent: u32,
        y_extent: u32,
    },
    Button {
        button: u32,
        state: u32,
    },
    Frame,
}

#[derive(Clone, Copy)]
struct OutputConfig {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Clone, Copy)]
struct ServerOptions {
    advertise_virtual_pointer: bool,
    advertise_layer_shell: bool,
    outputs: &'static [OutputConfig],
}

enum ServerCommand {
    SendPointerEnter { output_index: usize, x: f64, y: f64 },
    SendPointerMotion { x: f64, y: f64 },
    SendPointerButton { button: u32, pressed: bool },
    SendKey { key: u32, pressed: bool },
    CloseLayers,
}

struct RecordedState {
    pointer_events: Vec<PointerEvent>,
    layer_surfaces_configured: usize,
    layer_surfaces_committed: usize,
    layer_surfaces_destroyed: usize,
}

struct CompositorState {
    recorded: Arc<Mutex<RecordedState>>,
    pointers: Vec<wl_pointer::WlPointer>,
    keyboards: Vec<wl_keyboard::WlKeyboard>,
    layer_surfaces: Vec<(
        usize,
        wl_surface::WlSurface,
        zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    )>,
    outputs: Vec<(wl_output::WlOutput, OutputConfig)>,
}

impl GlobalDispatch<wl_compositor::WlCompositor, ()> for CompositorState {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<wl_compositor::WlCompositor>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for CompositorState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_compositor::WlCompositor,
        request: wl_compositor::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let wl_compositor::Request::CreateSurface { id } = request {
            data_init.init(id, ());
        }
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for CompositorState {
    fn request(
        state: &mut Self,
        _: &Client,
        surface: &wl_surface::WlSurface,
        request: wl_surface::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if matches!(request, wl_surface::Request::Commit)
            && state.layer_surfaces.iter().any(|(_, s, _)| s == surface)
        {
            state.recorded.lock().unwrap().layer_surfaces_committed += 1;
        }
    }
}

impl GlobalDispatch<wl_shm::WlShm, ()> for CompositorState {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<wl_shm::WlShm>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let shm = data_init.init(resource, ());
        shm.format(wl_shm::Format::Argb8888);
    }
}

impl Dispatch<wl_shm::WlShm, ()> for CompositorState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_shm::WlShm,
        request: wl_shm::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let wl_shm::Request::CreatePool { id, .. } = request {
            data_init.init(id, ());
        }
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for CompositorState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_shm_pool::WlShmPool,
        request: wl_shm_pool::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let wl_shm_pool::Request::CreateBuffer { id, .. } = request {
            data_init.init(id, ());
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for CompositorState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl GlobalDispatch<wl_seat::WlSeat, ()> for CompositorState {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<wl_seat::WlSeat>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let seat = data_init.init(resource, ());
        seat.capabilities(wl_seat::Capability::Pointer | wl_seat::Capability::Keyboard);
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for CompositorState {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &wl_seat::WlSeat,
        request: wl_seat::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_seat::Request::GetPointer { id } => {
                state.pointers.push(data_init.init(id, ()));
            }
            wl_seat::Request::GetKeyboard { id } => {
                state.keyboards.push(data_init.init(id, ()));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for CompositorState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_pointer::WlPointer,
        _: wl_pointer::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for CompositorState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_keyboard::WlKeyboard,
        _: wl_keyboard::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl GlobalDispatch<wl_output::WlOutput, OutputConfig> for CompositorState {
    fn bind(
        state: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<wl_output::WlOutput>,
        cfg: &OutputConfig,
        data_init: &mut DataInit<'_, Self>,
    ) {
        let output = data_init.init(resource, *cfg);
        output.geometry(
            cfg.x,
            cfg.y,
            500,
            300,
            wl_output::Subpixel::Unknown,
            "Test".to_string(),
            "Monitor".to_string(),
            wl_output::Transform::Normal,
        );
        output.mode(wl_output::Mode::Current, cfg.width, cfg.height, 60_000);
        output.done();
        state.outputs.push((output, *cfg));
    }
}

impl Dispatch<wl_output::WlOutput, OutputConfig> for CompositorState {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &wl_output::WlOutput,
        _: wl_output::Request,
        _: &OutputConfig,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl GlobalDispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for CompositorState {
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

impl Dispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for CompositorState {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &zxdg_output_manager_v1::ZxdgOutputManagerV1,
        request: zxdg_output_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let zxdg_output_manager_v1::Request::GetXdgOutput { id, output } = request {
            let xdg_out = data_init.init(id, ());
            if let Some((_, cfg)) = state.outputs.iter().find(|(o, _)| o == &output) {
                xdg_out.logical_position(cfg.x, cfg.y);
                xdg_out.logical_size(cfg.width, cfg.height);
                xdg_out.done();
            }
        }
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, ()> for CompositorState {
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
    for CompositorState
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

impl Dispatch<zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, ()>
    for CompositorState
{
    fn request(
        _: &mut Self,
        _: &Client,
        _: &zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
        request: zwlr_virtual_pointer_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            zwlr_virtual_pointer_manager_v1::Request::CreateVirtualPointer { id, .. }
            | zwlr_virtual_pointer_manager_v1::Request::CreateVirtualPointerWithOutput {
                id, ..
            } => {
                data_init.init(id, ());
            }
            _ => {}
        }
    }
}

impl Dispatch<zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1, ()> for CompositorState {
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
                rec.pointer_events.push(PointerEvent::MotionAbsolute {
                    x,
                    y,
                    x_extent,
                    y_extent,
                });
            }
            zwlr_virtual_pointer_v1::Request::Button { button, state, .. } => {
                let raw_state = match state {
                    WEnum::Value(s) => s as u32,
                    WEnum::Unknown(v) => v,
                };
                rec.pointer_events.push(PointerEvent::Button {
                    button,
                    state: raw_state,
                });
            }
            zwlr_virtual_pointer_v1::Request::Frame => {
                rec.pointer_events.push(PointerEvent::Frame);
            }
            _ => {}
        }
    }
}

impl GlobalDispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for CompositorState {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
        _: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for CompositorState {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &zwlr_layer_shell_v1::ZwlrLayerShellV1,
        request: zwlr_layer_shell_v1::Request,
        _: &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_layer_shell_v1::Request::GetLayerSurface {
            id,
            surface,
            output,
            ..
        } = request
        {
            let output_idx = output
                .as_ref()
                .and_then(|out| state.outputs.iter().position(|(o, _)| o == out))
                .unwrap_or(0);
            let layer_surface = data_init.init(id, ());
            let (width, height) = state
                .outputs
                .get(output_idx)
                .map(|(_, cfg)| (cfg.width as u32, cfg.height as u32))
                .unwrap_or((800, 600));
            layer_surface.configure(1 + state.layer_surfaces.len() as u32, width, height);
            state.recorded.lock().unwrap().layer_surfaces_configured += 1;
            state
                .layer_surfaces
                .push((output_idx, surface, layer_surface));
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for CompositorState {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        request: zwlr_layer_surface_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if matches!(request, zwlr_layer_surface_v1::Request::Destroy) {
            state.recorded.lock().unwrap().layer_surfaces_destroyed += 1;
        }
    }
}

struct MockCompositor {
    stop: Arc<AtomicBool>,
    recorded: Arc<Mutex<RecordedState>>,
    cmd_tx: mpsc::Sender<ServerCommand>,
    handle: Option<JoinHandle<()>>,
}

impl MockCompositor {
    fn start(opts: ServerOptions) -> (Self, UnixStream) {
        let (client_stream, server_stream) = UnixStream::pair().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let recorded = Arc::new(Mutex::new(RecordedState {
            pointer_events: Vec::new(),
            layer_surfaces_configured: 0,
            layer_surfaces_committed: 0,
            layer_surfaces_destroyed: 0,
        }));
        let recorded_thread = Arc::clone(&recorded);
        let (cmd_tx, cmd_rx) = mpsc::channel::<ServerCommand>();

        let handle = thread::spawn(move || {
            let mut display: Display<CompositorState> = Display::new().unwrap();
            let mut dh = display.handle();

            dh.create_global::<CompositorState, wl_compositor::WlCompositor, _>(4, ());
            dh.create_global::<CompositorState, wl_shm::WlShm, _>(1, ());
            dh.create_global::<CompositorState, wl_seat::WlSeat, _>(5, ());
            dh.create_global::<CompositorState, zxdg_output_manager_v1::ZxdgOutputManagerV1, _>(
                3,
                (),
            );
            for cfg in opts.outputs {
                dh.create_global::<CompositorState, wl_output::WlOutput, _>(4, *cfg);
            }
            if opts.advertise_virtual_pointer {
                dh.create_global::<
                    CompositorState,
                    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
                    _,
                >(2, ());
            }
            if opts.advertise_layer_shell {
                dh.create_global::<CompositorState, zwlr_layer_shell_v1::ZwlrLayerShellV1, _>(
                    4,
                    (),
                );
            }

            dh.insert_client(server_stream, Arc::new(TestClientData))
                .unwrap();

            let mut state = CompositorState {
                recorded: recorded_thread,
                pointers: Vec::new(),
                keyboards: Vec::new(),
                layer_surfaces: Vec::new(),
                outputs: Vec::new(),
            };
            let mut serial = 10u32;

            while !stop_thread.load(Ordering::SeqCst) {
                while let Ok(cmd) = cmd_rx.try_recv() {
                    serial = serial.wrapping_add(1);
                    match cmd {
                        ServerCommand::SendPointerEnter { output_index, x, y } => {
                            if let Some((_, surface, _)) = state
                                .layer_surfaces
                                .iter()
                                .find(|(idx, _, _)| *idx == output_index)
                            {
                                for ptr in &state.pointers {
                                    ptr.enter(serial, surface, x, y);
                                }
                            }
                        }
                        ServerCommand::SendPointerMotion { x, y } => {
                            for ptr in &state.pointers {
                                ptr.motion(serial, x, y);
                            }
                        }
                        ServerCommand::SendPointerButton { button, pressed } => {
                            let btn_state = if pressed {
                                wl_pointer::ButtonState::Pressed
                            } else {
                                wl_pointer::ButtonState::Released
                            };
                            for ptr in &state.pointers {
                                ptr.button(serial, serial, button, btn_state);
                            }
                        }
                        ServerCommand::SendKey { key, pressed } => {
                            let key_state = if pressed {
                                wl_keyboard::KeyState::Pressed
                            } else {
                                wl_keyboard::KeyState::Released
                            };
                            for kbd in &state.keyboards {
                                kbd.key(serial, serial, key, key_state);
                            }
                        }
                        ServerCommand::CloseLayers => {
                            for (_, _, layer_surface) in &state.layer_surfaces {
                                layer_surface.closed();
                            }
                        }
                    }
                }
                let _ = display.dispatch_clients(&mut state);
                let _ = display.flush_clients();
                thread::sleep(Duration::from_millis(5));
            }
        });

        (
            Self {
                stop,
                recorded,
                cmd_tx,
                handle: Some(handle),
            },
            client_stream,
        )
    }

    fn wait_for(&self, timeout: Duration, mut pred: impl FnMut(&RecordedState) -> bool) -> bool {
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

impl Drop for MockCompositor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

const SINGLE_OUTPUT: &[OutputConfig] = &[OutputConfig {
    x: 0,
    y: 0,
    width: 1920,
    height: 1080,
}];

const DUAL_OUTPUTS: &[OutputConfig] = &[
    OutputConfig {
        x: -1920,
        y: 0,
        width: 1920,
        height: 1080,
    },
    OutputConfig {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    },
];

#[test]
fn virtual_pointer_single_clicks_left_right_middle_at_current_position() {
    let (compositor, stream) = MockCompositor::start(ServerOptions {
        advertise_virtual_pointer: true,
        advertise_layer_shell: false,
        outputs: SINGLE_OUTPUT,
    });

    let mut driver = WlrVirtualPointerDriver::connect_stream(stream)
        .unwrap()
        .with_timings(Duration::ZERO, Duration::ZERO);
    let cancel = AtomicBool::new(false);

    driver
        .click(
            MouseButton::Left,
            MouseClickType::SingleClick,
            None,
            &cancel,
        )
        .unwrap();
    driver
        .click(
            MouseButton::Right,
            MouseClickType::SingleClick,
            None,
            &cancel,
        )
        .unwrap();
    driver
        .click(
            MouseButton::Middle,
            MouseClickType::SingleClick,
            None,
            &cancel,
        )
        .unwrap();

    assert!(compositor.wait_for(Duration::from_secs(2), |r| r.pointer_events.len() == 12));

    let left = mouse_button_evdev_code(MouseButton::Left) as u32;
    let right = mouse_button_evdev_code(MouseButton::Right) as u32;
    let middle = mouse_button_evdev_code(MouseButton::Middle) as u32;

    assert_eq!(
        compositor.recorded.lock().unwrap().pointer_events,
        vec![
            PointerEvent::Button {
                button: left,
                state: 1
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: left,
                state: 0
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: right,
                state: 1
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: right,
                state: 0
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: middle,
                state: 1
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: middle,
                state: 0
            },
            PointerEvent::Frame,
        ]
    );
}

#[test]
fn virtual_pointer_double_click_with_negative_origin_multi_monitor_bounds() {
    let (compositor, stream) = MockCompositor::start(ServerOptions {
        advertise_virtual_pointer: true,
        advertise_layer_shell: false,
        outputs: DUAL_OUTPUTS,
    });

    let mut driver = WlrVirtualPointerDriver::connect_stream(stream)
        .unwrap()
        .with_timings(Duration::ZERO, Duration::ZERO);
    assert_eq!(driver.screen_bounds().unwrap().x, -1920);
    assert_eq!(driver.screen_bounds().unwrap().width, 3840);

    let cancel = AtomicBool::new(false);
    driver
        .click(
            MouseButton::Left,
            MouseClickType::DoubleClick,
            Some(Point::new(-500, 300)),
            &cancel,
        )
        .unwrap();

    assert!(compositor.wait_for(Duration::from_secs(2), |r| r.pointer_events.len() == 10));

    let left = mouse_button_evdev_code(MouseButton::Left) as u32;
    assert_eq!(
        compositor.recorded.lock().unwrap().pointer_events,
        vec![
            PointerEvent::MotionAbsolute {
                x: 1420,
                y: 300,
                x_extent: 3840,
                y_extent: 1080,
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: left,
                state: 1
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: left,
                state: 0
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: left,
                state: 1
            },
            PointerEvent::Frame,
            PointerEvent::Button {
                button: left,
                state: 0
            },
            PointerEvent::Frame,
        ]
    );
}

#[test]
fn virtual_pointer_pre_cancelled_click_emits_no_events() {
    let (compositor, stream) = MockCompositor::start(ServerOptions {
        advertise_virtual_pointer: true,
        advertise_layer_shell: false,
        outputs: SINGLE_OUTPUT,
    });

    let mut driver = WlrVirtualPointerDriver::connect_stream(stream).unwrap();
    let cancel = AtomicBool::new(true);
    assert_eq!(
        driver.click(
            MouseButton::Left,
            MouseClickType::SingleClick,
            None,
            &cancel
        ),
        Err(PlatformError::Cancelled)
    );
    thread::sleep(Duration::from_millis(40));
    assert!(compositor
        .recorded
        .lock()
        .unwrap()
        .pointer_events
        .is_empty());
}

#[test]
fn virtual_pointer_missing_global_returns_unsupported() {
    let (_compositor, stream) = MockCompositor::start(ServerOptions {
        advertise_virtual_pointer: false,
        advertise_layer_shell: false,
        outputs: SINGLE_OUTPUT,
    });

    let err = match WlrVirtualPointerDriver::connect_stream(stream) {
        Ok(_) => panic!("expected Unsupported error when virtual pointer manager is absent"),
        Err(err) => err,
    };
    assert!(matches!(err, PlatformError::Unsupported(_)));
}

#[test]
fn layer_shell_picker_returns_global_multi_monitor_coordinates() {
    let (compositor, stream) = MockCompositor::start(ServerOptions {
        advertise_virtual_pointer: false,
        advertise_layer_shell: true,
        outputs: DUAL_OUTPUTS,
    });

    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel);
    let picker_thread = thread::spawn(move || pick_location_on_stream(stream, cancel_worker));

    assert!(compositor.wait_for(Duration::from_secs(2), |r| {
        r.layer_surfaces_configured == 2 && r.layer_surfaces_committed >= 2
    }));

    let left = mouse_button_evdev_code(MouseButton::Left) as u32;
    compositor
        .cmd_tx
        .send(ServerCommand::SendPointerEnter {
            output_index: 0,
            x: 120.4,
            y: 250.6,
        })
        .unwrap();
    compositor
        .cmd_tx
        .send(ServerCommand::SendPointerMotion { x: 140.2, y: 260.8 })
        .unwrap();
    compositor
        .cmd_tx
        .send(ServerCommand::SendPointerButton {
            button: left,
            pressed: true,
        })
        .unwrap();
    compositor
        .cmd_tx
        .send(ServerCommand::SendPointerButton {
            button: left,
            pressed: false,
        })
        .unwrap();

    let picked = picker_thread.join().unwrap().unwrap();
    assert_eq!(picked, Point::new(-1920 + 140, 261));
    assert!(compositor.wait_for(Duration::from_secs(2), |r| r.layer_surfaces_destroyed == 2));
}

#[test]
fn layer_shell_picker_cancels_on_escape_key() {
    let (compositor, stream) = MockCompositor::start(ServerOptions {
        advertise_virtual_pointer: false,
        advertise_layer_shell: true,
        outputs: SINGLE_OUTPUT,
    });

    let cancel = Arc::new(AtomicBool::new(false));
    let picker_thread = thread::spawn(move || pick_location_on_stream(stream, cancel));

    assert!(compositor.wait_for(Duration::from_secs(2), |r| {
        r.layer_surfaces_configured == 1 && r.layer_surfaces_committed >= 1
    }));

    compositor
        .cmd_tx
        .send(ServerCommand::SendKey {
            key: EVDEV_KEY_ESC as u32,
            pressed: true,
        })
        .unwrap();

    assert_eq!(picker_thread.join().unwrap(), Err(PlatformError::Cancelled));
}

#[test]
fn layer_shell_picker_cancels_via_atomic_flag() {
    let (compositor, stream) = MockCompositor::start(ServerOptions {
        advertise_virtual_pointer: false,
        advertise_layer_shell: true,
        outputs: SINGLE_OUTPUT,
    });

    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel);
    let picker_thread = thread::spawn(move || pick_location_on_stream(stream, cancel_worker));

    assert!(compositor.wait_for(Duration::from_secs(2), |r| {
        r.layer_surfaces_configured == 1
    }));

    cancel.store(true, Ordering::SeqCst);
    assert_eq!(picker_thread.join().unwrap(), Err(PlatformError::Cancelled));
    let _ = compositor.cmd_tx.send(ServerCommand::CloseLayers);
}

#[test]
fn layer_shell_picker_missing_global_returns_unsupported() {
    let (_compositor, stream) = MockCompositor::start(ServerOptions {
        advertise_virtual_pointer: false,
        advertise_layer_shell: false,
        outputs: SINGLE_OUTPUT,
    });

    let cancel = Arc::new(AtomicBool::new(false));
    let err = pick_location_on_stream(stream, cancel).unwrap_err();
    assert!(matches!(err, PlatformError::Unsupported(_)));
}

#[test]
fn location_picker_concurrent_call_returns_picker_busy() {
    let picker = Arc::new(WaylandLocationPicker::new(WaylandCapabilities::detect()));
    let entered = Arc::new(AtomicBool::new(false));
    let release = Arc::new(AtomicBool::new(false));

    let picker_bg = Arc::clone(&picker);
    let entered_bg = Arc::clone(&entered);
    let release_bg = Arc::clone(&release);
    let cancel_bg = Arc::new(AtomicBool::new(false));

    let handle = thread::spawn(move || {
        picker_bg.pick_with(cancel_bg, |_| {
            entered_bg.store(true, Ordering::SeqCst);
            while !release_bg.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(5));
            }
            Ok(Point::new(10, 20))
        })
    });

    let deadline = Instant::now() + Duration::from_secs(2);
    while !entered.load(Ordering::SeqCst) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(entered.load(Ordering::SeqCst));

    let second = picker.pick_with(Arc::new(AtomicBool::new(false)), |_| Ok(Point::new(1, 2)));
    assert_eq!(second, Err(PlatformError::PickerBusy));

    release.store(true, Ordering::SeqCst);
    assert_eq!(handle.join().unwrap(), Ok(Point::new(10, 20)));

    // Calling again after first picker finishes must succeed.
    assert_eq!(
        picker.pick_with(Arc::new(AtomicBool::new(false)), |_| Ok(Point::new(5, 6))),
        Ok(Point::new(5, 6))
    );
    // Ensure trait method check also handles pre-cancelled cleanly.
    let pre = Arc::new(AtomicBool::new(true));
    assert_eq!(picker.pick_location(pre), Err(PlatformError::Cancelled));
}
