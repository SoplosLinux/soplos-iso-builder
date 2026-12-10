// Starts the helper and passes what it says to the bar of jobs of the window.
// The plan goes on the first line of the stdin of the helper, as in Soplos Linux
// Installer, and the stdin stays open: the line `cancel` stops the build, and
// closing it (the window dies) stops it too. The helper runs as root, through
// `sudo -n` when that works (the VMs of Soplos have passwordless sudo) and
// through `pkexec` when it does not.

use serde::Serialize;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// The helper that runs now, so it can be cancelled.
static CURRENT: Mutex<Option<Child>> = Mutex::new(None);
/// The stdin of the helper of a build: where `cancel` is written.
static BUILD_STDIN: Mutex<Option<ChildStdin>> = Mutex::new(None);
static CANCELLED: AtomicBool = AtomicBool::new(false);
static COUNTER: AtomicU64 = AtomicU64::new(1);

/// Marks a line as a step the interface translates (`jobs.steps.<key>`): the
/// record separator, then {"k": key, "v": {name: value}}. The output of the
/// helper never starts with this character.
const STEP_MARK: char = '\u{1e}';

pub(crate) fn step_text(key: &str, values: &[(&str, String)]) -> String {
    let v: serde_json::Map<String, serde_json::Value> = values.iter().map(|(k, v)| (k.to_string(), serde_json::Value::String(v.clone()))).collect();
    format!("{STEP_MARK}{}", serde_json::json!({ "k": key, "v": v }))
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct JobStart {
    id: u64,
    title: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct JobLine {
    id: u64,
    line: String,
}

/// How far the build is, from 0 to 100, as the helper says it.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct JobProgress {
    id: u64,
    percent: u8,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct JobDone {
    id: u64,
    success: bool,
    cancelled: bool,
}

fn lock() -> std::sync::MutexGuard<'static, Option<Child>> {
    CURRENT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Whether `sudo` works without a password.
pub(crate) fn sudo_works() -> bool {
    Command::new("sudo").args(["-n", "true"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Builds the ISO of an edition, as root, and shows it in the bar of jobs.
/// It does not start while a check of the system fails: the window does not offer
/// it, and this is the second lock.
#[tauri::command]
pub fn start_build(
    app: AppHandle,
    edition: String,
    version: String,
    release_date: String,
    identity_files: std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    if lock().is_some() {
        return Err("a job is already running".into());
    }
    let report = super::inspect::inspect_system(edition.clone())?;
    if let Some(check) = report.checks.iter().find(|c| c.state == "fail") {
        return Err(format!("the check '{}' fails: the build does not start", check.id));
    }
    let plan = serde_json::json!({
        "edition": edition,
        "version": version,
        "releaseDate": release_date,
        "identityFiles": identity_files,
        // The settings of the desktop are those of the user who runs the builder.
        "desktopUser": std::env::var("USER").unwrap_or_default(),
    });
    run_helper(app, plan)
}

/// Builds an official ISO with the settings of the user, saved first. No check of the system
/// stops it: the machine is built as it is.
#[tauri::command]
pub fn start_official_build(app: AppHandle, config: crate::official::OfficialConfig) -> Result<(), String> {
    if lock().is_some() {
        return Err("a job is already running".into());
    }
    crate::official::save_official_config(config.clone())?;
    let plan = serde_json::json!({ "edition": config.codename, "official": config });
    run_helper(app, plan)
}

/// The ISOs in the folder of the official settings of an edition.
#[tauri::command(async)]
pub fn list_official_isos(codename: String) -> Result<Vec<IsoFile>, String> {
    let config = crate::official::load(&codename).ok_or_else(|| format!("unknown edition: {codename}"))?;
    Ok(isos_in(std::path::Path::new(&config.output_dir)))
}

#[tauri::command]
pub fn open_official_folder(codename: String) -> Result<(), String> {
    let config = crate::official::load(&codename).ok_or_else(|| format!("unknown edition: {codename}"))?;
    open_folder(std::path::Path::new(&config.output_dir))
}

/// Starts the helper as root with a plan and passes what it says to the bar of jobs.
fn run_helper(app: AppHandle, plan: serde_json::Value) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;

    let mut command = if sudo_works() {
        let mut c = Command::new("sudo");
        c.arg("-n").arg(&exe);
        c
    } else {
        let mut c = Command::new("pkexec");
        c.arg(&exe);
        c
    };
    let mut child = command
        .arg("--helper")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(format!("{plan}\n").as_bytes()).map_err(|e| e.to_string())?;
        stdin.flush().map_err(|e| e.to_string())?;
        *BUILD_STDIN.lock().unwrap_or_else(|p| p.into_inner()) = Some(stdin);
    }
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let stderr = child.stderr.take().ok_or("no stderr")?;

    CANCELLED.store(false, Ordering::SeqCst);
    *lock() = Some(child);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let _ = app.emit("job-start", JobStart { id, title: step_text("build", &[]) });

    std::thread::spawn(move || {
        let line = |text: String| {
            let _ = app.emit("job-line", JobLine { id, line: text });
        };
        let mut finished: Option<bool> = None;
        for raw in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(event) = serde_json::from_str::<serde_json::Value>(&raw) else {
                line(raw);
                continue;
            };
            match event.get("kind").and_then(|k| k.as_str()) {
                Some("step") => {
                    let id = event.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let number = event.get("index").and_then(|v| v.as_u64()).unwrap_or(0) + 1;
                    let total = event.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
                    line(step_text(id, &[("index", number.to_string()), ("total", total.to_string())]));
                }
                Some("log") => line(event.get("line").and_then(|v| v.as_str()).unwrap_or("").to_string()),
                Some("done") => {
                    let success = event.get("success").and_then(|v| v.as_bool()).unwrap_or(false);
                    finished = Some(success);
                    if !success {
                        line(format!("ERROR: {}", event.get("message").and_then(|v| v.as_str()).unwrap_or("")));
                    }
                }
                Some("progress") => {
                    let percent = event.get("percent").and_then(|v| v.as_u64()).unwrap_or(0).min(100) as u8;
                    let _ = app.emit("job-progress", JobProgress { id, percent });
                }
                _ => {}
            }
        }
        let errors: Vec<String> = BufReader::new(stderr).lines().map_while(Result::ok).collect();
        *BUILD_STDIN.lock().unwrap_or_else(|p| p.into_inner()) = None;
        if let Some(mut child) = lock().take() {
            let _ = child.wait();
        }
        // The helper did not get to say how it ended: it crashed or was stopped.
        if finished.is_none() {
            if let Some(last) = errors.last() {
                line(format!("ERROR: {last}"));
            }
        }
        let cancelled = CANCELLED.swap(false, Ordering::SeqCst);
        let _ = app.emit("job-done", JobDone { id, success: finished == Some(true) && !cancelled, cancelled });
    });
    Ok(())
}

/// Runs a command that prints plain text (no events of the helper) as a job of the bar:
/// every line of its output and of its errors goes to the log, in the order they come.
/// Used by the solutions of the system (`commands/fixes.rs`).
pub(crate) fn run_plain_job(app: AppHandle, title: String, mut command: Command) -> Result<(), String> {
    if lock().is_some() {
        return Err("a job is already running".into());
    }
    // Both outputs go to one pipe, so the log keeps their order.
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let stderr = child.stderr.take().ok_or("no stderr")?;

    CANCELLED.store(false, Ordering::SeqCst);
    *lock() = Some(child);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let _ = app.emit("job-start", JobStart { id, title });

    let errors_app = app.clone();
    let errors = std::thread::spawn(move || {
        for raw in BufReader::new(stderr).lines().map_while(Result::ok) {
            let _ = errors_app.emit("job-line", JobLine { id, line: raw });
        }
    });
    std::thread::spawn(move || {
        for raw in BufReader::new(stdout).lines().map_while(Result::ok) {
            let _ = app.emit("job-line", JobLine { id, line: raw });
        }
        let _ = errors.join();
        let success = match lock().take() {
            Some(mut child) => child.wait().is_ok_and(|s| s.success()),
            None => false,
        };
        let cancelled = CANCELLED.swap(false, Ordering::SeqCst);
        let _ = app.emit("job-done", JobDone { id, success: success && !cancelled, cancelled });
    });
    Ok(())
}

/// The folder where the ISO of an edition is made: the home of its live user.
fn iso_folder(edition: &crate::edition::Edition) -> std::path::PathBuf {
    std::path::Path::new("/home").join(&edition.live_user)
}

/// An ISO already built.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IsoFile {
    pub path: String,
    pub size: u64,
    /// Seconds since 1970.
    pub modified: u64,
}

/// The ISO files of a folder, the newest first.
fn isos_in(dir: &std::path::Path) -> Vec<IsoFile> {
    let mut list: Vec<IsoFile> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "iso"))
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(IsoFile { path: e.path().display().to_string(), size: meta.len(), modified })
        })
        .collect();
    list.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
    list
}

/// The ISOs in the folder where an edition makes them (the home of its live user).
#[tauri::command(async)]
pub fn list_isos(codename: String) -> Result<Vec<IsoFile>, String> {
    let edition = crate::edition::load(&codename).ok_or_else(|| format!("unknown edition: {codename}"))?;
    Ok(isos_in(&iso_folder(&edition)))
}

/// Opens the folder of the ISO of an edition in the file manager. The window gives the
/// name of the edition, never a path: the folder is worked out here.
#[tauri::command]
pub fn open_iso_folder(codename: String) -> Result<(), String> {
    let edition = crate::edition::load(&codename).ok_or_else(|| format!("unknown edition: {codename}"))?;
    open_folder(&iso_folder(&edition))
}

fn open_folder(folder: &std::path::Path) -> Result<(), String> {
    if !folder.is_dir() {
        return Err(format!("{} does not exist", folder.display()));
    }
    let mut child = Command::new("xdg-open")
        .arg(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("xdg-open: {e}"))?;
    // The file manager keeps running; waiting for it in its own thread leaves no zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Stops the helper that runs now, if any.
#[tauri::command]
pub fn cancel_current_job() -> Result<(), String> {
    if let Some(child) = lock().as_mut() {
        CANCELLED.store(true, Ordering::SeqCst);
        // A build is stopped by its helper, which runs as root and cannot be killed from here:
        // it is asked on its stdin. Any other job is a plain process.
        let mut stdin = BUILD_STDIN.lock().unwrap_or_else(|p| p.into_inner());
        match stdin.as_mut() {
            Some(pipe) => {
                let _ = pipe.write_all(b"cancel\n");
                let _ = pipe.flush();
            }
            None => {
                let _ = child.kill();
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_iso_goes_to_the_home_of_the_live_user() {
        for codename in ["boro", "tyron", "tyson"] {
            let edition = crate::edition::load(codename).unwrap();
            assert_eq!(iso_folder(&edition), std::path::Path::new("/home/liveuser"));
        }
        assert!(open_iso_folder("not-an-edition".into()).is_err());
    }

    #[test]
    fn the_history_lists_only_iso_files_the_newest_first() {
        let dir = std::env::temp_dir().join(format!("soplos-iso-builder-test-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder.iso")).unwrap();
        std::fs::write(dir.join("old.iso"), b"a").unwrap();
        std::fs::write(dir.join("notes.txt"), b"b").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(dir.join("old.iso")).unwrap().set_modified(old).unwrap();
        std::fs::write(dir.join("new.iso"), b"cc").unwrap();
        let names: Vec<String> = isos_in(&dir).into_iter().map(|f| f.path.rsplit('/').next().unwrap().to_string()).collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(names, ["new.iso", "old.iso"]);
        assert!(isos_in(std::path::Path::new("/does/not/exist")).is_empty());
    }

    #[test]
    fn a_step_travels_as_the_interface_reads_it() {
        let text = step_text("initrd", &[("index", "3".into()), ("total", "8".into())]);
        assert!(text.starts_with(STEP_MARK));
        let parsed: serde_json::Value = serde_json::from_str(&text[STEP_MARK.len_utf8()..]).unwrap();
        assert_eq!(parsed["k"], "initrd");
        assert_eq!(parsed["v"]["index"], "3");
        assert_eq!(parsed["v"]["total"], "8");
        // A step with no values has an empty object, not null.
        let bare: serde_json::Value = serde_json::from_str(&step_text("build", &[])[STEP_MARK.len_utf8()..]).unwrap();
        assert!(bare["v"].is_object());
    }
}
