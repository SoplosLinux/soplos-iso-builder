// How the helper works on the system. Every command, file and change is run
// for real and written to the log (and to the window as a log line) as it
// happens. The log marks each line by what it is:
//   $  a command
//   >  a file written, with its content under it
//   ~  a file changed in place
//   +  a file of the tree that is made      =  one that is already there
//   #  a note
// Under `cargo test` a Ctx can be made that only records what it would do, so
// the tests can compare the commands with the scripts of `isobuilder/` without
// touching the machine. There is no such mode outside the tests.

use super::steps::WORK_DIR;
use super::Event;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub const LOG_FILE: &str = "/var/log/soplos-iso-builder.log";

/// The message of a build that was stopped by the user.
pub const CANCELLED: &str = "cancelled";

/// Folders the build is allowed to remove, besides the work folder itself.
const REMOVABLE: [&str; 2] = ["/home/iso/live/", "/tmp/dconf_build"];

/// What a command does with its output.
#[derive(Clone, Copy)]
enum Output {
    Lines,
    Quiet,
    Progress { from: u8, to: u8 },
    Capture,
}

pub struct Ctx {
    recording: bool,
    log: Mutex<Option<File>>,
    emit: Box<dyn Fn(&Event)>,
    /// Set by the window (the line `cancel` on stdin): the build stops at the next command.
    cancelled: Arc<AtomicBool>,
    /// The process id of the command that runs now, 0 when none.
    running: Arc<AtomicU32>,
    /// Whether a step made the work folder, so a cancel knows it may remove it.
    work_dir_made: AtomicBool,
}

impl Ctx {
    pub fn new(emit: Box<dyn Fn(&Event)>, cancelled: Arc<AtomicBool>, running: Arc<AtomicU32>) -> Ctx {
        let log = OpenOptions::new().create(true).append(true).open(LOG_FILE).ok();
        Ctx { recording: false, log: Mutex::new(log), emit, cancelled, running, work_dir_made: AtomicBool::new(false) }
    }

    /// A Ctx that runs nothing and only logs, for the tests.
    #[cfg(test)]
    pub fn recorder(emit: Box<dyn Fn(&Event)>) -> Ctx {
        Ctx {
            recording: true,
            log: Mutex::new(None),
            emit,
            cancelled: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicU32::new(0)),
            work_dir_made: AtomicBool::new(false),
        }
    }

    pub fn emit(&self, event: &Event) {
        (self.emit)(event);
    }

    pub fn log(&self, line: &str) {
        if let Some(file) = self.log.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            let _ = writeln!(file, "{line}");
        }
        self.emit(&Event::Log { line: line.to_string() });
    }

    pub fn note(&self, text: &str) {
        self.log(&format!("# {text}"));
    }

    /// Stops the build when the user asked for it.
    pub fn check_cancelled(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::SeqCst) {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }

    /// A step made the work folder: a cancel may now remove it.
    pub fn mark_work_dir(&self) {
        self.work_dir_made.store(true, Ordering::SeqCst);
    }

    pub fn work_dir_made(&self) -> bool {
        self.work_dir_made.load(Ordering::SeqCst)
    }

    /// Whether this Ctx only records (tests): the checks of what a command made are skipped.
    pub fn recording(&self) -> bool {
        self.recording
    }

    /// The work folder was removed by the build itself: a cancel has nothing to clean.
    pub fn forget_work_dir(&self) {
        self.work_dir_made.store(false, Ordering::SeqCst);
    }

    /// Runs a command and passes its output to the log as it comes. It fails
    /// when the command does not start, ends with an error or is cancelled.
    pub fn run(&self, program: &str, args: &[&str]) -> Result<(), String> {
        self.execute(program, args, Output::Lines, &[]).map(|_| ())
    }

    /// Like `run`, for a command that talks a lot (rsync, dracut): the output goes
    /// to the log file only, so the window is not flooded.
    pub fn run_quiet(&self, program: &str, args: &[&str]) -> Result<(), String> {
        self.execute(program, args, Output::Quiet, &[]).map(|_| ())
    }

    /// Like `run_quiet`, for a command whose exit codes in `also_ok` are success too
    /// (rsync ends with 24 when a file vanished while it was copied).
    pub fn run_quiet_allowing(&self, program: &str, args: &[&str], also_ok: &[i32]) -> Result<(), String> {
        self.execute(program, args, Output::Quiet, also_ok).map(|_| ())
    }

    /// Runs a command that prints percentages (`mksquashfs -percentage`): they move the
    /// bar between `from` and `to`; any other line goes to the log.
    pub fn run_progress(&self, program: &str, args: &[&str], from: u8, to: u8) -> Result<(), String> {
        self.execute(program, args, Output::Progress { from, to }, &[]).map(|_| ())
    }

    /// Runs a command and returns what it prints. Nothing of its output is logged.
    /// Under test it returns an empty text.
    pub fn capture(&self, program: &str, args: &[&str]) -> Result<String, String> {
        self.execute(program, args, Output::Capture, &[])
    }

    /// Runs a command whose failure does not matter: whether it worked is returned.
    pub fn try_run(&self, program: &str, args: &[&str]) -> bool {
        self.run_quiet(program, args).is_ok()
    }

    fn execute(&self, program: &str, args: &[&str], output: Output, also_ok: &[i32]) -> Result<String, String> {
        self.log(&describe(program, args));
        if self.recording {
            return Ok(String::new());
        }
        self.check_cancelled()?;
        let mut child = Command::new(program)
            .args(args)
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .env("LC_ALL", "C")
            .env("DEBIAN_FRONTEND", "noninteractive")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{program}: {e}"))?;
        self.running.store(child.id(), Ordering::SeqCst);
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let stderr = child.stderr.take().ok_or("no stderr")?;
        // stderr is read on its own thread, so a chatty command can never block
        // on a full pipe while stdout is being read.
        let errors = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = BufReader::new(stderr).read_to_string(&mut text);
            text
        });
        let mut captured = String::new();
        let mut last_percent = 0u8;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            match output {
                Output::Capture => {
                    captured.push_str(&line);
                    captured.push('\n');
                }
                Output::Quiet => self.log_to_file(&format!("    {line}")),
                Output::Lines => {
                    if !line.trim().is_empty() {
                        self.log(&format!("    {line}"));
                    }
                }
                Output::Progress { from, to } => {
                    let text = line.trim();
                    if let Ok(percent) = text.parse::<u32>() {
                        let value = (from as u32 + (to - from) as u32 * percent.min(100) / 100) as u8;
                        if value != last_percent {
                            last_percent = value;
                            self.emit(&Event::Progress { percent: value });
                        }
                    } else if !text.is_empty() {
                        self.log(&format!("    {text}"));
                    }
                }
            }
        }
        let status = child.wait();
        self.running.store(0, Ordering::SeqCst);
        let detail = errors.join().unwrap_or_default();
        let status = status.map_err(|e| format!("{program}: {e}"))?;
        if self.cancelled.load(Ordering::SeqCst) {
            return Err(CANCELLED.into());
        }
        if status.success() || status.code().is_some_and(|c| also_ok.contains(&c)) {
            Ok(captured)
        } else {
            let detail = detail.trim().lines().last().unwrap_or("").to_string();
            let message = format!("{program} failed ({status}): {detail}");
            self.log(&format!("ERROR: {message}"));
            Err(message)
        }
    }

    /// A line for the log file only.
    fn log_to_file(&self, line: &str) {
        if let Some(file) = self.log.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            let _ = writeln!(file, "{line}");
        }
    }

    /// A file written; its content is listed under it in the log.
    pub fn write(&self, path: &str, content: &str) -> Result<(), String> {
        let mut text = format!("> {path}");
        for line in content.lines() {
            text.push_str(&format!("\n    {line}"));
        }
        self.log(&text);
        self.write_file(path, content.as_bytes())
    }

    /// A file written whose content is long: the log lists only how long it is.
    pub fn write_quiet(&self, path: &str, content: &str) -> Result<(), String> {
        self.log(&format!("> {path}  ({} lines)", content.lines().count()));
        self.write_file(path, content.as_bytes())
    }

    /// A file of the tree that was there with another content: it is written again.
    pub fn replace_bytes(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.log(&format!("~ {path}  (replaced, {} bytes)", bytes.len()));
        self.write_file(path, bytes)
    }

    /// A file of the tree that was not there, written from the bytes the program carries.
    pub fn write_bytes(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.log(&format!("+ {path}  ({} bytes)", bytes.len()));
        self.write_file(path, bytes)
    }

    fn write_file(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        if self.recording {
            return Ok(());
        }
        self.check_cancelled()?;
        if let Some(dir) = Path::new(path).parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, bytes).map_err(|e| format!("{path}: {e}"))
    }

    /// A change in place, listed in the log. The steps that make real changes
    /// of this kind do not exist yet (the settings of the desktop, E3).
    pub fn edit(&self, path: &str, what: &str) {
        self.log(&format!("~ {path}: {what}"));
    }

    /// Whether a path exists.
    pub fn exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }

    /// Removes a folder or a file, but only the ones the build makes: the work
    /// folder, what is inside `/home/iso/live/` and the temporary folder of dconf.
    /// Never `/`, never an empty path, never a path with `..`.
    pub fn remove(&self, path: &str) -> Result<(), String> {
        if !removable(path) {
            return Err(format!("refusing to remove {path}"));
        }
        self.run("rm", &["-rf", path])
    }
}

/// Whether the build may remove a path (see `Ctx::remove`).
pub fn removable(path: &str) -> bool {
    let p = Path::new(path);
    if path.is_empty() || !p.is_absolute() || p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return false;
    }
    path == WORK_DIR
        || path.starts_with(&format!("{WORK_DIR}/"))
        || REMOVABLE.iter().any(|root| if root.ends_with('/') { path.starts_with(root) && path.len() > root.len() } else { path == *root || path.starts_with(&format!("{root}/")) })
}

/// An argument as a shell would need it written.
pub fn quote(arg: &str) -> String {
    let plain = !arg.is_empty() && arg.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./*-~".contains(c));
    if plain {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

/// A command as the log shows it: on one line, or one argument per line, with
/// a backslash at the end of each, when it is long (the scripts are written the
/// same way).
pub fn describe(program: &str, args: &[&str]) -> String {
    let words: Vec<String> = args.iter().map(|a| quote(a)).collect();
    let one = format!("$ {program} {}", words.join(" ")).trim_end().to_string();
    if one.len() <= 160 {
        return one;
    }
    format!("$ {program} \\\n    {}", words.join(" \\\n    "))
}

/// The text of a command written on several lines, back on one line.
#[cfg(test)]
pub fn one_line(text: &str) -> String {
    text.replace(" \\\n    ", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_quoted_when_a_shell_would_need_it() {
        assert_eq!(quote("--exclude=/proc/*"), "--exclude=/proc/*");
        assert_eq!(quote("iscsi fcoe"), "'iscsi fcoe'");
        assert_eq!(quote(""), "''");
        assert_eq!(quote("it's"), "'it'\\''s'");
        assert_eq!(quote("a;b"), "'a;b'");
    }

    #[test]
    fn the_build_removes_only_what_it_makes() {
        assert!(removable("/home/live-build"));
        assert!(removable("/home/live-build/home/liveuser/.mozilla"));
        assert!(removable("/home/iso/live/filesystem.squashfs"));
        assert!(removable("/tmp/dconf_build"));
        for refused in ["", "/", "/home", "/home/iso", "/home/iso/live/", "/home/live-build/../etc", "/home/live-buildx", "live-build", "/tmp", "/etc/skel"] {
            assert!(!removable(refused), "{refused:?}");
        }
    }

    #[test]
    fn a_real_command_runs_and_its_failure_is_reported() {
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = std::sync::Arc::clone(&seen);
        let ctx = Ctx {
            recording: false,
            log: Mutex::new(None),
            emit: Box::new(move |event| {
                if let Event::Log { line } = event {
                    sink.lock().unwrap().push(line.clone());
                }
            }),
            cancelled: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicU32::new(0)),
            work_dir_made: AtomicBool::new(false),
        };
        assert!(ctx.run("echo", &["hello"]).is_ok());
        assert!(seen.lock().unwrap().contains(&"    hello".to_string()));
        let error = ctx.run("sh", &["-c", "echo broken >&2; exit 3"]).unwrap_err();
        assert!(error.contains("broken"), "{error}");
        assert!(ctx.run("no-such-program-here", &[]).is_err());
        // A cancelled build runs nothing more.
        ctx.cancelled.store(true, Ordering::SeqCst);
        assert_eq!(ctx.run("echo", &["never"]).unwrap_err(), CANCELLED);
        assert!(!seen.lock().unwrap().contains(&"    never".to_string()));
    }

    #[test]
    fn a_short_command_is_one_line_and_a_long_one_goes_by_arguments() {
        assert_eq!(describe("rm", &["-rf", "/home/live-build"]), "$ rm -rf /home/live-build");
        assert_eq!(describe("sync", &[]), "$ sync");
        let long = vec!["--exclude=/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"; 8];
        let text = describe("rsync", &long);
        assert!(text.contains(" \\\n    --exclude="));
        assert_eq!(one_line(&text), format!("$ rsync {}", long.join(" ")));
    }
}
