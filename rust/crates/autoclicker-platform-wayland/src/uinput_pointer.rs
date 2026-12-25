//! Kernel-level virtual mouse injection via `/dev/uinput`.

use std::ffi::CString;
use std::io::Write;
use std::mem::size_of;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use autoclicker_core::{MouseButton, MouseClickType, PlatformError, Point};

use crate::capabilities::{
    mouse_button_evdev_code, ScreenBounds, DEFAULT_BUTTON_HOLD_MS, DEFAULT_DOUBLE_CLICK_GAP_MS,
};

pub const EV_SYN: u16 = 0x00;
pub const EV_KEY: u16 = 0x01;
pub const EV_REL: u16 = 0x02;
pub const EV_ABS: u16 = 0x03;

pub const SYN_REPORT: u16 = 0x00;
pub const REL_X: u16 = 0x00;
pub const REL_Y: u16 = 0x01;
pub const ABS_X: u16 = 0x00;
pub const ABS_Y: u16 = 0x01;
pub const INPUT_PROP_DIRECT: u16 = 0x01;
const BUS_VIRTUAL: u16 = 0x06;

const IOC_NRBITS: u32 = 8;
const IOC_TYPEBITS: u32 = 8;
const IOC_SIZEBITS: u32 = 14;
const IOC_NRSHIFT: u32 = 0;
const IOC_TYPESHIFT: u32 = IOC_NRSHIFT + IOC_NRBITS;
const IOC_SIZESHIFT: u32 = IOC_TYPESHIFT + IOC_TYPEBITS;
const IOC_DIRSHIFT: u32 = IOC_SIZESHIFT + IOC_SIZEBITS;
const IOC_NONE: u32 = 0;
const IOC_WRITE: u32 = 1;

const fn ioc(dir: u32, ty: u8, nr: u8, size: usize) -> u64 {
    ((dir as u64) << IOC_DIRSHIFT)
        | ((ty as u64) << IOC_TYPESHIFT)
        | ((nr as u64) << IOC_NRSHIFT)
        | ((size as u64) << IOC_SIZESHIFT)
}

const fn io(ty: u8, nr: u8) -> u64 {
    ioc(IOC_NONE, ty, nr, 0)
}

const fn iow<T>(ty: u8, nr: u8) -> u64 {
    ioc(IOC_WRITE, ty, nr, size_of::<T>())
}

const UI_DEV_CREATE: libc::Ioctl = io(b'U', 1) as libc::Ioctl;
const UI_DEV_DESTROY: libc::Ioctl = io(b'U', 2) as libc::Ioctl;
const UI_DEV_SETUP: libc::Ioctl = iow::<UinputSetup>(b'U', 3) as libc::Ioctl;
const UI_ABS_SETUP: libc::Ioctl = iow::<UinputAbsSetup>(b'U', 4) as libc::Ioctl;
const UI_SET_EVBIT: libc::Ioctl = iow::<libc::c_int>(b'U', 100) as libc::Ioctl;
const UI_SET_KEYBIT: libc::Ioctl = iow::<libc::c_int>(b'U', 101) as libc::Ioctl;
const UI_SET_RELBIT: libc::Ioctl = iow::<libc::c_int>(b'U', 102) as libc::Ioctl;
const UI_SET_ABSBIT: libc::Ioctl = iow::<libc::c_int>(b'U', 103) as libc::Ioctl;
const UI_SET_PROPBIT: libc::Ioctl = iow::<libc::c_int>(b'U', 110) as libc::Ioctl;

#[repr(C)]
#[derive(Clone, Copy)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct InputAbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct UinputAbsSetup {
    code: u16,
    absinfo: InputAbsInfo,
}

const _: () = assert!(size_of::<UinputSetup>() == 92);
const _: () = assert!(size_of::<UinputAbsSetup>() == 28);

/// Sink abstraction allowing tests to capture raw `input_event` frames over a socket/pipe.
pub trait UInputSink: Send {
    fn write_events(&mut self, events: &[libc::input_event]) -> std::io::Result<()>;
}

/// Writes raw `libc::input_event` structs to any `Write + Send` destination.
pub struct WriterUInputSink<W: Write + Send> {
    writer: W,
}

impl<W: Write + Send> WriterUInputSink<W> {
    pub fn new(writer: W) -> Self {
        Self { writer }
    }
}

impl<W: Write + Send> UInputSink for WriterUInputSink<W> {
    fn write_events(&mut self, events: &[libc::input_event]) -> std::io::Result<()> {
        let byte_len = std::mem::size_of_val(events);
        // SAFETY: `input_event` is plain C data initialized by `make_input_event`.
        let bytes = unsafe { std::slice::from_raw_parts(events.as_ptr().cast::<u8>(), byte_len) };
        self.writer.write_all(bytes)?;
        self.writer.flush()
    }
}

struct KernelUInputDevice {
    fd: OwnedFd,
}

impl KernelUInputDevice {
    fn create(name: &str, absolute: bool) -> Result<Self, PlatformError> {
        let path = CString::new("/dev/uinput")
            .map_err(|e| PlatformError::Os(format!("Invalid uinput path: {e}")))?;
        // SAFETY: `path` is a valid NUL-terminated C string.
        let raw_fd = unsafe { libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_NONBLOCK) };
        if raw_fd < 0 {
            let err = std::io::Error::last_os_error();
            return Err(match err.kind() {
                std::io::ErrorKind::PermissionDenied => PlatformError::PermissionDenied(format!(
                    "Cannot open /dev/uinput for writing: {err}"
                )),
                std::io::ErrorKind::NotFound => {
                    PlatformError::Unsupported("/dev/uinput is not available".to_string())
                }
                _ => PlatformError::Os(format!("Failed to open /dev/uinput: {err}")),
            });
        }
        // SAFETY: `raw_fd` was returned by `open` and is uniquely owned here.
        let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };
        let device = Self { fd };

        device.ioctl_int(UI_SET_EVBIT, EV_KEY as libc::c_int)?;
        for btn in [
            mouse_button_evdev_code(MouseButton::Left),
            mouse_button_evdev_code(MouseButton::Right),
            mouse_button_evdev_code(MouseButton::Middle),
        ] {
            device.ioctl_int(UI_SET_KEYBIT, btn as libc::c_int)?;
        }

        if absolute {
            device.ioctl_int(UI_SET_EVBIT, EV_ABS as libc::c_int)?;
            device.ioctl_int(UI_SET_PROPBIT, INPUT_PROP_DIRECT as libc::c_int)?;
            for axis in [ABS_X, ABS_Y] {
                device.ioctl_int(UI_SET_ABSBIT, axis as libc::c_int)?;
                let abs_setup = UinputAbsSetup {
                    code: axis,
                    absinfo: InputAbsInfo {
                        value: 0,
                        minimum: 0,
                        maximum: 65_535,
                        fuzz: 0,
                        flat: 0,
                        resolution: 1,
                    },
                };
                // SAFETY: `fd` is valid and `abs_setup` matches Linux `struct uinput_abs_setup`.
                let rc = unsafe { libc::ioctl(device.fd.as_raw_fd(), UI_ABS_SETUP, &abs_setup) };
                if rc < 0 {
                    return Err(PlatformError::Os(format!(
                        "UI_ABS_SETUP failed: {}",
                        std::io::Error::last_os_error()
                    )));
                }
            }
        } else {
            device.ioctl_int(UI_SET_EVBIT, EV_REL as libc::c_int)?;
            device.ioctl_int(UI_SET_RELBIT, REL_X as libc::c_int)?;
            device.ioctl_int(UI_SET_RELBIT, REL_Y as libc::c_int)?;
        }

        let mut name_buf = [0u8; 80];
        let name_bytes = name.as_bytes();
        let copy_len = name_bytes.len().min(79);
        name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);

        let setup = UinputSetup {
            id: InputId {
                bustype: BUS_VIRTUAL,
                vendor: 0x1234,
                product: if absolute { 0x5679 } else { 0x5678 },
                version: 1,
            },
            name: name_buf,
            ff_effects_max: 0,
        };

        // SAFETY: `fd` is valid and `setup` matches Linux `struct uinput_setup`.
        let rc = unsafe { libc::ioctl(device.fd.as_raw_fd(), UI_DEV_SETUP, &setup) };
        if rc < 0 {
            return Err(PlatformError::Os(format!(
                "UI_DEV_SETUP failed: {}",
                std::io::Error::last_os_error()
            )));
        }

        // SAFETY: `fd` is configured and ready for `UI_DEV_CREATE`.
        let rc = unsafe { libc::ioctl(device.fd.as_raw_fd(), UI_DEV_CREATE) };
        if rc < 0 {
            return Err(PlatformError::Os(format!(
                "UI_DEV_CREATE failed: {}",
                std::io::Error::last_os_error()
            )));
        }

        // Give udev/libinput a brief moment to attach the newly created virtual pointer.
        thread::sleep(Duration::from_millis(50));
        Ok(device)
    }

    fn ioctl_int(&self, request: libc::Ioctl, value: libc::c_int) -> Result<(), PlatformError> {
        // SAFETY: `fd` is valid and `request` expects an integer argument.
        let rc = unsafe { libc::ioctl(self.fd.as_raw_fd(), request, value) };
        if rc < 0 {
            Err(PlatformError::Os(format!(
                "uinput ioctl 0x{request:x} failed: {}",
                std::io::Error::last_os_error()
            )))
        } else {
            Ok(())
        }
    }
}

impl UInputSink for KernelUInputDevice {
    fn write_events(&mut self, events: &[libc::input_event]) -> std::io::Result<()> {
        let byte_len = std::mem::size_of_val(events);
        // SAFETY: `events` is valid initialized memory of `byte_len` bytes.
        let mut ptr = events.as_ptr().cast::<u8>();
        let mut remaining = byte_len;
        while remaining > 0 {
            // SAFETY: `fd` is open for writing and `ptr..ptr+remaining` is valid.
            let written = unsafe { libc::write(self.fd.as_raw_fd(), ptr.cast(), remaining) };
            if written < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            if written == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::WriteZero,
                    "Short write to /dev/uinput",
                ));
            }
            let step = written as usize;
            // SAFETY: `step <= remaining` keeps pointer within slice bounds.
            ptr = unsafe { ptr.add(step) };
            remaining -= step;
        }
        Ok(())
    }
}

impl Drop for KernelUInputDevice {
    fn drop(&mut self) {
        // SAFETY: `fd` is still open; ignoring errors during best-effort teardown.
        unsafe {
            let _ = libc::ioctl(self.fd.as_raw_fd(), UI_DEV_DESTROY);
        }
    }
}

enum SinkMode {
    Kernel {
        relative: Box<dyn UInputSink>,
        absolute: Option<Box<dyn UInputSink>>,
    },
    Custom(Box<dyn UInputSink>),
}

pub struct UInputPointerDriver {
    sinks: SinkMode,
    screen_bounds: Option<ScreenBounds>,
    button_hold: Duration,
    double_click_gap: Duration,
}

impl UInputPointerDriver {
    pub fn open_kernel(screen_bounds: Option<ScreenBounds>) -> Result<Self, PlatformError> {
        let relative = KernelUInputDevice::create("AutoClicker Virtual Pointer", false)?;
        Ok(Self {
            sinks: SinkMode::Kernel {
                relative: Box::new(relative),
                absolute: None,
            },
            screen_bounds,
            button_hold: Duration::from_millis(DEFAULT_BUTTON_HOLD_MS),
            double_click_gap: Duration::from_millis(DEFAULT_DOUBLE_CLICK_GAP_MS),
        })
    }

    pub fn from_sink(sink: Box<dyn UInputSink>, screen_bounds: Option<ScreenBounds>) -> Self {
        Self {
            sinks: SinkMode::Custom(sink),
            screen_bounds,
            button_hold: Duration::from_millis(DEFAULT_BUTTON_HOLD_MS),
            double_click_gap: Duration::from_millis(DEFAULT_DOUBLE_CLICK_GAP_MS),
        }
    }

    pub fn with_timings(mut self, button_hold: Duration, double_click_gap: Duration) -> Self {
        self.button_hold = button_hold;
        self.double_click_gap = double_click_gap;
        self
    }

    fn sink_for_mode(&mut self, absolute: bool) -> Result<&mut dyn UInputSink, PlatformError> {
        match &mut self.sinks {
            SinkMode::Custom(sink) => Ok(sink.as_mut()),
            SinkMode::Kernel {
                relative,
                absolute: abs_slot,
            } => {
                if absolute {
                    if abs_slot.is_none() {
                        let dev = KernelUInputDevice::create("AutoClicker Absolute Pointer", true)?;
                        *abs_slot = Some(Box::new(dev));
                    }
                    Ok(abs_slot
                        .as_mut()
                        .expect("absolute sink initialized")
                        .as_mut())
                } else {
                    Ok(relative.as_mut())
                }
            }
        }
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

        let use_abs = position.is_some();
        if let Some(target) = position {
            let bounds = self.screen_bounds.ok_or_else(|| {
                PlatformError::Unsupported(
                    "Fixed-position clicking via uinput requires known screen bounds".to_string(),
                )
            })?;
            let (x, y) = bounds.normalize_to_u16_range(target);
            let sink = self.sink_for_mode(true)?;
            let move_events = [
                make_input_event(EV_ABS, ABS_X, x),
                make_input_event(EV_ABS, ABS_Y, y),
                make_input_event(EV_SYN, SYN_REPORT, 0),
            ];
            sink.write_events(&move_events)
                .map_err(|e| PlatformError::Os(format!("uinput absolute move failed: {e}")))?;
        }

        let code = mouse_button_evdev_code(button);
        let click_count = click_type.click_count();
        let button_hold = self.button_hold;
        let double_click_gap = self.double_click_gap;
        let sink = self.sink_for_mode(use_abs)?;

        for idx in 0..click_count {
            if cancel.load(Ordering::SeqCst) {
                return Err(PlatformError::Cancelled);
            }

            let down = [
                make_input_event(EV_KEY, code, 1),
                make_input_event(EV_SYN, SYN_REPORT, 0),
            ];
            sink.write_events(&down)
                .map_err(|e| PlatformError::Os(format!("uinput button down failed: {e}")))?;

            if !button_hold.is_zero() {
                thread::sleep(button_hold);
            }

            // Always release even if cancelled mid-hold so the button is never stuck down.
            let up = [
                make_input_event(EV_KEY, code, 0),
                make_input_event(EV_SYN, SYN_REPORT, 0),
            ];
            sink.write_events(&up)
                .map_err(|e| PlatformError::Os(format!("uinput button up failed: {e}")))?;

            if idx + 1 < click_count {
                if cancel.load(Ordering::SeqCst) {
                    return Err(PlatformError::Cancelled);
                }
                if !double_click_gap.is_zero() {
                    thread::sleep(double_click_gap);
                }
            }
        }

        Ok(())
    }
}

pub fn make_input_event(type_: u16, code: u16, value: i32) -> libc::input_event {
    libc::input_event {
        time: libc::timeval {
            tv_sec: 0,
            tv_usec: 0,
        },
        type_,
        code,
        value,
    }
}
