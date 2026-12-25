//! Direct `/dev/input/event*` global hotkey listener via `evdev`.

use std::fs::OpenOptions;
use std::mem::size_of;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use autoclicker_core::{is_valid_function_key, PlatformError};

use crate::capabilities::parse_function_key_evdev;

const EV_KEY: u16 = 0x01;
const KEY_MAX: usize = 0x2ff;
const KEY_BITS_LEN: usize = (KEY_MAX / 8) + 1;
const EV_BITS_LEN: usize = 4;

const IOC_NRBITS: u32 = 8;
const IOC_TYPEBITS: u32 = 8;
const IOC_SIZEBITS: u32 = 14;
const IOC_NRSHIFT: u32 = 0;
const IOC_TYPESHIFT: u32 = IOC_NRSHIFT + IOC_NRBITS;
const IOC_SIZESHIFT: u32 = IOC_TYPESHIFT + IOC_TYPEBITS;
const IOC_DIRSHIFT: u32 = IOC_SIZESHIFT + IOC_SIZEBITS;
const IOC_READ: u32 = 2;

const fn eviocgbit(ev: u8, len: usize) -> libc::Ioctl {
    (((IOC_READ as u64) << IOC_DIRSHIFT)
        | ((b'E' as u64) << IOC_TYPESHIFT)
        | (((0x20 + ev) as u64) << IOC_NRSHIFT)
        | ((len as u64) << IOC_SIZESHIFT)) as libc::Ioctl
}

fn has_bit(bits: &[u8], code: usize) -> bool {
    let byte = code / 8;
    let bit = code % 8;
    bits.get(byte).is_some_and(|b| (b & (1 << bit)) != 0)
}

fn is_function_key_keyboard(fd: &OwnedFd) -> bool {
    let mut ev_bits = [0u8; EV_BITS_LEN];
    // SAFETY: `fd` is an open evdev node and `ev_bits` is large enough for `EV_BITS_LEN`.
    let rc = unsafe {
        libc::ioctl(
            fd.as_raw_fd(),
            eviocgbit(0, EV_BITS_LEN),
            ev_bits.as_mut_ptr(),
        )
    };
    if rc < 0 || !has_bit(&ev_bits, EV_KEY as usize) {
        return false;
    }

    let mut key_bits = [0u8; KEY_BITS_LEN];
    // SAFETY: `fd` is an open evdev node and `key_bits` holds up to `KEY_MAX`.
    let rc = unsafe {
        libc::ioctl(
            fd.as_raw_fd(),
            eviocgbit(EV_KEY as u8, KEY_BITS_LEN),
            key_bits.as_mut_ptr(),
        )
    };
    if rc < 0 {
        return false;
    }

    (59..=68)
        .chain([87, 88])
        .any(|keycode| has_bit(&key_bits, keycode))
}

struct EventSource {
    fd: OwnedFd,
    buffer: Vec<u8>,
}

pub struct EvdevHotkeyDriver {
    key: Mutex<String>,
    target_keycode: Arc<AtomicU16>,
    registered: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl EvdevHotkeyDriver {
    pub fn new() -> Self {
        Self {
            key: Mutex::new("F6".to_string()),
            target_keycode: Arc::new(AtomicU16::new(parse_function_key_evdev("F6").unwrap_or(64))),
            registered: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
        }
    }

    pub fn current_key(&self) -> String {
        self.key
            .lock()
            .map(|k| k.clone())
            .unwrap_or_else(|_| "F6".to_string())
    }

    pub fn is_registered(&self) -> bool {
        self.registered.load(Ordering::SeqCst)
    }

    pub fn set_key(&self, key: &str) -> Result<(), PlatformError> {
        if !is_valid_function_key(key) {
            return Err(PlatformError::InvalidHotkey(key.to_string()));
        }
        let code = parse_function_key_evdev(key)
            .ok_or_else(|| PlatformError::InvalidHotkey(key.to_string()))?;
        if let Ok(mut guard) = self.key.lock() {
            *guard = key.to_string();
        }
        self.target_keycode.store(code, Ordering::SeqCst);
        Ok(())
    }

    pub fn start_system(
        &self,
        on_pressed: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), PlatformError> {
        let input_dir = Path::new("/dev/input");
        let entries = std::fs::read_dir(input_dir)
            .map_err(|e| PlatformError::Unsupported(format!("Cannot inspect /dev/input: {e}")))?;

        let mut keyboards = Vec::new();
        let mut saw_permission_denied = false;

        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if !name_str.starts_with("event") {
                continue;
            }
            match OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(entry.path())
            {
                Ok(file) => {
                    let fd: OwnedFd = file.into();
                    if is_function_key_keyboard(&fd) {
                        keyboards.push(fd);
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                    saw_permission_denied = true;
                }
                Err(_) => {}
            }
        }

        if keyboards.is_empty() {
            if saw_permission_denied {
                return Err(PlatformError::PermissionDenied(
                    "Read access to /dev/input/event* is required for evdev global hotkeys (add user to the `input` group)".to_string(),
                ));
            }
            return Err(PlatformError::Unsupported(
                "No readable keyboard /dev/input/event* devices found".to_string(),
            ));
        }

        self.start_with_fds(keyboards, on_pressed)
    }

    pub fn start_with_fds(
        &self,
        sources: Vec<OwnedFd>,
        on_pressed: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), PlatformError> {
        self.stop();

        if sources.is_empty() {
            return Err(PlatformError::Unsupported(
                "No evdev input file descriptors supplied".to_string(),
            ));
        }

        self.stop_flag.store(false, Ordering::SeqCst);
        let stop_flag = Arc::clone(&self.stop_flag);
        let target_keycode = Arc::clone(&self.target_keycode);
        let registered = Arc::clone(&self.registered);

        let mut event_sources: Vec<EventSource> = sources
            .into_iter()
            .map(|fd| {
                // Ensure non-blocking reads so partial/empty drains never block shutdown.
                // SAFETY: `fd` is valid and `F_GETFL`/`F_SETFL` operate on descriptor flags.
                unsafe {
                    let flags = libc::fcntl(fd.as_raw_fd(), libc::F_GETFL);
                    if flags >= 0 {
                        let _ =
                            libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK);
                    }
                }
                EventSource {
                    fd,
                    buffer: Vec::with_capacity(size_of::<libc::input_event>() * 4),
                }
            })
            .collect();

        self.registered.store(true, Ordering::SeqCst);
        let spawn_result = thread::Builder::new()
            .name("wayland-evdev-hotkey".to_string())
            .spawn(move || {
                let event_size = size_of::<libc::input_event>();
                let mut read_buf = [0u8; 512];

                while !stop_flag.load(Ordering::SeqCst) && !event_sources.is_empty() {
                    let mut pollfds: Vec<libc::pollfd> = event_sources
                        .iter()
                        .map(|src| libc::pollfd {
                            fd: src.fd.as_raw_fd(),
                            events: libc::POLLIN,
                            revents: 0,
                        })
                        .collect();

                    // SAFETY: `pollfds` slice points to valid structs for its full length.
                    let rc = unsafe {
                        libc::poll(pollfds.as_mut_ptr(), pollfds.len() as libc::nfds_t, 25)
                    };
                    if rc < 0 {
                        let err = std::io::Error::last_os_error();
                        if err.kind() == std::io::ErrorKind::Interrupted {
                            continue;
                        }
                        break;
                    }
                    if rc == 0 {
                        continue;
                    }

                    let mut idx = 0;
                    while idx < event_sources.len() {
                        let revents = pollfds[idx].revents;
                        let mut remove_source = false;

                        if revents & libc::POLLIN != 0 {
                            loop {
                                // SAFETY: `fd` is valid and `read_buf` is writable.
                                let n = unsafe {
                                    libc::read(
                                        event_sources[idx].fd.as_raw_fd(),
                                        read_buf.as_mut_ptr().cast(),
                                        read_buf.len(),
                                    )
                                };
                                if n > 0 {
                                    event_sources[idx]
                                        .buffer
                                        .extend_from_slice(&read_buf[..n as usize]);
                                    drain_events(
                                        &mut event_sources[idx].buffer,
                                        event_size,
                                        target_keycode.load(Ordering::SeqCst),
                                        &*on_pressed,
                                    );
                                } else if n == 0 {
                                    remove_source = true;
                                    break;
                                } else {
                                    let err = std::io::Error::last_os_error();
                                    if err.kind() == std::io::ErrorKind::WouldBlock {
                                        break;
                                    }
                                    if err.kind() == std::io::ErrorKind::Interrupted {
                                        continue;
                                    }
                                    remove_source = true;
                                    break;
                                }
                            }
                        }

                        if revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 {
                            remove_source = true;
                        }

                        if remove_source {
                            event_sources.remove(idx);
                            pollfds.remove(idx);
                        } else {
                            idx += 1;
                        }
                    }
                }

                registered.store(false, Ordering::SeqCst);
            });

        let handle = match spawn_result {
            Ok(h) => h,
            Err(e) => {
                self.registered.store(false, Ordering::SeqCst);
                return Err(PlatformError::Os(format!(
                    "Failed to spawn evdev hotkey thread: {e}"
                )));
            }
        };

        if let Ok(mut slot) = self.worker.lock() {
            *slot = Some(handle);
        }
        Ok(())
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.registered.store(false, Ordering::SeqCst);
        if let Ok(mut slot) = self.worker.lock() {
            if let Some(handle) = slot.take() {
                let _ = handle.join();
            }
        }
    }
}

fn drain_events(
    buffer: &mut Vec<u8>,
    event_size: usize,
    target_code: u16,
    on_pressed: &(dyn Fn() + Send + Sync),
) {
    let mut offset = 0;
    while buffer.len() - offset >= event_size {
        // SAFETY: `read_unaligned` handles arbitrary alignment from partial stream reads.
        let ev: libc::input_event =
            unsafe { std::ptr::read_unaligned(buffer[offset..].as_ptr().cast()) };
        offset += event_size;
        if ev.type_ == EV_KEY && ev.value == 1 && ev.code == target_code {
            on_pressed();
        }
    }
    if offset > 0 {
        buffer.drain(..offset);
    }
}

impl Default for EvdevHotkeyDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for EvdevHotkeyDriver {
    fn drop(&mut self) {
        self.stop();
    }
}
