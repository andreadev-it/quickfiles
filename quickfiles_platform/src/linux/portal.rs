//! The dialog of the desktop to choose an application, through D-Bus: the
//! "OpenURI" portal, which GNOME, KDE and most of the others have.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::path::Path;
use std::time::Duration;
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator, connection};
use zbus::message::Type;
use zbus::zvariant::{Fd, OwnedObjectPath, OwnedValue, Value};
use crate::apps::AppsError;

const SERVICE: &str = "org.freedesktop.portal.Desktop";
const OBJECT: &str = "/org/freedesktop/portal/desktop";
const OPEN_URI: &str = "org.freedesktop.portal.OpenURI";
/// The first one that can be asked to always show the dialog
const MIN_VERSION: u32 = 3;
/// A desktop where the portal doesn't work must not keep the user waiting
const VERSION_TIMEOUT: Duration = Duration::from_secs(2);

const CANCELLED: u32 = 1;

pub fn is_available() -> bool {
    match version() {
        Ok(version) => version >= MIN_VERSION,
        Err(e) => {
            log::debug!("No dialog to choose the application: {e}");
            false
        }
    }
}

fn version() -> zbus::Result<u32> {
    let connection = connection::Builder::session()?.method_timeout(VERSION_TIMEOUT).build()?;
    let reply = connection.call_method(Some(SERVICE), OBJECT, Some("org.freedesktop.DBus.Properties"), "Get", &(OPEN_URI, "version"))?;
    let value: OwnedValue = reply.body().deserialize()?;
    Ok(u32::try_from(value)?)
}

/// Shows the dialog, on top of the window `parent` names, and waits until it's closed.
pub fn choose_application(file: &Path, parent: &str) -> Result<(), AppsError> {
    // An application in a sandbox can save the file only if it's passed open for writing
    let (file, writable) = match OpenOptions::new().read(true).write(true).open(file) {
        Ok(file) => (file, true),
        Err(_) => (OpenOptions::new().read(true).open(file)?, false),
    };
    let connection = Connection::session()?;
    // Listening from before the call, or a quick answer would be lost
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(SERVICE)?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let answers = MessageIterator::for_match_rule(rule, &connection, None)?;
    let options = HashMap::from([("ask", Value::from(true)), ("writable", Value::from(writable))]);
    let reply = connection.call_method(Some(SERVICE), OBJECT, Some(OPEN_URI), "OpenFile", &(parent, Fd::from(&file), options))?;
    let request: OwnedObjectPath = reply.body().deserialize()?;
    for answer in answers {
        let answer = answer?;
        if answer.header().path().is_none_or(|path| path.as_str() != request.as_str()) {
            continue;
        }
        let (response, _): (u32, HashMap<String, OwnedValue>) = answer.body().deserialize()?;
        return match response {
            0 | CANCELLED => Ok(()),
            _ => Err(AppsError::System("the system could not open the file".to_string())),
        };
    }
    Err(AppsError::System("the system closed the connection".to_string()))
}

impl From<zbus::Error> for AppsError {
    fn from(e: zbus::Error) -> Self {
        Self::System(e.to_string())
    }
}

impl From<zbus::zvariant::Error> for AppsError {
    fn from(e: zbus::zvariant::Error) -> Self {
        Self::System(e.to_string())
    }
}
