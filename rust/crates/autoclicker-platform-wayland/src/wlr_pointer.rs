//! wlroots virtual pointer injection driver (`zwlr_virtual_pointer_manager_v1`).

use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use autoclicker_core::{MouseButton, MouseClickType, PlatformError, Point};
use wayland_client::protocol::{wl_output, wl_pointer, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1, zwlr_virtual_pointer_v1,
};

use crate::capabilities::{
    mouse_button_evdev_code, ScreenBounds, DEFAULT_BUTTON_HOLD_MS, DEFAULT_DOUBLE_CLICK_GAP_MS,
};

#[derive(Default)]
struct OutputInfo {
    wl_x: i32,
    wl_y: i32,
    wl_width: i32,
    wl_height: i32,
    logical_pos: Option<(i32, i32)>,
    logical_size: Option<(i32, i32)>,
}

impl OutputInfo {
    fn to_bounds(&self) -> Option<ScreenBounds> {
        let (x, y) = self.logical_pos.unwrap_or((self.wl_x, self.wl_y));
        let (width, height) = self.logical_size.unwrap_or((self.wl_width, self.wl_height));
        if width > 0 && height > 0 {
            Some(ScreenBounds::new(x, y, width, height))
        } else {
            None
        }
    }
}

#[derive(Default)]
struct DiscoveryState {
    virtual_pointer_mgr: Option<zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1>,
    xdg_output_mgr: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
    seat: Option<wl_seat::WlSeat>,
    outputs: Vec<(wl_output::WlOutput, OutputInfo)>,
    xdg_outputs: Vec<zxdg_output_v1::ZxdgOutputV1>,
}

impl DiscoveryState {
    fn compute_screen_bounds(&self) -> Option<ScreenBounds> {
        let mut combined: Option<ScreenBounds> = None;
        for (_, info) in &self.outputs {
            if let Some(bounds) = info.to_bounds() {
                combined = Some(match combined {
                    Some(existing) => existing.union(bounds),
                    None => bounds,
                });
            }
        }
        combined
    }

    fn output_index_by_id(&self, id: &wayland_client::backend::ObjectId) -> Option<usize> {
        self.outputs
            .iter()
            .position(|(output, _)| output.id() == *id)
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for DiscoveryState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "zwlr_virtual_pointer_manager_v1" if state.virtual_pointer_mgr.is_none() => {
                    let mgr = registry
                        .bind::<zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, _, _>(
                            name,
                            version.min(2),
                            qh,
                            (),
                        );
                    state.virtual_pointer_mgr = Some(mgr);
                }
                "zxdg_output_manager_v1" if state.xdg_output_mgr.is_none() => {
                    let mgr = registry.bind::<zxdg_output_manager_v1::ZxdgOutputManagerV1, _, _>(
                        name,
                        version.min(3),
                        qh,
                        (),
                    );
                    state.xdg_output_mgr = Some(mgr);
                }
                "wl_seat" if state.seat.is_none() => {
                    let seat = registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(1), qh, ());
                    state.seat = Some(seat);
                }
                "wl_output" => {
                    let output =
                        registry.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ());
                    state.outputs.push((output, OutputInfo::default()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for DiscoveryState {
    fn event(
        state: &mut Self,
        proxy: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(idx) = state.output_index_by_id(&proxy.id()) else {
            return;
        };
        let info = &mut state.outputs[idx].1;
        match event {
            wl_output::Event::Geometry { x, y, .. } => {
                info.wl_x = x;
                info.wl_y = y;
            }
            wl_output::Event::Mode {
                flags,
                width,
                height,
                ..
            } => {
                let is_current = match flags {
                    WEnum::Value(mode) => mode.contains(wl_output::Mode::Current),
                    WEnum::Unknown(_) => false,
                };
                if is_current || (info.wl_width == 0 && info.wl_height == 0) {
                    info.wl_width = width;
                    info.wl_height = height;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, usize> for DiscoveryState {
    fn event(
        state: &mut Self,
        _: &zxdg_output_v1::ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        output_idx: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some((_, info)) = state.outputs.get_mut(*output_idx) else {
            return;
        };
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => {
                info.logical_pos = Some((x, y));
            }
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                info.logical_size = Some((width, height));
            }
            _ => {}
        }
    }
}

impl Dispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for DiscoveryState {
    fn event(
        _: &mut Self,
        _: &zxdg_output_manager_v1::ZxdgOutputManagerV1,
        _: zxdg_output_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for DiscoveryState {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1, ()> for DiscoveryState {
    fn event(
        _: &mut Self,
        _: &zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
        _: zwlr_virtual_pointer_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1, ()> for DiscoveryState {
    fn event(
        _: &mut Self,
        _: &zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
        _: zwlr_virtual_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

pub struct WlrVirtualPointerDriver {
    conn: Connection,
    event_queue: EventQueue<DiscoveryState>,
    state: DiscoveryState,
    manager: zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    pointer: zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
    screen_bounds: Option<ScreenBounds>,
    started_at: Instant,
    button_hold: Duration,
    double_click_gap: Duration,
}

pub(crate) fn connect_wayland_display() -> Result<Connection, PlatformError> {
    let socket_name = std::env::var_os("WAYLAND_DISPLAY")
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .ok_or_else(|| PlatformError::Unsupported("WAYLAND_DISPLAY is not set".to_string()))?;

    let socket_path = if socket_name.is_absolute() {
        socket_name
    } else {
        let mut runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
            .ok_or_else(|| PlatformError::Unsupported("XDG_RUNTIME_DIR is not set".to_string()))?;
        if !runtime_dir.is_absolute() {
            return Err(PlatformError::Unsupported(
                "XDG_RUNTIME_DIR is not an absolute path".to_string(),
            ));
        }
        runtime_dir.push(socket_name);
        runtime_dir
    };

    let stream = UnixStream::connect(&socket_path).map_err(|e| {
        PlatformError::Unsupported(format!(
            "Failed to connect to Wayland socket '{}': {e}",
            socket_path.display()
        ))
    })?;
    Connection::from_socket(stream)
        .map_err(|e| PlatformError::Os(format!("Wayland connection setup failed: {e}")))
}

impl WlrVirtualPointerDriver {
    pub fn connect_env() -> Result<Self, PlatformError> {
        let conn = connect_wayland_display()?;
        Self::from_connection(conn)
    }

    pub fn connect_stream(stream: UnixStream) -> Result<Self, PlatformError> {
        let conn = Connection::from_socket(stream)
            .map_err(|e| PlatformError::Os(format!("Wayland socket setup failed: {e}")))?;
        Self::from_connection(conn)
    }

    pub fn with_timings(mut self, button_hold: Duration, double_click_gap: Duration) -> Self {
        self.button_hold = button_hold;
        self.double_click_gap = double_click_gap;
        self
    }

    pub fn screen_bounds(&self) -> Option<ScreenBounds> {
        self.screen_bounds
    }

    fn from_connection(conn: Connection) -> Result<Self, PlatformError> {
        let mut event_queue = conn.new_event_queue::<DiscoveryState>();
        let qh = event_queue.handle();
        let mut state = DiscoveryState::default();

        let _registry = conn.display().get_registry(&qh, ());
        event_queue
            .roundtrip(&mut state)
            .map_err(|e| PlatformError::Os(format!("Wayland registry roundtrip failed: {e}")))?;

        let manager = state.virtual_pointer_mgr.clone().ok_or_else(|| {
            PlatformError::Unsupported(
                "Compositor does not advertise zwlr_virtual_pointer_manager_v1".to_string(),
            )
        })?;

        if let Some(xdg_mgr) = &state.xdg_output_mgr {
            for (idx, (output, _)) in state.outputs.iter().enumerate() {
                let xdg_out = xdg_mgr.get_xdg_output(output, &qh, idx);
                state.xdg_outputs.push(xdg_out);
            }
        }

        if !state.outputs.is_empty() {
            event_queue
                .roundtrip(&mut state)
                .map_err(|e| PlatformError::Os(format!("Wayland output roundtrip failed: {e}")))?;
        }

        let screen_bounds = state.compute_screen_bounds();
        let pointer = manager.create_virtual_pointer(state.seat.as_ref(), &qh, ());
        conn.flush()
            .map_err(|e| PlatformError::Os(format!("Failed to flush virtual pointer: {e}")))?;

        Ok(Self {
            conn,
            event_queue,
            state,
            manager,
            pointer,
            screen_bounds,
            started_at: Instant::now(),
            button_hold: Duration::from_millis(DEFAULT_BUTTON_HOLD_MS),
            double_click_gap: Duration::from_millis(DEFAULT_DOUBLE_CLICK_GAP_MS),
        })
    }

    fn timestamp_ms(&self) -> u32 {
        self.started_at.elapsed().as_millis() as u32
    }

    fn flush_and_check(&mut self) -> Result<(), PlatformError> {
        self.conn
            .flush()
            .map_err(|e| PlatformError::Os(format!("Wayland flush failed: {e}")))?;
        let _ = self.event_queue.dispatch_pending(&mut self.state);
        if let Some(err) = self.conn.protocol_error() {
            return Err(PlatformError::Os(format!(
                "Wayland protocol error {}: {}",
                err.code, err.message
            )));
        }
        Ok(())
    }

    pub fn click(
        &mut self,
        button: MouseButton,
        click_type: MouseClickType,
        position: Option<Point>,
        cancel: &AtomicBool,
    ) -> Result<(), PlatformError> {
        if cancel.load(Ordering::SeqCst) {
            return Err(PlatformError::Cancelled);
        }

        if let Some(target) = position {
            let bounds = self.screen_bounds.ok_or_else(|| {
                PlatformError::Os(
                    "Wayland compositor advertised no outputs for absolute pointer positioning"
                        .to_string(),
                )
            })?;
            let (x, y, x_extent, y_extent) = bounds.relative_u32(target);
            self.pointer
                .motion_absolute(self.timestamp_ms(), x, y, x_extent, y_extent);
            self.pointer.frame();
            self.flush_and_check()?;
        }

        let button_code = mouse_button_evdev_code(button) as u32;
        let click_count = click_type.click_count();

        for idx in 0..click_count {
            if cancel.load(Ordering::SeqCst) {
                return Err(PlatformError::Cancelled);
            }

            self.pointer.button(
                self.timestamp_ms(),
                button_code,
                wl_pointer::ButtonState::Pressed,
            );
            self.pointer.frame();
            self.flush_and_check()?;

            if !self.button_hold.is_zero() {
                thread::sleep(self.button_hold);
            }

            // Always release even if cancelled mid-hold so the button is never stuck down.
            self.pointer.button(
                self.timestamp_ms(),
                button_code,
                wl_pointer::ButtonState::Released,
            );
            self.pointer.frame();
            self.flush_and_check()?;

            if idx + 1 < click_count {
                if cancel.load(Ordering::SeqCst) {
                    return Err(PlatformError::Cancelled);
                }
                if !self.double_click_gap.is_zero() {
                    thread::sleep(self.double_click_gap);
                }
            }
        }

        Ok(())
    }
}

impl Drop for WlrVirtualPointerDriver {
    fn drop(&mut self) {
        self.pointer.destroy();
        self.manager.destroy();
        for xdg_out in self.state.xdg_outputs.drain(..) {
            xdg_out.destroy();
        }
        if let Some(xdg_mgr) = self.state.xdg_output_mgr.take() {
            xdg_mgr.destroy();
        }
        let _ = self.conn.flush();
    }
}

/// Connects to the current Wayland display briefly to query union logical screen bounds.
pub fn query_wayland_screen_bounds() -> Option<ScreenBounds> {
    let conn = connect_wayland_display().ok()?;
    let mut event_queue = conn.new_event_queue::<DiscoveryState>();
    let qh = event_queue.handle();
    let mut state = DiscoveryState::default();

    let _registry = conn.display().get_registry(&qh, ());
    event_queue.roundtrip(&mut state).ok()?;

    if let Some(xdg_mgr) = &state.xdg_output_mgr {
        for (idx, (output, _)) in state.outputs.iter().enumerate() {
            let xdg_out = xdg_mgr.get_xdg_output(output, &qh, idx);
            state.xdg_outputs.push(xdg_out);
        }
    }

    if !state.outputs.is_empty() {
        event_queue.roundtrip(&mut state).ok()?;
    }

    let bounds = state.compute_screen_bounds();
    for xdg_out in state.xdg_outputs.drain(..) {
        xdg_out.destroy();
    }
    if let Some(xdg_mgr) = state.xdg_output_mgr.take() {
        xdg_mgr.destroy();
    }
    if let Some(mgr) = state.virtual_pointer_mgr.take() {
        mgr.destroy();
    }
    let _ = conn.flush();
    bounds
}
