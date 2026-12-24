//! Whether the desktop is light or dark, which its settings portal says, now and at each change.

use std::thread;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

use crate::paper::Light;

const NAMESPACE: &str = "org.freedesktop.appearance";
const KEY: &str = "color-scheme";

/// The portal has a number, 1 for a desktop that prefers dark, inside one value or two.
fn of(value: &Value<'_>) -> Light {
    match value {
        Value::Value(inner) => of(inner),
        Value::U32(1) => Light::Night,
        _ => Light::Day,
    }
}

fn listen(told: &impl Fn(Light)) -> zbus::Result<()> {
    let desktop = Connection::session()?;
    let settings = Proxy::new(
        &desktop,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    // The changes are asked for first, so that none is lost between the two.
    let changes = settings.receive_signal("SettingChanged")?;
    let now: OwnedValue = settings.call("Read", &(NAMESPACE, KEY))?;
    told(of(&now));
    for change in changes {
        let body = change.body();
        let (namespace, key, value): (&str, &str, Value<'_>) = body.deserialize()?;
        if (namespace, key) == (NAMESPACE, KEY) {
            told(of(&value));
        }
    }
    Ok(())
}

/// Tells `told` how the desktop is, on a thread of its own. A desktop without the portal says nothing, and is light.
pub fn follow(told: impl Fn(Light) + Send + 'static) {
    thread::spawn(move || {
        if let Err(error) = listen(&told) {
            eprintln!("the desktop does not say whether it is dark: {error}");
        }
    });
}
