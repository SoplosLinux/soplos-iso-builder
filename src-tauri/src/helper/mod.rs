// The helper: the part of the builder that works on the system as root. The
// window starts it with `soplos-iso-builder --helper` (through `sudo -n` or
// `pkexec`), writes the plan as the first line of its stdin, and reads its
// progress as JSON lines on its stdout, as Soplos Linux Installer does with its
// own helper. Later lines of stdin are orders: `cancel` stops the build. When
// stdin closes the build is cancelled too, so a window that dies leaves no
// build running.

pub mod exec;
pub mod official;
pub mod plan;
pub mod steps;

use serde::Serialize;
use std::io::{self, Write};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// One line of progress, as the window reads it.
#[derive(Serialize, Debug)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Event {
    /// A step starts: its id and its position among all the steps.
    Step { id: String, index: usize, total: usize },
    /// Progress of the whole build, from 0 to 100.
    Progress { percent: u8 },
    /// A line for the log under "Show details".
    Log { line: String },
    /// The end: success, or the reason it stopped.
    Done { success: bool, message: String },
}

fn emit(event: &Event) {
    let mut out = io::stdout().lock();
    if let Ok(text) = serde_json::to_string(event) {
        let _ = writeln!(out, "{text}");
        let _ = out.flush();
    }
}

/// Does what the plan asks for. Every event goes to the context.
pub fn execute(plan: &plan::Plan, ctx: &exec::Ctx) -> Result<(), String> {
    plan.check()?;
    if let Some(config) = &plan.official {
        if config.codename != plan.edition {
            return Err("the plan names two editions".into());
        }
        ctx.log(&format!("Soplos ISO Builder {}", env!("CARGO_PKG_VERSION")));
        return official::build(ctx, config);
    }
    let edition = crate::edition::load(&plan.edition).ok_or_else(|| format!("unknown edition: {}", plan.edition))?;
    let version = if plan.version.is_empty() { edition.version.clone() } else { plan.version.clone() };
    ctx.log(&format!("Soplos ISO Builder {}", env!("CARGO_PKG_VERSION")));
    ctx.log(&format!("Edition: {} ({}), version {version}", edition.name, edition.codename));
    let date = if plan.release_date.is_empty() { crate::live_tree::today_utc() } else { plan.release_date.clone() };
    ctx.log(&format!("Release date {date}"));
    steps::build(ctx, &edition, &version, &date, &plan.desktop_user, &plan.identity_files)
}

/// Stops the command that runs now (the process, not the helper).
fn stop_running(running: &AtomicU32) {
    let pid = running.load(Ordering::SeqCst);
    if pid != 0 {
        let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
    }
}

/// Runs the helper and returns the exit code of the process.
pub fn run() -> i32 {
    let done = |success: bool, message: String| emit(&Event::Done { success, message });

    let mut first = String::new();
    if !matches!(io::stdin().read_line(&mut first), Ok(n) if n > 0) {
        done(false, "could not read the plan".into());
        return 1;
    }
    let plan: plan::Plan = match serde_json::from_str(first.trim()) {
        Ok(plan) => plan,
        Err(e) => {
            done(false, format!("the plan is not valid: {e}"));
            return 1;
        }
    };

    let cancelled = Arc::new(AtomicBool::new(false));
    let running = Arc::new(AtomicU32::new(0));
    {
        let (cancelled, running) = (Arc::clone(&cancelled), Arc::clone(&running));
        std::thread::spawn(move || {
            // Any line but a closed stdin is an order; the only one is `cancel`.
            for line in io::stdin().lines().map_while(Result::ok) {
                if line.trim() == "cancel" {
                    break;
                }
            }
            cancelled.store(true, Ordering::SeqCst);
            stop_running(&running);
        });
    }

    let ctx = exec::Ctx::new(Box::new(emit), cancelled, running);
    let result = execute(&plan, &ctx);
    if ctx.work_dir_made() {
        // The work folder is the build's own: it is not left behind a stopped build.
        if let Err(e) = ctx.remove(steps::WORK_DIR) {
            ctx.log(&format!("ERROR: could not remove {}: {e}", steps::WORK_DIR));
        }
    }
    match result {
        Ok(()) => {
            done(true, String::new());
            0
        }
        Err(message) => {
            done(false, message);
            1
        }
    }
}
