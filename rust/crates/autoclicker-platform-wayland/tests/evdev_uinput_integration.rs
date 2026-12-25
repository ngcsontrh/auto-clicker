#![cfg(all(target_os = "linux", feature = "evdev-backend"))]

use std::io::{Read, Write};
use std::mem::size_of;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use autoclicker_core::{MouseButton, MouseClickType, PlatformError, Point};
use autoclicker_platform_wayland::capabilities::{
    mouse_button_evdev_code, parse_function_key_evdev, probe_evdev_read_access,
    probe_uinput_write_access, ScreenBounds,
};
use autoclicker_platform_wayland::evdev_hotkey::EvdevHotkeyDriver;
use autoclicker_platform_wayland::uinput_pointer::{
    make_input_event, UInputPointerDriver, WriterUInputSink, ABS_X, ABS_Y, EV_ABS, EV_KEY, EV_SYN,
    SYN_REPORT,
};

fn read_all_events(stream: &mut UnixStream) -> Vec<libc::input_event> {
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let event_size = size_of::<libc::input_event>();
    assert_eq!(raw.len() % event_size, 0);
    let mut out = Vec::with_capacity(raw.len() / event_size);
    for chunk in raw.chunks_exact(event_size) {
        // SAFETY: `chunk` has exact length `size_of::<libc::input_event>()`.
        let ev: libc::input_event = unsafe { std::ptr::read_unaligned(chunk.as_ptr().cast()) };
        out.push(ev);
    }
    out
}

fn event_bytes(ev: &libc::input_event) -> Vec<u8> {
    let len = size_of::<libc::input_event>();
    // SAFETY: `ev` is valid plain C data.
    unsafe { std::slice::from_raw_parts((ev as *const libc::input_event).cast::<u8>(), len) }
        .to_vec()
}

fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    pred()
}

#[test]
fn uinput_single_and_double_clicks_emit_exact_input_events() {
    let (writer, mut reader) = UnixStream::pair().unwrap();
    let mut driver = UInputPointerDriver::from_sink(Box::new(WriterUInputSink::new(writer)), None)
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
            MouseClickType::DoubleClick,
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
    drop(driver);

    let events = read_all_events(&mut reader);
    let summary: Vec<(u16, u16, i32)> = events.iter().map(|e| (e.type_, e.code, e.value)).collect();
    let left = mouse_button_evdev_code(MouseButton::Left);
    let right = mouse_button_evdev_code(MouseButton::Right);
    let middle = mouse_button_evdev_code(MouseButton::Middle);

    assert_eq!(
        summary,
        vec![
            (EV_KEY, left, 1),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, left, 0),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, right, 1),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, right, 0),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, right, 1),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, right, 0),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, middle, 1),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, middle, 0),
            (EV_SYN, SYN_REPORT, 0),
        ]
    );
}

#[test]
fn uinput_fixed_position_emits_normalized_ev_abs_and_requires_bounds() {
    let cancel = AtomicBool::new(false);

    let (writer_no_bounds, _) = UnixStream::pair().unwrap();
    let mut no_bounds =
        UInputPointerDriver::from_sink(Box::new(WriterUInputSink::new(writer_no_bounds)), None)
            .with_timings(Duration::ZERO, Duration::ZERO);
    let err = no_bounds
        .click(
            MouseButton::Left,
            MouseClickType::SingleClick,
            Some(Point::new(100, 200)),
            &cancel,
        )
        .unwrap_err();
    assert!(matches!(err, PlatformError::Unsupported(_)));

    let bounds = ScreenBounds::new(-1920, 0, 3840, 1080);
    let target = Point::new(-1920, 0);
    let (expected_x, expected_y) = bounds.normalize_to_u16_range(target);

    let (writer, mut reader) = UnixStream::pair().unwrap();
    let mut driver =
        UInputPointerDriver::from_sink(Box::new(WriterUInputSink::new(writer)), Some(bounds))
            .with_timings(Duration::ZERO, Duration::ZERO);
    driver
        .click(
            MouseButton::Left,
            MouseClickType::SingleClick,
            Some(target),
            &cancel,
        )
        .unwrap();
    drop(driver);

    let events = read_all_events(&mut reader);
    let summary: Vec<(u16, u16, i32)> = events.iter().map(|e| (e.type_, e.code, e.value)).collect();
    let left = mouse_button_evdev_code(MouseButton::Left);

    assert_eq!(
        summary,
        vec![
            (EV_ABS, ABS_X, expected_x),
            (EV_ABS, ABS_Y, expected_y),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, left, 1),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, left, 0),
            (EV_SYN, SYN_REPORT, 0),
        ]
    );
}

#[test]
fn uinput_mid_hold_cancel_still_releases_button_and_pre_cancel_emits_nothing() {
    let (writer_pre, mut reader_pre) = UnixStream::pair().unwrap();
    let mut driver_pre =
        UInputPointerDriver::from_sink(Box::new(WriterUInputSink::new(writer_pre)), None)
            .with_timings(Duration::ZERO, Duration::ZERO);
    let pre_cancel = AtomicBool::new(true);
    assert_eq!(
        driver_pre.click(
            MouseButton::Left,
            MouseClickType::SingleClick,
            None,
            &pre_cancel
        ),
        Err(PlatformError::Cancelled)
    );
    drop(driver_pre);
    assert!(read_all_events(&mut reader_pre).is_empty());

    let (writer, mut reader) = UnixStream::pair().unwrap();
    let mut driver = UInputPointerDriver::from_sink(Box::new(WriterUInputSink::new(writer)), None)
        .with_timings(Duration::from_millis(80), Duration::from_millis(50));
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_trigger = Arc::clone(&cancel);
    let handle = thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        cancel_trigger.store(true, Ordering::SeqCst);
    });

    let res = driver.click(
        MouseButton::Left,
        MouseClickType::DoubleClick,
        None,
        &cancel,
    );
    handle.join().unwrap();
    drop(driver);

    assert_eq!(res, Err(PlatformError::Cancelled));
    let events = read_all_events(&mut reader);
    let summary: Vec<(u16, u16, i32)> = events.iter().map(|e| (e.type_, e.code, e.value)).collect();
    let left = mouse_button_evdev_code(MouseButton::Left);
    assert_eq!(
        summary,
        vec![
            (EV_KEY, left, 1),
            (EV_SYN, SYN_REPORT, 0),
            (EV_KEY, left, 0),
            (EV_SYN, SYN_REPORT, 0),
        ]
    );
}

#[test]
fn evdev_hotkey_triggers_only_on_press_handles_partial_reads_and_dynamic_key() {
    let (mut writer, reader) = UnixStream::pair().unwrap();
    let reader_fd: OwnedFd = reader.into();
    let driver = EvdevHotkeyDriver::new();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_cb = Arc::clone(&hits);

    driver
        .start_with_fds(
            vec![reader_fd],
            Arc::new(move || {
                hits_cb.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .unwrap();
    assert!(driver.is_registered());

    let f6 = parse_function_key_evdev("F6").unwrap();
    let f7 = parse_function_key_evdev("F7").unwrap();
    let f8 = parse_function_key_evdev("F8").unwrap();

    // Release, repeat, and unrelated key must not trigger.
    for ev in [
        make_input_event(EV_KEY, f6, 0),
        make_input_event(EV_KEY, f6, 2),
        make_input_event(EV_KEY, f7, 1),
    ] {
        writer.write_all(&event_bytes(&ev)).unwrap();
    }
    thread::sleep(Duration::from_millis(50));
    assert_eq!(hits.load(Ordering::SeqCst), 0);

    // Split a single F6 press struct across two writes to verify partial-read buffering.
    let press_f6 = event_bytes(&make_input_event(EV_KEY, f6, 1));
    let split = press_f6.len() / 2;
    writer.write_all(&press_f6[..split]).unwrap();
    writer.flush().unwrap();
    thread::sleep(Duration::from_millis(20));
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    writer.write_all(&press_f6[split..]).unwrap();
    writer.flush().unwrap();
    assert!(wait_until(Duration::from_secs(1), || {
        hits.load(Ordering::SeqCst) == 1
    }));

    // Dynamically switch hotkey to F8 while running.
    driver.set_key("F8").unwrap();
    assert_eq!(driver.current_key(), "F8");
    writer
        .write_all(&event_bytes(&make_input_event(EV_KEY, f6, 1)))
        .unwrap();
    thread::sleep(Duration::from_millis(40));
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    writer
        .write_all(&event_bytes(&make_input_event(EV_KEY, f8, 1)))
        .unwrap();
    assert!(wait_until(Duration::from_secs(1), || {
        hits.load(Ordering::SeqCst) == 2
    }));

    driver.stop();
    assert!(!driver.is_registered());
}

#[test]
fn evdev_hotkey_handles_peer_hangup_and_stop_cleanly() {
    let (writer, reader) = UnixStream::pair().unwrap();
    let driver = EvdevHotkeyDriver::new();
    driver
        .start_with_fds(vec![reader.into()], Arc::new(|| {}))
        .unwrap();
    assert!(driver.is_registered());

    drop(writer);
    assert!(wait_until(Duration::from_secs(1), || !driver.is_registered()));
    driver.stop();
    assert!(!driver.is_registered());
}

#[test]
fn probe_helpers_check_real_event_and_uinput_files() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!probe_evdev_read_access(dir.path()));
    assert!(!probe_uinput_write_access(&dir.path().join("uinput")));

    std::fs::write(dir.path().join("mouse0"), b"").unwrap();
    assert!(!probe_evdev_read_access(dir.path()));

    let ev = dir.path().join("event3");
    std::fs::write(&ev, b"").unwrap();
    assert!(probe_evdev_read_access(dir.path()));
    assert!(probe_uinput_write_access(&ev));
}
