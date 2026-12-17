// Edition, desktop environment and display protocol detection, ported from
// 2.x's core/environment.py (theme detection dropped: this app tracks its own
// light/dark theme in the frontend, same as the rest of the 3.0 apps).

use serde::Serialize;
use std::fs;

#[derive(Serialize)]
pub struct EnvironmentInfo {
    #[serde(rename = "desktopEnvironment")]
    pub desktop_environment: String,
    #[serde(rename = "displayProtocol")]
    pub display_protocol: String,
    /// "tyron" (Xfce), "tyson" (Plasma), "boro" (GNOME), "sway" (Sway) or "unknown".
    pub edition: String,
}

pub fn desktop_environment() -> String {
    let current_desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    if current_desktop.contains("gnome") {
        "gnome"
    } else if current_desktop.contains("kde") || current_desktop.contains("plasma") {
        "kde"
    } else if current_desktop.contains("xfce") {
        "xfce"
    } else if current_desktop.contains("sway") {
        "sway"
    } else if std::env::var("GNOME_DESKTOP_SESSION_ID").is_ok() {
        "gnome"
    } else if std::env::var("KDE_SESSION_VERSION").is_ok() {
        "kde"
    } else if std::env::var("XFCE_PANEL_MIGRATE_DEFAULT").is_ok() {
        "xfce"
    } else if std::env::var("SWAYSOCK").is_ok() {
        "sway"
    } else {
        "unknown"
    }
    .to_string()
}

pub fn display_protocol() -> String {
    let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    if session_type == "wayland" {
        "wayland"
    } else if session_type == "x11" || std::env::var("DISPLAY").is_ok() {
        "x11"
    } else {
        "unknown"
    }
    .to_string()
}

/// The edition file wins; without it the desktop decides, as in 2.x.
pub fn edition() -> String {
    if let Ok(content) = fs::read_to_string("/etc/soplos-edition") {
        let content = content.trim().to_lowercase();
        for name in ["tyron", "tyson", "boro", "sway"] {
            if content.contains(name) {
                return name.to_string();
            }
        }
        return "unknown".to_string();
    }
    match desktop_environment().as_str() {
        "xfce" => "tyron",
        "kde" => "tyson",
        "gnome" => "boro",
        "sway" => "sway",
        _ => "unknown",
    }
    .to_string()
}

#[tauri::command]
pub fn get_environment_info() -> EnvironmentInfo {
    EnvironmentInfo {
        desktop_environment: desktop_environment(),
        display_protocol: display_protocol(),
        edition: edition(),
    }
}

/// The language of the session, as gettext picks it: the first of LANGUAGE, then LC_ALL,
/// LC_MESSAGES and LANG. Only the language ("es" of "es_ES.UTF-8"); "" when none is set or
/// it is the C locale. The window does not trust the language WebKit reports.
pub fn session_language(get: impl Fn(&str) -> Option<String>) -> String {
    let first = |name: &str| get(name).map(|v| v.split(':').next().unwrap_or("").to_string()).filter(|v| !v.is_empty());
    let value = first("LANGUAGE").or_else(|| first("LC_ALL")).or_else(|| first("LC_MESSAGES")).or_else(|| first("LANG")).unwrap_or_default();
    let language: String = value.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase();
    if language == "c" || language == "posix" { String::new() } else { language }
}

#[tauri::command]
pub fn get_system_language() -> String {
    session_language(|name| std::env::var(name).ok())
}

#[cfg(test)]
mod language_tests {
    use super::session_language;

    fn with(pairs: &[(&str, &str)]) -> String {
        let pairs: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        session_language(move |name| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()))
    }

    #[test]
    fn the_language_follows_the_order_of_gettext() {
        assert_eq!(with(&[("LANG", "en_US.UTF-8")]), "en");
        assert_eq!(with(&[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "es_ES.UTF-8")]), "es");
        assert_eq!(with(&[("LANG", "es_ES.UTF-8"), ("LC_ALL", "de_DE.UTF-8")]), "de");
        assert_eq!(with(&[("LANG", "es_ES.UTF-8"), ("LANGUAGE", "en_GB:en")]), "en");
        assert_eq!(with(&[("LANGUAGE", ""), ("LANG", "pt_BR.UTF-8")]), "pt");
        assert_eq!(with(&[("LANG", "C.UTF-8")]), "");
        assert_eq!(with(&[]), "");
    }
}

// org.freedesktop.Notifications is implemented by GNOME, Plasma, Xfce and every other desktop.
// As in Soplos Sys Cleaner, the desktop-entry hint is left out on GNOME, whose shell closes a
// notification that carries it the moment it arrives.
fn notify(title: &str, body: &str) -> Result<(), String> {
    use std::collections::HashMap;
    use zbus::blocking::Connection;
    use zbus::zvariant::Value;

    let connection = Connection::session().map_err(|e| e.to_string())?;
    let gnome = connection
        .call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &("org.gnome.Shell",))
        .ok()
        .and_then(|reply| reply.body().deserialize::<bool>().ok())
        .unwrap_or(false);
    let mut hints: HashMap<&str, Value> = HashMap::new();
    if !gnome && std::path::Path::new("/usr/share/applications/soplos-iso-builder.desktop").exists() {
        hints.insert("desktop-entry", Value::from("soplos-iso-builder"));
    }
    hints.insert("urgency", Value::from(1u8));
    connection
        .call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &("Soplos ISO Builder", 0u32, "soplos-iso-builder", title, body, Vec::<&str>::new(), hints, -1i32),
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// A notification of the desktop, with the texts the window gives in its language.
#[tauri::command(async)]
pub fn notify_desktop(title: String, body: String) -> Result<(), String> {
    notify(&title, &body)
}
