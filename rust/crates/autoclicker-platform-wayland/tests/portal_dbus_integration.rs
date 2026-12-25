#![cfg(all(target_os = "linux", feature = "portal"))]

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use autoclicker_core::{MouseButton, MouseClickType, PlatformError, Point};
use autoclicker_platform_wayland::capabilities::mouse_button_evdev_code;
use autoclicker_platform_wayland::portal_hotkey::PortalHotkeyDriver;
use autoclicker_platform_wayland::portal_pointer::PortalRemoteDesktopDriver;
use zbus::message::Header;
use zbus::{interface, Connection, ObjectPath, OwnedObjectPath, OwnedVariant, Variant};

const PORTAL_NAME: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

struct TestDbusDaemon {
    child: Child,
    address: String,
    _tmpdir: tempfile::TempDir,
}

impl TestDbusDaemon {
    fn start() -> Self {
        let tmpdir = tempfile::tempdir().unwrap();
        let address_arg = format!("--address=unix:tmpdir={}", tmpdir.path().display());
        let mut child = Command::new("dbus-daemon")
            .args([
                "--session",
                "--nofork",
                "--nopidfile",
                &address_arg,
                "--print-address=1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("failed to spawn dbus-daemon");

        let stdout = child.stdout.take().expect("dbus-daemon stdout piped");
        let mut reader = BufReader::new(stdout);
        let mut address = String::new();
        reader.read_line(&mut address).unwrap();
        let address = address.trim().to_string();
        assert!(!address.is_empty(), "dbus-daemon did not print an address");

        Self {
            child,
            address,
            _tmpdir: tmpdir,
        }
    }
}

impl Drop for TestDbusDaemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
struct PortalLog {
    registered_app_id: Option<String>,
    screen_cast_selected: bool,
    bound_triggers: Vec<(String, String)>,
    motion_events: Vec<(u32, f64, f64)>,
    button_events: Vec<(i32, u32)>,
    sessions_closed: usize,
    last_gs_session: Option<String>,
}

struct MockConfig {
    cancel_start: bool,
    include_stream: bool,
}

struct MockState {
    log: Arc<Mutex<PortalLog>>,
    cfg: MockConfig,
    counter: AtomicU64,
}

impl MockState {
    fn request_path(
        header: &Header<'_>,
        options: &HashMap<String, OwnedVariant>,
    ) -> OwnedObjectPath {
        let sender = header
            .sender()
            .map(|s| s.as_str().trim_start_matches(':').replace('.', "_"))
            .unwrap_or_else(|| "unknown".to_string());
        let token = options
            .get("handle_token")
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| String::try_from(v).ok())
            .unwrap_or_else(|| "tok".to_string());
        OwnedObjectPath::try_from(format!(
            "/org/freedesktop/portal/desktop/request/{sender}/{token}"
        ))
        .unwrap()
    }

    fn emit_response(
        conn: &Connection,
        header: &Header<'_>,
        req_path: OwnedObjectPath,
        code: u32,
        results: HashMap<String, OwnedVariant>,
    ) {
        let dest = header.sender().map(|s| s.as_str().to_owned());
        let conn_for_task = conn.clone();
        std::thread::spawn(move || {
            let _ = zbus::block_on(conn_for_task.emit_signal(
                dest.as_deref(),
                req_path,
                "org.freedesktop.portal.Request",
                "Response",
                &(code, results),
            ));
        });
    }

    async fn register_session(&self, conn: &Connection, prefix: &str) -> String {
        let id = self.counter.fetch_add(1, Ordering::Relaxed);
        let path = format!("/org/freedesktop/portal/desktop/session/{prefix}_{id}");
        let log = Arc::clone(&self.log);
        let obj_path = ObjectPath::try_from(path.as_str()).unwrap().into_owned();
        let _ = conn.object_server().at(obj_path, MockSession { log }).await;
        path
    }
}

struct MockSession {
    log: Arc<Mutex<PortalLog>>,
}

#[interface(name = "org.freedesktop.portal.Session")]
impl MockSession {
    async fn close(&self) {
        self.log.lock().unwrap().sessions_closed += 1;
    }
}

struct MockRegistry(Arc<MockState>);

#[interface(name = "org.freedesktop.host.portal.Registry")]
impl MockRegistry {
    async fn register(&self, app_id: String, _options: HashMap<String, OwnedVariant>) {
        self.0.log.lock().unwrap().registered_app_id = Some(app_id);
    }
}

struct MockRemoteDesktop(Arc<MockState>);

#[interface(name = "org.freedesktop.portal.RemoteDesktop")]
impl MockRemoteDesktop {
    async fn create_session(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
        options: HashMap<String, OwnedVariant>,
    ) -> OwnedObjectPath {
        let req_path = MockState::request_path(&header, &options);
        let session = self.0.register_session(conn, "rd").await;
        let mut results: HashMap<String, OwnedVariant> = HashMap::new();
        // Per XDG portal spec compatibility note, session_handle is returned as string `s`.
        results.insert(
            "session_handle".to_string(),
            OwnedVariant::try_from(Variant::from(session)).unwrap(),
        );
        MockState::emit_response(conn, &header, req_path.clone(), 0, results);
        req_path
    }

    async fn select_devices(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
        _session_handle: ObjectPath<'_>,
        options: HashMap<String, OwnedVariant>,
    ) -> OwnedObjectPath {
        let req_path = MockState::request_path(&header, &options);
        MockState::emit_response(conn, &header, req_path.clone(), 0, HashMap::new());
        req_path
    }

    async fn start(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
        _session_handle: ObjectPath<'_>,
        _parent_window: String,
        options: HashMap<String, OwnedVariant>,
    ) -> OwnedObjectPath {
        let req_path = MockState::request_path(&header, &options);
        if self.0.cfg.cancel_start {
            MockState::emit_response(conn, &header, req_path.clone(), 1, HashMap::new());
            return req_path;
        }

        let mut results: HashMap<String, OwnedVariant> = HashMap::new();
        results.insert(
            "devices".to_string(),
            OwnedVariant::try_from(Variant::from(2u32)).unwrap(),
        );
        if self.0.cfg.include_stream {
            let mut props: HashMap<String, OwnedVariant> = HashMap::new();
            props.insert(
                "position".to_string(),
                OwnedVariant::try_from(Variant::from((100i32, 50i32))).unwrap(),
            );
            let streams: Vec<(u32, HashMap<String, OwnedVariant>)> = vec![(42u32, props)];
            results.insert(
                "streams".to_string(),
                OwnedVariant::try_from(Variant::from(streams)).unwrap(),
            );
        }
        MockState::emit_response(conn, &header, req_path.clone(), 0, results);
        req_path
    }

    async fn notify_pointer_motion_absolute(
        &self,
        _session_handle: ObjectPath<'_>,
        _options: HashMap<String, OwnedVariant>,
        stream: u32,
        x: f64,
        y: f64,
    ) {
        self.0
            .log
            .lock()
            .unwrap()
            .motion_events
            .push((stream, x, y));
    }

    async fn notify_pointer_button(
        &self,
        _session_handle: ObjectPath<'_>,
        _options: HashMap<String, OwnedVariant>,
        button: i32,
        state: u32,
    ) {
        self.0
            .log
            .lock()
            .unwrap()
            .button_events
            .push((button, state));
    }
}

struct MockScreenCast(Arc<MockState>);

#[interface(name = "org.freedesktop.portal.ScreenCast")]
impl MockScreenCast {
    async fn select_sources(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
        _session_handle: ObjectPath<'_>,
        options: HashMap<String, OwnedVariant>,
    ) -> OwnedObjectPath {
        self.0.log.lock().unwrap().screen_cast_selected = true;
        let req_path = MockState::request_path(&header, &options);
        MockState::emit_response(conn, &header, req_path.clone(), 0, HashMap::new());
        req_path
    }
}

struct MockGlobalShortcuts(Arc<MockState>);

#[interface(name = "org.freedesktop.portal.GlobalShortcuts")]
impl MockGlobalShortcuts {
    async fn create_session(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
        options: HashMap<String, OwnedVariant>,
    ) -> OwnedObjectPath {
        let req_path = MockState::request_path(&header, &options);
        let session = self.0.register_session(conn, "gs").await;
        self.0.log.lock().unwrap().last_gs_session = Some(session.clone());
        let mut results: HashMap<String, OwnedVariant> = HashMap::new();
        results.insert(
            "session_handle".to_string(),
            OwnedVariant::try_from(Variant::from(session)).unwrap(),
        );
        MockState::emit_response(conn, &header, req_path.clone(), 0, results);
        req_path
    }

    async fn bind_shortcuts(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
        _session_handle: ObjectPath<'_>,
        shortcuts: Vec<(String, HashMap<String, OwnedVariant>)>,
        _parent_window: String,
        options: HashMap<String, OwnedVariant>,
    ) -> OwnedObjectPath {
        let req_path = MockState::request_path(&header, &options);
        {
            let mut log = self.0.log.lock().unwrap();
            for (id, props) in shortcuts {
                let trigger = props
                    .get("preferred_trigger")
                    .and_then(|v| v.try_clone().ok())
                    .and_then(|v| String::try_from(v).ok())
                    .unwrap_or_default();
                log.bound_triggers.push((id, trigger));
            }
        }
        MockState::emit_response(conn, &header, req_path.clone(), 0, HashMap::new());
        req_path
    }
}

struct PortalFixture {
    _daemon: TestDbusDaemon,
    address: String,
    log: Arc<Mutex<PortalLog>>,
    server_conn: Connection,
}

impl PortalFixture {
    fn start(cfg: MockConfig) -> Self {
        let daemon = TestDbusDaemon::start();
        let address = daemon.address.clone();
        let log = Arc::new(Mutex::new(PortalLog::default()));
        let state = Arc::new(MockState {
            log: Arc::clone(&log),
            cfg,
            counter: AtomicU64::new(1),
        });

        let server_conn = zbus::block_on(
            zbus::connection::Builder::address(address.as_str())
                .name(PORTAL_NAME)
                .serve_at(PORTAL_PATH, MockRegistry(Arc::clone(&state)))
                .serve_at(PORTAL_PATH, MockRemoteDesktop(Arc::clone(&state)))
                .serve_at(PORTAL_PATH, MockScreenCast(Arc::clone(&state)))
                .serve_at(PORTAL_PATH, MockGlobalShortcuts(Arc::clone(&state)))
                .build(),
        )
        .unwrap();

        Self {
            _daemon: daemon,
            address,
            log,
            server_conn,
        }
    }

    fn emit_shortcut_activated(&self, session_handle: &str, shortcut_id: &str) {
        let session = ObjectPath::try_from(session_handle).unwrap().into_owned();
        let shortcut_id = shortcut_id.to_string();
        let options: HashMap<String, OwnedVariant> = HashMap::new();
        zbus::block_on(self.server_conn.emit_signal(
            None::<&str>,
            PORTAL_PATH,
            "org.freedesktop.portal.GlobalShortcuts",
            "Activated",
            &(session, shortcut_id, 1234u64, options),
        ))
        .unwrap();
    }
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
fn portal_remote_desktop_clicks_current_position_and_closes_session() {
    let fixture = PortalFixture::start(MockConfig {
        cancel_start: false,
        include_stream: false,
    });

    let mut driver = PortalRemoteDesktopDriver::connect_address(&fixture.address, false)
        .unwrap()
        .with_timings(Duration::ZERO, Duration::ZERO);
    assert!(!driver.has_absolute_stream());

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
    drop(driver);

    assert!(wait_until(Duration::from_secs(2), || {
        fixture.log.lock().unwrap().sessions_closed == 1
    }));

    let log = fixture.log.lock().unwrap();
    assert_eq!(
        log.registered_app_id.as_deref(),
        Some("com.ngcsontrh.AutoClicker")
    );
    assert!(!log.screen_cast_selected);
    let left = mouse_button_evdev_code(MouseButton::Left) as i32;
    let right = mouse_button_evdev_code(MouseButton::Right) as i32;
    assert_eq!(
        log.button_events,
        vec![
            (left, 1),
            (left, 0),
            (right, 1),
            (right, 0),
            (right, 1),
            (right, 0),
        ]
    );
}

#[test]
fn portal_remote_desktop_fixed_position_uses_screencast_stream() {
    let fixture = PortalFixture::start(MockConfig {
        cancel_start: false,
        include_stream: true,
    });

    let mut driver = PortalRemoteDesktopDriver::connect_address(&fixture.address, true)
        .unwrap()
        .with_timings(Duration::ZERO, Duration::ZERO);
    assert!(driver.has_absolute_stream());

    let cancel = AtomicBool::new(false);
    driver
        .click(
            MouseButton::Left,
            MouseClickType::SingleClick,
            Some(Point::new(350, 250)),
            &cancel,
        )
        .unwrap();
    drop(driver);

    assert!(wait_until(Duration::from_secs(2), || {
        fixture.log.lock().unwrap().sessions_closed == 1
    }));

    let log = fixture.log.lock().unwrap();
    assert!(log.screen_cast_selected);
    assert_eq!(log.motion_events, vec![(42u32, 250.0, 200.0)]);
    let left = mouse_button_evdev_code(MouseButton::Left) as i32;
    assert_eq!(log.button_events, vec![(left, 1), (left, 0)]);
}

#[test]
fn portal_remote_desktop_user_cancel_returns_cancelled() {
    let fixture = PortalFixture::start(MockConfig {
        cancel_start: true,
        include_stream: false,
    });

    let err = match PortalRemoteDesktopDriver::connect_address(&fixture.address, false) {
        Ok(_) => panic!("expected Cancelled error when portal user cancels Start"),
        Err(err) => err,
    };
    assert_eq!(err, PlatformError::Cancelled);
    assert!(wait_until(Duration::from_secs(2), || {
        fixture.log.lock().unwrap().sessions_closed == 1
    }));
}

#[test]
fn portal_global_shortcuts_registers_binds_activates_rebinds_and_closes() {
    let fixture = PortalFixture::start(MockConfig {
        cancel_start: false,
        include_stream: false,
    });

    let driver = PortalHotkeyDriver::with_bus_address(fixture.address.clone());
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_cb = Arc::clone(&hits);

    driver
        .start(Arc::new(move || {
            hits_cb.fetch_add(1, Ordering::SeqCst);
        }))
        .unwrap();
    assert!(driver.is_registered());

    let session1 = fixture.log.lock().unwrap().last_gs_session.clone().unwrap();
    fixture.emit_shortcut_activated(&session1, "other_shortcut");
    thread::sleep(Duration::from_millis(50));
    assert_eq!(hits.load(Ordering::SeqCst), 0);

    fixture.emit_shortcut_activated(&session1, "toggle_clicking");
    assert!(wait_until(Duration::from_secs(2), || {
        hits.load(Ordering::SeqCst) == 1
    }));

    driver.set_key("F10").unwrap();
    let hits_cb2 = Arc::clone(&hits);
    driver
        .start(Arc::new(move || {
            hits_cb2.fetch_add(1, Ordering::SeqCst);
        }))
        .unwrap();

    let session2 = fixture.log.lock().unwrap().last_gs_session.clone().unwrap();
    assert_ne!(session1, session2);
    fixture.emit_shortcut_activated(&session1, "toggle_clicking");
    thread::sleep(Duration::from_millis(50));
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    fixture.emit_shortcut_activated(&session2, "toggle_clicking");
    assert!(wait_until(Duration::from_secs(2), || {
        hits.load(Ordering::SeqCst) == 2
    }));

    driver.stop();
    assert!(!driver.is_registered());

    let log = fixture.log.lock().unwrap();
    assert_eq!(
        log.registered_app_id.as_deref(),
        Some("com.ngcsontrh.AutoClicker")
    );
    assert_eq!(
        log.bound_triggers,
        vec![
            ("toggle_clicking".to_string(), "F6".to_string()),
            ("toggle_clicking".to_string(), "F10".to_string()),
        ]
    );
    assert_eq!(log.sessions_closed, 2);
}
