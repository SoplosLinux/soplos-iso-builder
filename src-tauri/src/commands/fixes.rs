// What the system lacks, and how the builder solves it.
//
// Every solution is worked out here, from the checks of `inspect.rs`: the window only
// shows them and asks for one by its id. When it is run, the list is worked out again,
// so nothing the window sends is ever run. The steps go to root in one shell script:
// `sudo -n` when it works (the VMs of Soplos have passwordless sudo), `pkexec` if not,
// as Soplos Linux Installer does (commands/install.rs).

use super::build::{run_plain_job, step_text};
use super::inspect::Check;
use crate::edition::Edition;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use tauri::AppHandle;

/// One step of a solution, run as root.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// A program and its arguments.
    Run(Vec<String>),
    /// Writes a file with this text.
    Write { path: String, text: String },
}

/// A solution to something the system lacks.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    pub id: String,
    /// Needed before building; otherwise it is only advised.
    pub required: bool,
    /// Fill in the texts of the window.
    pub values: BTreeMap<String, String>,
    /// The builder can do it.
    pub runnable: bool,
    /// Why it cannot be done yet (a key of the window), when it cannot.
    pub blocked: Option<String>,
    /// It deletes something: the confirmation says so.
    pub danger: bool,
    /// What it runs, as text, for whoever wants to see it.
    pub commands: Vec<String>,
    #[serde(skip)]
    pub steps: Vec<Step>,
}

impl Fix {
    fn new(id: &str, required: bool) -> Fix {
        Fix { id: id.into(), required, values: BTreeMap::new(), runnable: false, blocked: None, danger: false, commands: Vec::new(), steps: Vec::new() }
    }

    fn value(mut self, key: &str, value: impl Into<String>) -> Fix {
        self.values.insert(key.into(), value.into());
        self
    }

    fn steps(mut self, steps: Vec<Step>) -> Fix {
        self.commands = steps.iter().map(shown).collect();
        self.runnable = !steps.is_empty();
        self.steps = steps;
        self
    }
}

fn run(args: &[&str]) -> Step {
    Step::Run(args.iter().map(|a| a.to_string()).collect())
}

/// `apt-get install` without questions.
fn install(packages: &[String]) -> Step {
    let mut args: Vec<String> = ["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y"].iter().map(|a| a.to_string()).collect();
    args.extend(packages.iter().cloned());
    Step::Run(args)
}

/// A word that goes into the shell as it is: the names here never need quotes, but
/// they get them anyway.
fn quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

fn shown(step: &Step) -> String {
    match step {
        Step::Run(args) => args.iter().map(|a| if a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:,".contains(c)) { a.clone() } else { quote(a) }).collect::<Vec<_>>().join(" "),
        Step::Write { path, .. } => format!("(write) {path}"),
    }
}

/// The script that runs the steps one after the other and stops at the first that fails.
pub fn script(steps: &[Step]) -> String {
    let mut out = String::from("set -e\n");
    for step in steps {
        match step {
            Step::Run(args) => {
                out.push_str(&format!("echo {}\n", quote(&format!("$ {}", shown(step)))));
                out.push_str(&args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" "));
            }
            Step::Write { path, text } => {
                out.push_str(&format!("echo {}\n", quote(&format!("$ (write) {path}"))));
                out.push_str(&format!("printf '%s' {} > {}", quote(text), quote(path)));
            }
        }
        out.push('\n');
    }
    out
}

// --- What each solution does --------------------------------------------------------

/// The groups of the live user in the VMs of Soplos (verified on 2026-12-03 with
/// `id liveuser`): the same in Tyron and Tyson; Boro adds `input` and `render`.
fn live_user_groups(codename: &str) -> Vec<&'static str> {
    let mut groups = vec!["adm", "disk", "lp", "cdrom", "sudo", "audio", "video", "plugdev", "users", "netdev", "autologin"];
    if codename == "boro" {
        groups.extend(["input", "render"]);
    }
    groups
}

fn existing_groups() -> Vec<String> {
    std::fs::read_to_string("/etc/group")
        .map(|text| text.lines().filter_map(|l| l.split(':').next()).map(String::from).collect())
        .unwrap_or_default()
}

/// A user name as useradd accepts it: nothing else gets to a command.
fn plain_user(name: &str) -> bool {
    !name.is_empty() && name.len() <= 32 && name.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_') && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// The live user as the VMs of Soplos have it: no password (`passwd -S` gives `NP`) and
/// passwordless sudo. The rule of sudo is written apart and checked with visudo before
/// it is put in place: sudo skips the files of sudoers.d with a dot in the name.
fn create_live_user(user: &str, codename: &str, groups_there: &[String], zsh: bool) -> Vec<Step> {
    let groups: Vec<&str> = live_user_groups(codename).into_iter().filter(|g| groups_there.iter().any(|e| e == g)).collect();
    let shell = if zsh { "/usr/bin/zsh" } else { "/bin/bash" };
    let mut add = vec!["useradd", "-m", "-s", shell];
    let joined = groups.join(",");
    if !groups.is_empty() {
        add.extend(["-G", joined.as_str()]);
    }
    add.push(user);
    let rule = format!("/etc/sudoers.d/{user}");
    let draft = format!("{rule}.new");
    vec![
        run(&add),
        run(&["passwd", "-d", user]),
        Step::Write { path: draft.clone(), text: format!("{user} ALL=(ALL) NOPASSWD: ALL\nroot ALL=(ALL) NOPASSWD: ALL\n") },
        run(&["chmod", "0440", &draft]),
        run(&["visudo", "-cf", &draft]),
        run(&["mv", &draft, &rule]),
    ]
}

/// What the system has that matters to the solutions, apart from the checks.
pub struct Context {
    /// The user of the session of the window.
    pub session_user: String,
    pub groups: Vec<String>,
    pub zsh: bool,
    pub pkexec: bool,
}

impl Context {
    pub fn read() -> Context {
        Context {
            session_user: std::env::var("USER").or_else(|_| std::env::var("LOGNAME")).unwrap_or_default(),
            groups: existing_groups(),
            zsh: Path::new("/usr/bin/zsh").exists(),
            pkexec: ["/usr/bin/pkexec", "/bin/pkexec"].iter().any(|p| Path::new(p).exists()),
        }
    }
}

/// The checks of one kind in one state.
fn lacking_in<'a>(checks: &'a [Check], id: &str, state: &str) -> std::vec::IntoIter<&'a Check> {
    checks.iter().filter(|c| c.id == id && c.state == state).collect::<Vec<_>>().into_iter()
}

/// The solutions to what the checks found lacking, in the order they have to be done.
pub fn fixes(edition: &Edition, checks: &[Check], ctx: &Context) -> Vec<Fix> {
    let lacking = |id: &str, state: &str| lacking_in(checks, id, state);
    let value = |c: &Check, key: &str| c.values.get(key).cloned().unwrap_or_default();
    let user = edition.live_user.clone();
    let mut out = Vec::new();

    // Without sudo nothing else can be done: pkexec installs it, if it is there.
    if lacking("privilege", "fail").next().is_some() {
        let fix = Fix::new("privilege", true);
        out.push(if ctx.pkexec { fix.steps(vec![install(&["sudo".into()])]) } else { fix });
    }

    // The live user first: the other users can only go once it exists.
    let live_user_missing = lacking("liveUser", "fail").next().is_some();
    if live_user_missing && plain_user(&user) {
        out.push(Fix::new("liveUser", true).value("user", &user).steps(create_live_user(&user, &edition.codename, &ctx.groups, ctx.zsh)));
    }

    let mut packages: Vec<String> = Vec::new();
    for c in lacking("tool", "fail") {
        packages.push(value(c, "package"));
    }
    for c in lacking("grubPlatforms", "fail") {
        packages.extend(value(c, "packages").split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()));
    }
    for c in lacking("displayManager", "fail") {
        let name = value(c, "name");
        // These are the managers whose package has the name of their unit.
        if ["lightdm", "gdm3", "sddm"].contains(&name.as_str()) {
            packages.push(name);
        } else {
            out.push(Fix::new("displayManager", true).value("name", name));
        }
    }
    packages.dedup();
    if !packages.is_empty() {
        out.push(Fix::new("packages", true).value("packages", packages.join(", ")).steps(vec![install(&packages)]));
    }

    if let Some(c) = lacking("kernel", "fail").next().or_else(|| lacking("initrdLink", "fail").next()) {
        out.push(Fix::new("kernelFiles", true).value("kernel", value(c, "kernel")));
    }
    if lacking("identity", "fail").next().is_some() || lacking("lsb", "fail").next().is_some() {
        out.push(Fix::new("identity", true));
    }

    // Advised: the ISO is better with them, but it builds without them.
    let mut advised: Vec<String> = lacking("package", "warn").map(|c| value(c, "name")).collect();
    if lacking("release", "warn").next().is_some() {
        advised.push("soplos-release".into());
    }
    if !advised.is_empty() {
        out.push(Fix::new("recommended", false).value("packages", advised.join(", ")).steps(vec![install(&advised)]));
    }
    // The packages of the microcode, verified with dpkg -S in the three VMs.
    if lacking("microcode", "warn").next().is_some() {
        out.push(Fix::new("microcode", false).steps(vec![install(&["intel-microcode".into(), "amd64-microcode".into()])]));
    }

    // The other users, only once the live user exists, and only from its session: a user
    // cannot be removed while it is logged in.
    if !live_user_missing {
        if let Some(c) = lacking("otherUsers", "warn").next() {
            let users: Vec<String> = value(c, "users").split(',').map(|u| u.trim().to_string()).filter(|u| plain_user(u) && *u != user).collect();
            if !users.is_empty() {
                let steps: Vec<Step> = users.iter().map(|u| run(&["userdel", "-r", u])).collect();
                let mut fix = Fix::new("otherUsers", false).value("users", users.join(", ")).value("user", &user).steps(steps);
                fix.danger = true;
                if ctx.session_user != user {
                    fix.blocked = Some("loginAsLiveUser".into());
                }
                out.push(fix);
            }
        }
    }

    if let Some(c) = lacking("space", "warn").next() {
        out.push(Fix::new("space", false).value("free", value(c, "free")).value("used", value(c, "used")));
    }
    out
}

/// Does one solution, worked out again here, as a job of the bar.
#[tauri::command]
pub fn apply_fix(app: AppHandle, codename: String, id: String) -> Result<(), String> {
    let edition = crate::edition::load(&codename).ok_or_else(|| format!("unknown edition: {codename}"))?;
    let report = super::inspect::inspect_system(codename)?;
    let fix = fixes(&edition, &report.checks, &Context::read())
        .into_iter()
        .find(|f| f.id == id)
        .ok_or_else(|| format!("nothing to do for {id}"))?;
    if !fix.runnable || fix.blocked.is_some() {
        return Err(format!("{id} cannot be done from here"));
    }
    let script = script(&fix.steps);
    let sudo = Command::new("sudo").args(["-n", "true"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let mut command = if sudo {
        let mut c = Command::new("sudo");
        c.args(["-n", "sh", "-c", &script]);
        c
    } else {
        let mut c = Command::new("pkexec");
        c.args(["sh", "-c", &script]);
        c
    };
    command.env("LC_ALL", "C");
    let mut values: Vec<(&str, String)> = fix.values.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    values.push(("id", fix.id.clone()));
    run_plain_job(app, step_text("fix", &values), command)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(id: &str, state: &str, values: &[(&str, &str)]) -> Check {
        Check { id: id.into(), state: state.into(), values: values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    fn ctx(session: &str) -> Context {
        Context {
            session_user: session.into(),
            groups: ["adm", "sudo", "audio", "video", "autologin", "input"].iter().map(|g| g.to_string()).collect(),
            zsh: true,
            pkexec: true,
        }
    }

    fn edition(codename: &str) -> Edition {
        crate::edition::load(codename).unwrap()
    }

    #[test]
    fn the_live_user_comes_first_and_the_others_wait_for_it() {
        let checks = [check("otherUsers", "warn", &[("users", "soplos")]), check("liveUser", "fail", &[("user", "liveuser")]), check("tool", "fail", &[("name", "rsync"), ("package", "rsync")])];
        let list = fixes(&edition("tyron"), &checks, &ctx("soplos"));
        let ids: Vec<&str> = list.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["liveUser", "packages"], "no removal of users while the live user is missing");
    }

    #[test]
    fn the_other_users_are_removed_only_from_the_session_of_the_live_user() {
        let checks = [check("otherUsers", "warn", &[("users", "soplos")])];
        let from_soplos = fixes(&edition("tyron"), &checks, &ctx("soplos"));
        assert_eq!(from_soplos[0].blocked.as_deref(), Some("loginAsLiveUser"));
        assert!(from_soplos[0].danger);
        let from_live = fixes(&edition("tyron"), &checks, &ctx("liveuser"));
        assert_eq!(from_live[0].blocked, None);
        assert_eq!(from_live[0].steps, [run(&["userdel", "-r", "soplos"])]);
    }

    #[test]
    fn the_live_user_is_made_as_in_the_vms_of_soplos() {
        let checks = [check("liveUser", "fail", &[("user", "liveuser")])];
        let tyron = fixes(&edition("tyron"), &checks, &ctx("soplos")).remove(0);
        // Only the groups that exist; Boro adds input (render does not exist here).
        assert_eq!(tyron.steps[0], run(&["useradd", "-m", "-s", "/usr/bin/zsh", "-G", "adm,sudo,audio,video,autologin", "liveuser"]));
        assert_eq!(tyron.steps[1], run(&["passwd", "-d", "liveuser"]));
        let boro = fixes(&edition("boro"), &checks, &ctx("soplos")).remove(0);
        assert_eq!(boro.steps[0], run(&["useradd", "-m", "-s", "/usr/bin/zsh", "-G", "adm,sudo,audio,video,autologin,input", "liveuser"]));
        // The rule of sudo is checked before it is put where sudo reads it.
        let text = script(&tyron.steps);
        let check_at = text.find("'visudo' '-cf' '/etc/sudoers.d/liveuser.new'").unwrap();
        let move_at = text.find("'mv' '/etc/sudoers.d/liveuser.new' '/etc/sudoers.d/liveuser'").unwrap();
        assert!(check_at < move_at);
        assert!(text.starts_with("set -e\n"));
    }

    #[test]
    fn what_the_builder_makes_by_itself_is_not_a_solution() {
        let checks = [check("tree", "warn", &[("path", "/home/iso")]), check("workDir", "warn", &[("path", "/home/live-build")])];
        assert!(fixes(&edition("tyron"), &checks, &ctx("liveuser")).is_empty());
    }

    #[test]
    fn missing_tools_are_installed_in_one_go() {
        let checks = [
            check("tool", "fail", &[("name", "rsync"), ("package", "rsync")]),
            check("grubPlatforms", "fail", &[("packages", "grub-pc-bin, grub-efi-amd64-bin")]),
            check("package", "warn", &[("name", "firmware-nvidia-graphics")]),
        ];
        let list = fixes(&edition("tyron"), &checks, &ctx("liveuser"));
        assert_eq!(list[0].id, "packages");
        assert_eq!(list[0].commands, ["env DEBIAN_FRONTEND=noninteractive apt-get install -y rsync grub-pc-bin grub-efi-amd64-bin"]);
        assert!(list[0].required);
        assert_eq!(list[1].id, "recommended");
        assert!(!list[1].required);
    }

    #[test]
    fn a_quote_inside_a_word_cannot_end_it() {
        assert_eq!(quote("it's"), r"'it'\''s'");
    }
}
