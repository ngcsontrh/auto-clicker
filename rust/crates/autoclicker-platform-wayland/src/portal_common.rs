//! Shared helpers for XDG Desktop Portal D-Bus requests and sessions.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use autoclicker_core::PlatformError;
use futures_lite::{future, StreamExt};
use zbus::fdo::DBusProxy;
use zbus::message::Type as MessageType;
use zbus::{
    Connection, MatchRule, MessageStream, ObjectPath, OwnedObjectPath, OwnedVariant, Variant,
};

pub const PORTAL_BUS_NAME: &str = "org.freedesktop.portal.Desktop";
pub const PORTAL_OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
pub const REQUEST_IFACE: &str = "org.freedesktop.portal.Request";
pub const SESSION_IFACE: &str = "org.freedesktop.portal.Session";
pub const REGISTRY_IFACE: &str = "org.freedesktop.host.portal.Registry";
pub const APP_ID: &str = "com.ngcsontrh.AutoClicker";

static TOKEN_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn next_token(prefix: &str) -> String {
    let seq = TOKEN_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{}_{}", std::process::id(), seq)
}

pub fn sender_token(conn: &Connection) -> Result<String, PlatformError> {
    let unique = conn.unique_name().ok_or_else(|| {
        PlatformError::Os("D-Bus connection has no assigned unique name".to_string())
    })?;
    let trimmed = unique.as_str().trim_start_matches(':');
    Ok(trimmed.replace('.', "_"))
}

pub fn predicted_request_path(
    conn: &Connection,
    handle_token: &str,
) -> Result<String, PlatformError> {
    let sender = sender_token(conn)?;
    Ok(format!(
        "/org/freedesktop/portal/desktop/request/{sender}/{handle_token}"
    ))
}

pub async fn connect_bus(bus_address: Option<&str>) -> Result<Connection, PlatformError> {
    match bus_address {
        Some(addr) => zbus::connection::Builder::address(addr)
            .build()
            .await
            .map_err(|e| PlatformError::Os(format!("Failed to connect to D-Bus at '{addr}': {e}"))),
        None => Connection::session().await.map_err(|e| {
            PlatformError::Unsupported(format!("No D-Bus session bus available: {e}"))
        }),
    }
}

pub struct RequestSubscription {
    dbus: DBusProxy<'static>,
    rule: MatchRule<'static>,
    stream: MessageStream,
    path: String,
}

impl RequestSubscription {
    pub async fn subscribe(conn: &Connection, handle_token: &str) -> Result<Self, PlatformError> {
        let path = predicted_request_path(conn, handle_token)?;
        let rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .interface(REQUEST_IFACE)
            .member("Response")
            .path(path.as_str())
            .build()
            .map_err(|e| PlatformError::Os(format!("Invalid match rule: {e}")))?
            .into_owned();

        let stream = MessageStream::from(conn);
        let dbus = DBusProxy::new(conn)
            .await
            .map_err(|e| PlatformError::Os(format!("Failed to create DBusProxy: {e}")))?;
        dbus.add_match_rule(rule.clone()).await.map_err(|e| {
            PlatformError::Os(format!("Failed to subscribe to portal response: {e}"))
        })?;

        Ok(Self {
            dbus,
            rule,
            stream,
            path,
        })
    }

    pub async fn wait(
        mut self,
        timeout: Duration,
    ) -> Result<HashMap<String, OwnedVariant>, PlatformError> {
        let expected_path = self.path.clone();
        let wait_fut = async {
            while let Some(msg_res) = self.stream.next().await {
                let msg =
                    msg_res.map_err(|e| PlatformError::Os(format!("D-Bus stream error: {e}")))?;
                let header = msg.header();
                if header.message_type() != MessageType::Signal {
                    continue;
                }
                let matches_path = header.path().is_some_and(|p| p.as_str() == expected_path);
                let matches_iface = header
                    .interface()
                    .is_some_and(|i| i.as_str() == REQUEST_IFACE);
                let matches_member = header.member().is_some_and(|m| m.as_str() == "Response");
                if !(matches_path && matches_iface && matches_member) {
                    continue;
                }

                let (response, results): (u32, HashMap<String, OwnedVariant>) =
                    msg.body().deserialize().map_err(|e| {
                        PlatformError::Os(format!("Invalid portal Response payload: {e}"))
                    })?;

                return match response {
                    0 => Ok(results),
                    1 => Err(PlatformError::Cancelled),
                    other => Err(PlatformError::PermissionDenied(format!(
                        "XDG portal request denied (response code {other})"
                    ))),
                };
            }
            Err(PlatformError::Os(
                "D-Bus connection closed before portal Response arrived".to_string(),
            ))
        };

        let timeout_fut = async {
            async_io::Timer::after(timeout).await;
            Err(PlatformError::Os(
                "Timed out waiting for XDG portal Response".to_string(),
            ))
        };

        let result = future::or(wait_fut, timeout_fut).await;
        let _ = self.dbus.remove_match_rule(self.rule).await;
        result
    }
}

pub fn parse_session_handle(
    results: &HashMap<String, OwnedVariant>,
) -> Result<String, PlatformError> {
    let val = results.get("session_handle").ok_or_else(|| {
        PlatformError::Os("Portal CreateSession response missing session_handle".to_string())
    })?;

    if let Ok(cloned) = val.try_clone() {
        if let Ok(s) = String::try_from(cloned) {
            return Ok(s);
        }
    }
    if let Ok(cloned) = val.try_clone() {
        if let Ok(path) = OwnedObjectPath::try_from(cloned) {
            return Ok(path.to_string());
        }
    }

    Err(PlatformError::Os(
        "Portal session_handle had unexpected D-Bus type".to_string(),
    ))
}

pub async fn register_app_id(conn: &Connection) {
    let options: HashMap<&str, Variant<'_>> = HashMap::new();
    let _ = conn
        .call_method(
            Some(PORTAL_BUS_NAME),
            PORTAL_OBJECT_PATH,
            Some(REGISTRY_IFACE),
            "Register",
            &(APP_ID, options),
        )
        .await;
}

pub async fn close_session(conn: &Connection, session_handle: &str) {
    if let Ok(path) = ObjectPath::try_from(session_handle) {
        let _ = conn
            .call_method(
                Some(PORTAL_BUS_NAME),
                path,
                Some(SESSION_IFACE),
                "Close",
                &(),
            )
            .await;
    }
}

pub fn map_zbus_call_error(context: &str, err: zbus::Error) -> PlatformError {
    let msg = err.to_string();
    if msg.contains("ServiceUnknown")
        || msg.contains("UnknownInterface")
        || msg.contains("UnknownMethod")
        || msg.contains("UnknownObject")
        || msg.contains("NameHasNoOwner")
    {
        PlatformError::Unsupported(format!("{context}: {msg}"))
    } else if msg.contains("AccessDenied") || msg.contains("NotAllowed") {
        PlatformError::PermissionDenied(format!("{context}: {msg}"))
    } else {
        PlatformError::Os(format!("{context}: {msg}"))
    }
}
