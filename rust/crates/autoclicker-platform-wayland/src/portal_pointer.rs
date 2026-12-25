//! XDG Desktop Portal `RemoteDesktop` pointer injection driver.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use autoclicker_core::{MouseButton, MouseClickType, PlatformError, Point};
use zbus::{Connection, ObjectPath, OwnedVariant, Variant};

use crate::capabilities::{
    mouse_button_evdev_code, DEFAULT_BUTTON_HOLD_MS, DEFAULT_DOUBLE_CLICK_GAP_MS,
};
use crate::portal_common::{
    close_session, connect_bus, map_zbus_call_error, next_token, parse_session_handle,
    register_app_id, RequestSubscription, PORTAL_BUS_NAME, PORTAL_OBJECT_PATH,
};

const REMOTE_DESKTOP_IFACE: &str = "org.freedesktop.portal.RemoteDesktop";
const SCREEN_CAST_IFACE: &str = "org.freedesktop.portal.ScreenCast";
const DEVICE_TYPE_POINTER: u32 = 2;
const SOURCE_TYPE_MONITOR: u32 = 1;
const PERSIST_UNTIL_REVOKED: u32 = 2;
const PORTAL_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy)]
struct StreamTarget {
    node_id: u32,
    origin_x: i32,
    origin_y: i32,
}

pub struct PortalRemoteDesktopDriver {
    conn: Connection,
    session_handle: String,
    stream: Option<StreamTarget>,
    button_hold: Duration,
    double_click_gap: Duration,
}

impl PortalRemoteDesktopDriver {
    pub fn connect_session(want_absolute: bool) -> Result<Self, PlatformError> {
        zbus::block_on(Self::connect_inner(None, want_absolute))
    }

    pub fn connect_address(bus_address: &str, want_absolute: bool) -> Result<Self, PlatformError> {
        zbus::block_on(Self::connect_inner(Some(bus_address), want_absolute))
    }

    pub fn with_timings(mut self, button_hold: Duration, double_click_gap: Duration) -> Self {
        self.button_hold = button_hold;
        self.double_click_gap = double_click_gap;
        self
    }

    pub fn has_absolute_stream(&self) -> bool {
        self.stream.is_some()
    }

    async fn connect_inner(
        bus_address: Option<&str>,
        want_absolute: bool,
    ) -> Result<Self, PlatformError> {
        let conn = connect_bus(bus_address).await?;
        register_app_id(&conn).await;

        // 1. RemoteDesktop.CreateSession
        let create_token = next_token("rd_create");
        let session_token = next_token("rd_session");
        let sub = RequestSubscription::subscribe(&conn, &create_token).await?;
        let mut create_opts: HashMap<&str, Variant<'_>> = HashMap::new();
        create_opts.insert("handle_token", Variant::from(create_token.as_str()));
        create_opts.insert(
            "session_handle_token",
            Variant::from(session_token.as_str()),
        );

        conn.call_method(
            Some(PORTAL_BUS_NAME),
            PORTAL_OBJECT_PATH,
            Some(REMOTE_DESKTOP_IFACE),
            "CreateSession",
            &(create_opts,),
        )
        .await
        .map_err(|e| map_zbus_call_error("RemoteDesktop.CreateSession failed", e))?;

        let create_results = sub.wait(PORTAL_TIMEOUT).await?;
        let session_handle = parse_session_handle(&create_results)?;
        let session_path = ObjectPath::try_from(session_handle.as_str())
            .map_err(|e| PlatformError::Os(format!("Invalid session handle path: {e}")))?;

        // 2. RemoteDesktop.SelectDevices (POINTER = 2, persist_mode = 2)
        let select_token = next_token("rd_devices");
        let sub = RequestSubscription::subscribe(&conn, &select_token).await?;
        let mut select_opts: HashMap<&str, Variant<'_>> = HashMap::new();
        select_opts.insert("handle_token", Variant::from(select_token.as_str()));
        select_opts.insert("types", Variant::from(DEVICE_TYPE_POINTER));
        select_opts.insert("persist_mode", Variant::from(PERSIST_UNTIL_REVOKED));

        if let Err(err) = conn
            .call_method(
                Some(PORTAL_BUS_NAME),
                PORTAL_OBJECT_PATH,
                Some(REMOTE_DESKTOP_IFACE),
                "SelectDevices",
                &(&session_path, select_opts),
            )
            .await
        {
            close_session(&conn, &session_handle).await;
            return Err(map_zbus_call_error(
                "RemoteDesktop.SelectDevices failed",
                err,
            ));
        }

        if let Err(err) = sub.wait(PORTAL_TIMEOUT).await {
            close_session(&conn, &session_handle).await;
            return Err(err);
        }

        // 3. Optional ScreenCast.SelectSources for absolute stream coordinates
        if want_absolute {
            let sc_token = next_token("sc_sources");
            if let Ok(sc_sub) = RequestSubscription::subscribe(&conn, &sc_token).await {
                let mut sc_opts: HashMap<&str, Variant<'_>> = HashMap::new();
                sc_opts.insert("handle_token", Variant::from(sc_token.as_str()));
                sc_opts.insert("types", Variant::from(SOURCE_TYPE_MONITOR));
                sc_opts.insert("multiple", Variant::from(false));

                if conn
                    .call_method(
                        Some(PORTAL_BUS_NAME),
                        PORTAL_OBJECT_PATH,
                        Some(SCREEN_CAST_IFACE),
                        "SelectSources",
                        &(&session_path, sc_opts),
                    )
                    .await
                    .is_ok()
                {
                    let _ = sc_sub.wait(PORTAL_TIMEOUT).await;
                }
            }
        }

        // 4. RemoteDesktop.Start
        let start_token = next_token("rd_start");
        let sub = RequestSubscription::subscribe(&conn, &start_token).await?;
        let mut start_opts: HashMap<&str, Variant<'_>> = HashMap::new();
        start_opts.insert("handle_token", Variant::from(start_token.as_str()));

        if let Err(err) = conn
            .call_method(
                Some(PORTAL_BUS_NAME),
                PORTAL_OBJECT_PATH,
                Some(REMOTE_DESKTOP_IFACE),
                "Start",
                &(&session_path, "", start_opts),
            )
            .await
        {
            close_session(&conn, &session_handle).await;
            return Err(map_zbus_call_error("RemoteDesktop.Start failed", err));
        }

        let start_results = match sub.wait(PORTAL_TIMEOUT).await {
            Ok(res) => res,
            Err(err) => {
                close_session(&conn, &session_handle).await;
                return Err(err);
            }
        };

        if let Some(devices_val) = start_results.get("devices") {
            if let Ok(devices) = devices_val.try_clone().and_then(u32::try_from) {
                if (devices & DEVICE_TYPE_POINTER) == 0 {
                    close_session(&conn, &session_handle).await;
                    return Err(PlatformError::PermissionDenied(
                        "XDG RemoteDesktop session did not grant pointer control".to_string(),
                    ));
                }
            }
        }

        let stream = parse_first_stream(&start_results);

        Ok(Self {
            conn,
            session_handle,
            stream,
            button_hold: Duration::from_millis(DEFAULT_BUTTON_HOLD_MS),
            double_click_gap: Duration::from_millis(DEFAULT_DOUBLE_CLICK_GAP_MS),
        })
    }

    fn send_button(&self, button_code: i32, state: u32) -> Result<(), PlatformError> {
        let session_path = ObjectPath::try_from(self.session_handle.as_str())
            .map_err(|e| PlatformError::Os(format!("Invalid session handle path: {e}")))?;
        let options: HashMap<&str, Variant<'_>> = HashMap::new();
        zbus::block_on(self.conn.call_method(
            Some(PORTAL_BUS_NAME),
            PORTAL_OBJECT_PATH,
            Some(REMOTE_DESKTOP_IFACE),
            "NotifyPointerButton",
            &(session_path, options, button_code, state),
        ))
        .map(|_| ())
        .map_err(|e| map_zbus_call_error("RemoteDesktop.NotifyPointerButton failed", e))
    }

    fn send_motion_absolute(&self, target: Point) -> Result<(), PlatformError> {
        let stream = self.stream.ok_or_else(|| {
            PlatformError::Unsupported(
                "XDG RemoteDesktop session has no ScreenCast stream for absolute positioning"
                    .to_string(),
            )
        })?;
        let session_path = ObjectPath::try_from(self.session_handle.as_str())
            .map_err(|e| PlatformError::Os(format!("Invalid session handle path: {e}")))?;
        let options: HashMap<&str, Variant<'_>> = HashMap::new();
        let x = (target.x - stream.origin_x) as f64;
        let y = (target.y - stream.origin_y) as f64;

        zbus::block_on(self.conn.call_method(
            Some(PORTAL_BUS_NAME),
            PORTAL_OBJECT_PATH,
            Some(REMOTE_DESKTOP_IFACE),
            "NotifyPointerMotionAbsolute",
            &(session_path, options, stream.node_id, x, y),
        ))
        .map(|_| ())
        .map_err(|e| map_zbus_call_error("RemoteDesktop.NotifyPointerMotionAbsolute failed", e))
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
            self.send_motion_absolute(target)?;
        }

        let button_code = mouse_button_evdev_code(button) as i32;
        let click_count = click_type.click_count();

        for idx in 0..click_count {
            if cancel.load(Ordering::SeqCst) {
                return Err(PlatformError::Cancelled);
            }

            self.send_button(button_code, 1)?;
            if !self.button_hold.is_zero() {
                thread::sleep(self.button_hold);
            }
            // Always release even if cancelled mid-hold so the button is never stuck down.
            self.send_button(button_code, 0)?;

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

impl Drop for PortalRemoteDesktopDriver {
    fn drop(&mut self) {
        zbus::block_on(close_session(&self.conn, &self.session_handle));
    }
}

fn parse_first_stream(results: &HashMap<String, OwnedVariant>) -> Option<StreamTarget> {
    let streams_val = results.get("streams")?.try_clone().ok()?;
    let streams: Vec<(u32, HashMap<String, OwnedVariant>)> = TryFrom::try_from(streams_val).ok()?;
    let (node_id, props) = streams.into_iter().next()?;
    let (origin_x, origin_y) = props
        .get("position")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| <(i32, i32)>::try_from(v).ok())
        .unwrap_or((0, 0));
    Some(StreamTarget {
        node_id,
        origin_x,
        origin_y,
    })
}
