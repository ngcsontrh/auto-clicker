//! XDG Desktop Portal `GlobalShortcuts` hotkey listener driver.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use autoclicker_core::{is_valid_function_key, PlatformError};
use futures_lite::{future, StreamExt};
use zbus::fdo::DBusProxy;
use zbus::message::Type as MessageType;
use zbus::{MatchRule, MessageStream, ObjectPath, OwnedObjectPath, OwnedVariant, Variant};

use crate::capabilities::parse_function_key_xdg_trigger;
use crate::portal_common::{
    close_session, connect_bus, map_zbus_call_error, next_token, parse_session_handle,
    register_app_id, RequestSubscription, PORTAL_BUS_NAME, PORTAL_OBJECT_PATH,
};

const GLOBAL_SHORTCUTS_IFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
const SHORTCUT_ID: &str = "toggle_clicking";
const PORTAL_TIMEOUT: Duration = Duration::from_secs(30);

pub struct PortalHotkeyDriver {
    bus_address: Option<String>,
    key: Mutex<String>,
    registered: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl PortalHotkeyDriver {
    pub fn new() -> Self {
        Self {
            bus_address: None,
            key: Mutex::new("F6".to_string()),
            registered: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
        }
    }

    pub fn with_bus_address(address: String) -> Self {
        let mut driver = Self::new();
        driver.bus_address = Some(address);
        driver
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
        if let Ok(mut guard) = self.key.lock() {
            *guard = key.to_string();
        }
        Ok(())
    }

    pub fn start(&self, on_pressed: Arc<dyn Fn() + Send + Sync>) -> Result<(), PlatformError> {
        self.stop();

        let key = self.current_key();
        let trigger = parse_function_key_xdg_trigger(&key)
            .ok_or_else(|| PlatformError::InvalidHotkey(key.clone()))?;

        self.stop_flag.store(false, Ordering::SeqCst);
        let stop_flag = Arc::clone(&self.stop_flag);
        let registered = Arc::clone(&self.registered);
        let bus_address = self.bus_address.clone();
        let (init_tx, init_rx) = mpsc::channel();

        let handle = thread::Builder::new()
            .name("wayland-portal-hotkey".to_string())
            .spawn(move || {
                zbus::block_on(run_portal_hotkey_loop(
                    bus_address.as_deref(),
                    trigger,
                    stop_flag,
                    registered,
                    on_pressed,
                    init_tx,
                ));
            })
            .map_err(|e| PlatformError::Os(format!("Failed to spawn portal hotkey thread: {e}")))?;

        match init_rx.recv() {
            Ok(Ok(())) => {
                if let Ok(mut slot) = self.worker.lock() {
                    *slot = Some(handle);
                }
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err(PlatformError::Os(
                    "Portal hotkey thread terminated unexpectedly".to_string(),
                ))
            }
        }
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

impl Default for PortalHotkeyDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for PortalHotkeyDriver {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn run_portal_hotkey_loop(
    bus_address: Option<&str>,
    trigger: &'static str,
    stop_flag: Arc<AtomicBool>,
    registered: Arc<AtomicBool>,
    on_pressed: Arc<dyn Fn() + Send + Sync>,
    init_tx: mpsc::Sender<Result<(), PlatformError>>,
) {
    let conn = match connect_bus(bus_address).await {
        Ok(c) => c,
        Err(err) => {
            let _ = init_tx.send(Err(err));
            return;
        }
    };

    // Mandatory on xdg-desktop-portal >= 1.21; harmless on older portals.
    register_app_id(&conn).await;

    // 1. CreateSession
    let create_token = next_token("gs_create");
    let session_token = next_token("gs_session");
    let sub = match RequestSubscription::subscribe(&conn, &create_token).await {
        Ok(s) => s,
        Err(err) => {
            let _ = init_tx.send(Err(err));
            return;
        }
    };

    let mut create_opts: HashMap<&str, Variant<'_>> = HashMap::new();
    create_opts.insert("handle_token", Variant::from(create_token.as_str()));
    create_opts.insert(
        "session_handle_token",
        Variant::from(session_token.as_str()),
    );

    if let Err(err) = conn
        .call_method(
            Some(PORTAL_BUS_NAME),
            PORTAL_OBJECT_PATH,
            Some(GLOBAL_SHORTCUTS_IFACE),
            "CreateSession",
            &(create_opts,),
        )
        .await
    {
        let _ = init_tx.send(Err(map_zbus_call_error(
            "GlobalShortcuts.CreateSession failed",
            err,
        )));
        return;
    }

    let create_results = match sub.wait(PORTAL_TIMEOUT).await {
        Ok(res) => res,
        Err(err) => {
            let _ = init_tx.send(Err(err));
            return;
        }
    };

    let session_handle = match parse_session_handle(&create_results) {
        Ok(h) => h,
        Err(err) => {
            let _ = init_tx.send(Err(err));
            return;
        }
    };
    let session_path = match ObjectPath::try_from(session_handle.as_str()) {
        Ok(p) => p,
        Err(err) => {
            close_session(&conn, &session_handle).await;
            let _ = init_tx.send(Err(PlatformError::Os(format!(
                "Invalid GlobalShortcuts session handle: {err}"
            ))));
            return;
        }
    };

    // 2. Subscribe to Activated signal BEFORE binding shortcuts.
    let activated_rule = match MatchRule::builder()
        .msg_type(MessageType::Signal)
        .interface(GLOBAL_SHORTCUTS_IFACE)
        .member("Activated")
        .path(PORTAL_OBJECT_PATH)
        .build()
    {
        Ok(r) => r.into_owned(),
        Err(err) => {
            close_session(&conn, &session_handle).await;
            let _ = init_tx.send(Err(PlatformError::Os(format!(
                "Failed to build Activated match rule: {err}"
            ))));
            return;
        }
    };

    let mut activated_stream = MessageStream::from(&conn);
    let dbus = match DBusProxy::new(&conn).await {
        Ok(p) => p,
        Err(err) => {
            close_session(&conn, &session_handle).await;
            let _ = init_tx.send(Err(PlatformError::Os(format!(
                "Failed to create DBusProxy: {err}"
            ))));
            return;
        }
    };
    if let Err(err) = dbus.add_match_rule(activated_rule.clone()).await {
        close_session(&conn, &session_handle).await;
        let _ = init_tx.send(Err(PlatformError::Os(format!(
            "Failed to subscribe to Activated signal: {err}"
        ))));
        return;
    }

    // 3. BindShortcuts
    let bind_token = next_token("gs_bind");
    let bind_sub = match RequestSubscription::subscribe(&conn, &bind_token).await {
        Ok(s) => s,
        Err(err) => {
            close_session(&conn, &session_handle).await;
            let _ = init_tx.send(Err(err));
            return;
        }
    };

    let mut shortcut_opts: HashMap<&str, Variant<'_>> = HashMap::new();
    shortcut_opts.insert("description", Variant::from("Start or stop Auto Clicker"));
    shortcut_opts.insert("preferred_trigger", Variant::from(trigger));

    let shortcuts: Vec<(&str, HashMap<&str, Variant<'_>>)> = vec![(SHORTCUT_ID, shortcut_opts)];
    let mut bind_opts: HashMap<&str, Variant<'_>> = HashMap::new();
    bind_opts.insert("handle_token", Variant::from(bind_token.as_str()));

    if let Err(err) = conn
        .call_method(
            Some(PORTAL_BUS_NAME),
            PORTAL_OBJECT_PATH,
            Some(GLOBAL_SHORTCUTS_IFACE),
            "BindShortcuts",
            &(&session_path, shortcuts, "", bind_opts),
        )
        .await
    {
        close_session(&conn, &session_handle).await;
        let _ = init_tx.send(Err(map_zbus_call_error(
            "GlobalShortcuts.BindShortcuts failed",
            err,
        )));
        return;
    }

    if let Err(err) = bind_sub.wait(PORTAL_TIMEOUT).await {
        close_session(&conn, &session_handle).await;
        let _ = init_tx.send(Err(err));
        return;
    }

    registered.store(true, Ordering::SeqCst);
    let _ = init_tx.send(Ok(()));

    while !stop_flag.load(Ordering::SeqCst) {
        let next_msg = future::or(async { Some(activated_stream.next().await) }, async {
            async_io::Timer::after(Duration::from_millis(25)).await;
            None
        })
        .await;

        let Some(maybe_msg) = next_msg else {
            continue;
        };
        let Some(msg_res) = maybe_msg else {
            break;
        };
        let Ok(msg) = msg_res else {
            break;
        };

        let header = msg.header();
        if header.message_type() != MessageType::Signal {
            continue;
        }
        let matches_iface = header
            .interface()
            .is_some_and(|i| i.as_str() == GLOBAL_SHORTCUTS_IFACE);
        let matches_member = header.member().is_some_and(|m| m.as_str() == "Activated");
        if !(matches_iface && matches_member) {
            continue;
        }

        if let Ok((sig_session, shortcut_id, _timestamp, _options)) =
            msg.body()
                .deserialize::<(OwnedObjectPath, String, u64, HashMap<String, OwnedVariant>)>()
        {
            if sig_session.as_str() == session_handle && shortcut_id == SHORTCUT_ID {
                on_pressed();
            }
        }
    }

    registered.store(false, Ordering::SeqCst);
    let _ = dbus.remove_match_rule(activated_rule).await;
    close_session(&conn, &session_handle).await;
}
