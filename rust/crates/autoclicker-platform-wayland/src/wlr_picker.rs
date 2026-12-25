//! Fullscreen transparent `wlr-layer-shell` overlay location picker.

use std::ffi::CString;
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use autoclicker_core::{MouseButton, PlatformError, Point};
use wayland_client::backend::ObjectId;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::capabilities::{mouse_button_evdev_code, EVDEV_KEY_ESC};

const OVERLAY_TINT_ARGB: u32 = 0x1400_0000;
const BTN_LEFT: u32 = mouse_button_evdev_code(MouseButton::Left) as u32;

#[derive(Default)]
struct OutputEntry {
    output: Option<wl_output::WlOutput>,
    wl_x: i32,
    wl_y: i32,
    logical_pos: Option<(i32, i32)>,
}

impl OutputEntry {
    fn origin(&self) -> Point {
        let (x, y) = self.logical_pos.unwrap_or((self.wl_x, self.wl_y));
        Point::new(x, y)
    }
}

struct OverlaySurface {
    surface: wl_surface::WlSurface,
    layer_surface: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    origin: Point,
    pool: Option<wl_shm_pool::WlShmPool>,
    buffer: Option<wl_buffer::WlBuffer>,
}

struct PickerState {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    seat: Option<wl_seat::WlSeat>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    xdg_output_mgr: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
    outputs: Vec<OutputEntry>,
    xdg_outputs: Vec<zxdg_output_v1::ZxdgOutputV1>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    overlays: Vec<OverlaySurface>,
    active_origin: Point,
    cursor_surface_x: f64,
    cursor_surface_y: f64,
    left_pressed: bool,
    outcome: Option<Result<Point, PlatformError>>,
}

impl Default for PickerState {
    fn default() -> Self {
        Self {
            compositor: None,
            shm: None,
            seat: None,
            layer_shell: None,
            xdg_output_mgr: None,
            outputs: Vec::new(),
            xdg_outputs: Vec::new(),
            pointer: None,
            keyboard: None,
            overlays: Vec::new(),
            active_origin: Point::new(0, 0),
            cursor_surface_x: 0.0,
            cursor_surface_y: 0.0,
            left_pressed: false,
            outcome: None,
        }
    }
}

impl PickerState {
    fn output_index_by_id(&self, id: &ObjectId) -> Option<usize> {
        self.outputs
            .iter()
            .position(|entry| entry.output.as_ref().is_some_and(|o| o.id() == *id))
    }

    fn overlay_index_by_surface(&self, id: &ObjectId) -> Option<usize> {
        self.overlays.iter().position(|ov| ov.surface.id() == *id)
    }

    fn attach_overlay_buffer(
        &mut self,
        overlay_idx: usize,
        width: u32,
        height: u32,
        qh: &QueueHandle<Self>,
    ) -> Result<(), PlatformError> {
        let Some(shm) = self.shm.clone() else {
            return Err(PlatformError::Unsupported(
                "Compositor does not advertise wl_shm".to_string(),
            ));
        };
        let Some(overlay) = self.overlays.get_mut(overlay_idx) else {
            return Ok(());
        };

        let w = width.max(1) as i32;
        let h = height.max(1) as i32;
        let stride = w.checked_mul(4).ok_or_else(|| {
            PlatformError::Os("Overlay surface buffer stride overflow".to_string())
        })?;
        let byte_len = (stride as usize)
            .checked_mul(h as usize)
            .ok_or_else(|| PlatformError::Os("Overlay surface buffer size overflow".to_string()))?;

        let mut file = create_shm_file(byte_len)?;
        fill_tint_argb(&mut file, byte_len, OVERLAY_TINT_ARGB)?;

        if let Some(old_buf) = overlay.buffer.take() {
            old_buf.destroy();
        }
        if let Some(old_pool) = overlay.pool.take() {
            old_pool.destroy();
        }

        let pool = shm.create_pool(file.as_fd(), byte_len as i32, qh, ());
        let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Argb8888, qh, ());
        overlay.surface.attach(Some(&buffer), 0, 0);
        overlay.surface.damage(0, 0, w, h);
        overlay.surface.commit();
        overlay.pool = Some(pool);
        overlay.buffer = Some(buffer);
        Ok(())
    }

    fn cleanup(&mut self) {
        for mut ov in self.overlays.drain(..) {
            if let Some(buf) = ov.buffer.take() {
                buf.destroy();
            }
            if let Some(pool) = ov.pool.take() {
                pool.destroy();
            }
            ov.layer_surface.destroy();
            ov.surface.destroy();
        }
        if let Some(ptr) = self.pointer.take() {
            ptr.release();
        }
        if let Some(kbd) = self.keyboard.take() {
            kbd.release();
        }
        for xdg_out in self.xdg_outputs.drain(..) {
            xdg_out.destroy();
        }
        if let Some(xdg_mgr) = self.xdg_output_mgr.take() {
            xdg_mgr.destroy();
        }
        if let Some(shell) = self.layer_shell.take() {
            shell.destroy();
        }
    }
}

fn create_shm_file(size: usize) -> Result<File, PlatformError> {
    let name = CString::new("autoclicker-picker-shm")
        .map_err(|e| PlatformError::Os(format!("Invalid shm name: {e}")))?;
    // SAFETY: `name` is a valid NUL-terminated C string.
    let raw_fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
    let file = if raw_fd >= 0 {
        // SAFETY: `raw_fd` was freshly returned by `memfd_create` and owned solely here.
        unsafe { File::from_raw_fd(OwnedFd::from_raw_fd(raw_fd).into_raw_fd()) }
    } else {
        let template = format!(
            "/tmp/autoclicker-shm-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&template)
            .map_err(|e| PlatformError::Os(format!("Failed to create shm backing file: {e}")))?;
        let _ = std::fs::remove_file(&template);
        f
    };

    file.set_len(size as u64)
        .map_err(|e| PlatformError::Os(format!("Failed to size shm buffer: {e}")))?;
    Ok(file)
}

fn fill_tint_argb(file: &mut File, byte_len: usize, argb: u32) -> Result<(), PlatformError> {
    let pixel = argb.to_ne_bytes();
    let chunk_pixels = 4096;
    let mut chunk = Vec::with_capacity(chunk_pixels * 4);
    for _ in 0..chunk_pixels {
        chunk.extend_from_slice(&pixel);
    }

    let mut remaining = byte_len;
    while remaining > 0 {
        let to_write = remaining.min(chunk.len());
        file.write_all(&chunk[..to_write])
            .map_err(|e| PlatformError::Os(format!("Failed to write shm buffer: {e}")))?;
        remaining -= to_write;
    }
    file.flush()
        .map_err(|e| PlatformError::Os(format!("Failed to flush shm buffer: {e}")))?;
    Ok(())
}

impl Dispatch<wl_registry::WlRegistry, ()> for PickerState {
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
                "wl_compositor" if state.compositor.is_none() => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ));
                }
                "wl_shm" if state.shm.is_none() => {
                    state.shm =
                        Some(registry.bind::<wl_shm::WlShm, _, _>(name, version.min(1), qh, ()));
                }
                "wl_seat" if state.seat.is_none() => {
                    state.seat =
                        Some(registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(5), qh, ()));
                }
                "zwlr_layer_shell_v1" if state.layer_shell.is_none() => {
                    state.layer_shell = Some(
                        registry.bind::<zwlr_layer_shell_v1::ZwlrLayerShellV1, _, _>(
                            name,
                            version.min(4),
                            qh,
                            (),
                        ),
                    );
                }
                "zxdg_output_manager_v1" if state.xdg_output_mgr.is_none() => {
                    state.xdg_output_mgr = Some(
                        registry.bind::<zxdg_output_manager_v1::ZxdgOutputManagerV1, _, _>(
                            name,
                            version.min(3),
                            qh,
                            (),
                        ),
                    );
                }
                "wl_output" => {
                    let output =
                        registry.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ());
                    state.outputs.push(OutputEntry {
                        output: Some(output),
                        ..Default::default()
                    });
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for PickerState {
    fn event(
        state: &mut Self,
        proxy: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Geometry { x, y, .. } = event {
            if let Some(idx) = state.output_index_by_id(&proxy.id()) {
                state.outputs[idx].wl_x = x;
                state.outputs[idx].wl_y = y;
            }
        }
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, usize> for PickerState {
    fn event(
        state: &mut Self,
        _: &zxdg_output_v1::ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        output_idx: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_output_v1::Event::LogicalPosition { x, y } = event {
            if let Some(entry) = state.outputs.get_mut(*output_idx) {
                entry.logical_pos = Some((x, y));
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for PickerState {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(qh, ()));
            }
            if caps.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for PickerState {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                if let Some(idx) = state.overlay_index_by_surface(&surface.id()) {
                    state.active_origin = state.overlays[idx].origin;
                }
                state.cursor_surface_x = surface_x;
                state.cursor_surface_y = surface_y;
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.cursor_surface_x = surface_x;
                state.cursor_surface_y = surface_y;
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(btn_state),
                ..
            } if button == BTN_LEFT => match btn_state {
                wl_pointer::ButtonState::Pressed => {
                    state.left_pressed = true;
                }
                wl_pointer::ButtonState::Released if state.left_pressed => {
                    state.left_pressed = false;
                    let x = state.active_origin.x + state.cursor_surface_x.round() as i32;
                    let y = state.active_origin.y + state.cursor_surface_y.round() as i32;
                    state.outcome = Some(Ok(Point::new(x, y)));
                }
                _ => {}
            },
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for PickerState {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key {
            key,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } = event
        {
            if key == EVDEV_KEY_ESC as u32 {
                state.outcome = Some(Err(PlatformError::Cancelled));
            }
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, usize> for PickerState {
    fn event(
        state: &mut Self,
        layer_surface: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        overlay_idx: &usize,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                layer_surface.ack_configure(serial);
                if let Err(err) = state.attach_overlay_buffer(*overlay_idx, width, height, qh) {
                    state.outcome = Some(Err(err));
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.outcome = Some(Err(PlatformError::Cancelled));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for PickerState {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for PickerState {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm::WlShm, ()> for PickerState {
    fn event(
        _: &mut Self,
        _: &wl_shm::WlShm,
        _: wl_shm::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for PickerState {
    fn event(
        _: &mut Self,
        _: &wl_shm_pool::WlShmPool,
        _: wl_shm_pool::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for PickerState {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for PickerState {
    fn event(
        _: &mut Self,
        _: &zwlr_layer_shell_v1::ZwlrLayerShellV1,
        _: zwlr_layer_shell_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for PickerState {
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

pub fn pick_location_env(cancel: Arc<AtomicBool>) -> Result<Point, PlatformError> {
    if cancel.load(Ordering::SeqCst) {
        return Err(PlatformError::Cancelled);
    }
    let conn = crate::wlr_pointer::connect_wayland_display()?;
    pick_location_on_connection(conn, cancel)
}

pub fn pick_location_on_stream(
    stream: UnixStream,
    cancel: Arc<AtomicBool>,
) -> Result<Point, PlatformError> {
    if cancel.load(Ordering::SeqCst) {
        return Err(PlatformError::Cancelled);
    }
    let conn = Connection::from_socket(stream)
        .map_err(|e| PlatformError::Os(format!("Wayland socket setup failed: {e}")))?;
    pick_location_on_connection(conn, cancel)
}

fn pick_location_on_connection(
    conn: Connection,
    cancel: Arc<AtomicBool>,
) -> Result<Point, PlatformError> {
    let mut event_queue = conn.new_event_queue::<PickerState>();
    let qh = event_queue.handle();
    let mut state = PickerState::default();

    let _registry = conn.display().get_registry(&qh, ());
    event_queue
        .roundtrip(&mut state)
        .map_err(|e| PlatformError::Os(format!("Wayland registry roundtrip failed: {e}")))?;

    let (Some(compositor), Some(_shm), Some(_seat), Some(layer_shell)) = (
        state.compositor.clone(),
        state.shm.clone(),
        state.seat.clone(),
        state.layer_shell.clone(),
    ) else {
        state.cleanup();
        let _ = conn.flush();
        return Err(PlatformError::Unsupported(
            "Compositor does not advertise required layer-shell picker globals (wl_compositor, wl_shm, wl_seat, zwlr_layer_shell_v1)".to_string(),
        ));
    };

    if let Some(xdg_mgr) = &state.xdg_output_mgr {
        for (idx, entry) in state.outputs.iter().enumerate() {
            if let Some(output) = &entry.output {
                state
                    .xdg_outputs
                    .push(xdg_mgr.get_xdg_output(output, &qh, idx));
            }
        }
    }

    // Collect seat capabilities and output geometry/logical positions.
    event_queue
        .roundtrip(&mut state)
        .map_err(|e| PlatformError::Os(format!("Wayland setup roundtrip failed: {e}")))?;

    let targets: Vec<(Option<wl_output::WlOutput>, Point)> = if state.outputs.is_empty() {
        vec![(None, Point::new(0, 0))]
    } else {
        state
            .outputs
            .iter()
            .map(|entry| (entry.output.clone(), entry.origin()))
            .collect()
    };

    for (idx, (output, origin)) in targets.into_iter().enumerate() {
        let surface = compositor.create_surface(&qh, ());
        let layer_surface = layer_shell.get_layer_surface(
            &surface,
            output.as_ref(),
            zwlr_layer_shell_v1::Layer::Overlay,
            "autoclicker-picker".to_string(),
            &qh,
            idx,
        );
        layer_surface.set_anchor(
            zwlr_layer_surface_v1::Anchor::Top
                | zwlr_layer_surface_v1::Anchor::Bottom
                | zwlr_layer_surface_v1::Anchor::Left
                | zwlr_layer_surface_v1::Anchor::Right,
        );
        layer_surface.set_exclusive_zone(-1);
        layer_surface
            .set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive);
        surface.commit();

        state.overlays.push(OverlaySurface {
            surface,
            layer_surface,
            origin,
            pool: None,
            buffer: None,
        });
    }

    conn.flush()
        .map_err(|e| PlatformError::Os(format!("Failed to flush overlay surfaces: {e}")))?;

    let result = loop {
        if cancel.load(Ordering::SeqCst) {
            break Err(PlatformError::Cancelled);
        }

        if let Some(outcome) = state.outcome.take() {
            break outcome;
        }

        if let Err(err) = event_queue.dispatch_pending(&mut state) {
            break Err(PlatformError::Os(format!("Wayland dispatch failed: {err}")));
        }

        if let Some(outcome) = state.outcome.take() {
            break outcome;
        }

        if let Err(err) = conn.flush() {
            break Err(PlatformError::Os(format!("Wayland flush failed: {err}")));
        }

        if let Some(guard) = conn.prepare_read() {
            let mut pfd = libc::pollfd {
                fd: guard.connection_fd().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: `pfd` points to a valid single `pollfd` struct with a live fd.
            let poll_res = unsafe { libc::poll(&mut pfd, 1, 20) };
            if poll_res > 0 {
                if pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0
                    && pfd.revents & libc::POLLIN == 0
                {
                    drop(guard);
                    break Err(PlatformError::Os(
                        "Wayland compositor disconnected".to_string(),
                    ));
                }
                if let Err(err) = guard.read() {
                    break Err(PlatformError::Os(format!("Wayland read failed: {err}")));
                }
            } else if poll_res < 0 {
                let os_err = std::io::Error::last_os_error();
                drop(guard);
                if os_err.kind() != std::io::ErrorKind::Interrupted {
                    break Err(PlatformError::Os(format!("Wayland poll failed: {os_err}")));
                }
            } else {
                drop(guard);
            }
        }
    };

    state.cleanup();
    let _ = conn.flush();
    result
}
