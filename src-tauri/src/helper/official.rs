// The build of an official ISO, as the scripts `gsettings`, `initrd` and `iso` of each edition
// did it, with the settings the user chose. It does not make, replace or clean anything of the
// tree of the ISO (/home/iso): it only puts in it the squashfs, and the kernel and the initrd
// when the user asks for them. It writes in /etc/skel only when the user asks for the settings
// of GNOME, and in the copy only what the scripts did and what the user chose.

use super::exec::Ctx;
use super::steps::{self, TREE_DIR, WORK_DIR};
use super::Event;
use crate::official::OfficialConfig;

/// The steps in order, each with the percentage the bar is at when it starts.
pub const STEPS: [(&str, u8); 6] = [("dconf", 0), ("skel", 2), ("initrd", 3), ("copy", 12), ("squashfs", 60), ("iso", 95)];

fn begin(ctx: &Ctx, id: &str) {
    let index = STEPS.iter().position(|(step, _)| *step == id).unwrap_or(0);
    ctx.emit(&Event::Step { id: id.into(), index, total: STEPS.len() });
    ctx.emit(&Event::Progress { percent: STEPS[index].1 });
}

pub fn build(ctx: &Ctx, c: &OfficialConfig) -> Result<(), String> {
    c.check()?;
    let kernel = steps::kernel_release();
    ctx.note(&format!("Official ISO of {}, version {}, from the machine as it is", c.codename, c.version));

    if c.dconf_to_skel {
        ctx.check_cancelled()?;
        begin(ctx, "dconf");
        steps::dconf_to_skel(ctx, &c.dconf_user)?;
        // What GNOME does not keep in dconf: the programs that open each kind of file, the
        // terminal, the shells... Without them a new user does not get what the live user has.
        if c.codename == "boro" && !c.skel_files.is_empty() {
            let home = steps::home_of(&c.dconf_user).unwrap_or_else(|| format!("/home/{}", c.dconf_user));
            steps::sync_skel(ctx, &c.skel_sync(true), &c.dconf_user, &home, "/etc/skel")?;
        }
    }
    if c.files_to_skel {
        ctx.check_cancelled()?;
        begin(ctx, "skel");
        let home = steps::home_of(&c.skel_user).unwrap_or_else(|| format!("/home/{}", c.skel_user));
        steps::sync_skel(ctx, &c.skel_sync(true), &c.skel_user, &home, "/etc/skel")?;
    }
    // The programs of GTK read the icons, the theme, the cursor and the font from dconf, in Sway
    // and also in Xfce and Plasma. It is saved the way of Boro (dumped, what belongs to this machine
    // taken out, compiled), after the files, so the compiled file is the one that stays.
    if c.codename != "boro" && c.files_to_skel {
        ctx.check_cancelled()?;
        // Tyron and Tyson do not have to have `dconf-cli`.
        if c.codename == "sway" || ctx.recording() || ctx.exists("/usr/bin/dconf") {
            steps::dconf_to_skel(ctx, &c.skel_user)?;
        } else {
            ctx.note("WARNING: dconf-cli is not installed: the dconf of /etc/skel goes as it is, with the icons and the theme it had");
        }
    }
    if c.make_initrd {
        ctx.check_cancelled()?;
        begin(ctx, "initrd");
        steps::initrd(ctx, &kernel)?;
    } else {
        ctx.note(&format!("The initrd and the kernel of {TREE_DIR}/boot are used as they are"));
    }
    ctx.check_cancelled()?;
    begin(ctx, "copy");
    copy(ctx, c, &kernel)?;
    ctx.check_cancelled()?;
    begin(ctx, "squashfs");
    squashfs(ctx, c)?;
    ctx.check_cancelled()?;
    begin(ctx, "iso");
    iso(ctx, c)?;
    ctx.emit(&Event::Progress { percent: 100 });
    Ok(())
}

/// Script `iso`: the copy of the system and what is done in it.
fn copy(ctx: &Ctx, c: &OfficialConfig, kernel: &str) -> Result<(), String> {
    if ctx.exists(WORK_DIR) {
        ctx.note(&format!("{WORK_DIR} is left from an earlier build: it is removed first"));
        ctx.remove(WORK_DIR)?;
    }
    ctx.run("mkdir", &["-p", WORK_DIR])?;
    ctx.mark_work_dir();
    let mut args: Vec<String> = ["-aAXv", "--ignore-errors", "--delete-excluded", "/", WORK_DIR].iter().map(|s| s.to_string()).collect();
    args.extend(c.excludes.iter().map(|r| format!("--exclude={r}")));
    args.extend(c.includes.iter().map(|r| format!("--include={r}")));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    ctx.note("rsync copies the system: it takes a few minutes");
    // 24: a file vanished while it was copied (a running system does that).
    ctx.run_quiet_allowing("rsync", &args, &[24])?;

    ctx.write(&format!("{WORK_DIR}/etc/hostname"), &format!("{}\n", c.hostname))?;

    for path in &c.cleanup {
        steps::remove_pattern(ctx, &format!("{WORK_DIR}{path}"))?;
    }

    // The live session carries no monitor of this machine: the files that describe them are in the
    // rules of rsync, and these have only a line or a block with their names.
    steps::clean_home(ctx, &crate::official::monitor_names(), &format!("{WORK_DIR}/home/{}", c.live_user))?;

    if c.dconf_to_live_user {
        let source = format!("{WORK_DIR}/etc/skel/.config/dconf");
        let parent = format!("{WORK_DIR}/home/{}/.config", c.live_user);
        let target = format!("{parent}/dconf");
        if !ctx.recording() && !ctx.exists(&format!("{source}/user")) {
            return Err(format!("{source}/user is not in the copy"));
        }
        ctx.run("mkdir", &["-p", &parent])?;
        ctx.run("cp", &["-a", &source, &format!("{parent}/")])?;
        let (uid, gid) = steps::ids_in_copy(&c.live_user).unwrap_or_else(|| (c.live_user.clone(), c.live_user.clone()));
        ctx.run("chown", &["-R", &format!("{uid}:{gid}"), &target])?;
        if !ctx.recording() && !steps::same_content(std::path::Path::new(&source), std::path::Path::new(&target)) {
            return Err(format!("{target} is not the same as {source}"));
        }
    }

    // The files the user wrote in the window go as they were written; the others are the ones
    // of the machine with the version of this ISO in them.
    let date = if c.release_date.is_empty() { crate::live_tree::today_utc() } else { c.release_date.clone() };
    for path in crate::edition::IDENTITY_PATHS {
        let target = format!("{WORK_DIR}{path}");
        if let Some(text) = c.identity.get(path) {
            let text = if text.is_empty() || text.ends_with('\n') { text.clone() } else { format!("{text}\n") };
            ctx.note(&format!("{path} is written as it was edited"));
            ctx.write(&target, &text)?;
            continue;
        }
        let Ok(current) = std::fs::read_to_string(&target) else { continue };
        let text = match crate::official::with_version(path, &current, &c.version, &date) {
            Ok(text) => text,
            Err(e) => {
                ctx.note(&format!("WARNING: {path} goes as it is: {e}"));
                continue;
            }
        };
        if text != current {
            ctx.note(&format!("{path} takes the version {}", c.version));
            ctx.write(&target, &text)?;
        }
    }

    if c.remove_builder {
        steps::remove_builder_from_copy(ctx)?;
    }

    // The links of the kernel, in the copy.
    let boot = format!("{WORK_DIR}/boot");
    ctx.run("ln", &["-sf", &format!("/boot/vmlinuz-{kernel}"), &format!("{boot}/vmlinuz")])?;
    ctx.run("ln", &["-sf", &format!("/boot/initrd.img-{kernel}"), &format!("{boot}/initrd.img")])?;

    if !ctx.recording() {
        for link in ["vmlinuz", "initrd.img"] {
            let path = format!("{boot}/{link}");
            if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(format!("the link {path} was not made"));
            }
        }
        if c.check_gdm && ctx.exists(&format!("{WORK_DIR}/usr/sbin/gdm3")) {
            let libraries = ctx.capture("chroot", &[WORK_DIR, "ldd", "/usr/sbin/gdm3"]).unwrap_or_default();
            if libraries.contains("not found") {
                let missing: Vec<&str> = libraries.lines().filter(|l| l.contains("not found")).collect();
                return Err(format!("gdm3 has broken dependencies: {}", missing.join("; ").trim()));
            }
        }
        if !ctx.exists(&format!("{WORK_DIR}/lib/firmware/intel-ucode")) && !ctx.exists(&format!("{WORK_DIR}/lib/firmware/amd-ucode")) {
            ctx.note("WARNING: no microcode in the copy");
        }
    }
    Ok(())
}

fn squashfs(ctx: &Ctx, c: &OfficialConfig) -> Result<(), String> {
    let file = format!("{TREE_DIR}/live/filesystem.squashfs");
    // An old one is removed first: mksquashfs would add to it.
    ctx.remove(&file)?;
    ctx.run("mkdir", &["-p", &format!("{TREE_DIR}/live")])?;
    let processors = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).to_string();
    ctx.note("mksquashfs compresses the copy: it takes several minutes");
    ctx.run_progress("mksquashfs", &[WORK_DIR, &file, "-comp", &c.compression, "-processors", &processors, "-percentage"], STEPS[4].1, STEPS[5].1)?;
    if !ctx.recording() && std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0) == 0 {
        return Err(format!("{file} was not made"));
    }
    ctx.remove(WORK_DIR)?;
    ctx.forget_work_dir();
    Ok(())
}

fn iso(ctx: &Ctx, c: &OfficialConfig) -> Result<(), String> {
    let path = c.iso_path();
    ctx.run("mkdir", &["-p", c.output_dir.trim_end_matches('/')])?;
    ctx.note("grub-mkrescue makes the ISO from the tree as it is");
    ctx.run_quiet("grub-mkrescue", &["-V", &c.volume_id, "-o", &path, &format!("{TREE_DIR}/")])?;
    ctx.remove(&format!("{TREE_DIR}/live/filesystem.squashfs"))?;
    ctx.run("chown", &[&format!("{0}:{0}", c.owner), &path])?;
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if !ctx.recording() && size == 0 {
        return Err(format!("{path} was not made"));
    }
    ctx.note(&format!("The ISO is {path} ({size} bytes)"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::exec::one_line;
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn record(c: &OfficialConfig) -> Vec<String> {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&seen);
        let ctx = Ctx::recorder(Box::new(move |event| {
            if let Event::Log { line } = event {
                sink.borrow_mut().push(one_line(line));
            }
        }));
        build(&ctx, c).unwrap();
        let out = seen.borrow().clone();
        out
    }

    fn config(codename: &str) -> OfficialConfig {
        let mut c = crate::official::defaults(codename).unwrap();
        c.version = "2027.01".into();
        c
    }

    /// The rule of this section: the tree of the ISO, /etc/skel, the identity and the home of the
    /// live user are the user's. Whatever is written or removed, and where.
    fn touched(lines: &[String]) -> Vec<String> {
        lines
            .iter()
            .filter(|l| l.starts_with("> ") || l.starts_with("~ ") || l.starts_with("+ ") || l.starts_with("$ rm ") || l.starts_with("$ cp ") || l.starts_with("$ ln ") || l.starts_with("$ dconf compile") || l.starts_with("$ mkdir"))
            .cloned()
            .collect()
    }

    #[test]
    fn the_tree_of_the_iso_is_never_written_but_for_the_squashfs_and_the_boot_files() {
        for codename in crate::official::OFFICIAL {
            let lines = record(&config(codename));
            for line in touched(&lines) {
                if !line.contains(TREE_DIR) || line.contains(WORK_DIR) {
                    continue;
                }
                let allowed = line.contains(&format!("{TREE_DIR}/live/filesystem.squashfs"))
                    || line == format!("$ mkdir -p {TREE_DIR}/live")
                    || line == format!("$ mkdir -p {TREE_DIR}/boot")
                    || line.starts_with("$ cp /boot/vmlinuz-")
                    || line.starts_with("$ chmod")
                    || line.starts_with("$ chown");
                assert!(allowed, "{codename}: {line}");
            }
            assert!(!lines.iter().any(|l| l.contains("grub.cfg") && l.starts_with("> ")), "{codename}");
        }
    }

    #[test]
    fn without_the_initrd_nothing_of_boot_is_touched() {
        let mut c = config("tyron");
        c.make_initrd = false;
        let lines = record(&c);
        assert!(!lines.iter().filter(|l| !l.starts_with("# ")).any(|l| l.contains("dracut") || l.contains(&format!("{TREE_DIR}/boot"))));
    }

    #[test]
    fn boro_saves_the_files_of_the_home_with_its_dconf() {
        let mut boro = config("boro");
        let copied = "$ cp -a --no-preserve=ownership /home/liveuser/.config/mimeapps.list /etc/skel/.config/mimeapps.list";
        assert!(record(&boro).iter().any(|l| l == copied));
        boro.dconf_to_skel = false;
        assert!(!record(&boro).iter().any(|l| l.starts_with("$ cp") && l.contains("/etc/skel/") && !l.contains(WORK_DIR)));
    }

    #[test]
    fn the_others_save_the_dconf_of_the_user_like_boro_after_their_files() {
        for codename in ["tyron", "tyson", "sway"] {
            let mut sway = config(codename);
            let lines = record(&sway);
            let compile = lines.iter().position(|l| l.starts_with("$ dconf compile /etc/skel/.config/dconf/user")).expect("dconf is compiled");
            let last_file = lines.iter().rposition(|l| l.starts_with("$ cp -a --no-preserve=ownership /home/liveuser/")).expect("files are copied");
            assert!(compile > last_file);
            assert!(lines.iter().any(|l| l == "$ runuser -u liveuser -- env HOME=/home/liveuser dconf dump /"));
            sway.files_to_skel = false;
            assert!(!record(&sway).iter().any(|l| l.contains("dconf")));
        }
    }

    #[test]
    fn the_skel_and_the_live_home_are_touched_only_when_the_user_asks() {
        for codename in ["tyron", "tyson"] {
            let mut c = config(codename);
            let lines = record(&c);
            assert!(lines.iter().any(|l| l.starts_with("$ cp -a --no-preserve=ownership /home/liveuser/.bashrc /etc/skel/.bashrc")), "{codename}");
            c.files_to_skel = false;
            let lines = record(&c);
            for line in touched(&lines) {
                assert!(!line.contains("/etc/skel") || line.contains(WORK_DIR) && line.starts_with("$ rm "), "{codename}: {line}");
            }
            assert!(!lines.iter().any(|l| l.starts_with("$ cp") && l.contains("/home/liveuser")), "{codename}");
        }
        let mut boro = config("boro");
        let lines = record(&boro);
        assert!(lines.iter().any(|l| l.starts_with("$ dconf compile /etc/skel/.config/dconf/user")));
        boro.dconf_to_skel = false;
        boro.dconf_to_live_user = false;
        let lines = record(&boro);
        for line in touched(&lines) {
            assert!(!line.contains("/etc/skel") || line.starts_with("$ rm "), "{line}");
            assert!(!line.contains("dconf"), "{line}");
        }
    }

    /// The names of the monitors go out of the copy in the four editions, and never of the machine.
    #[test]
    fn the_monitors_are_taken_out_of_the_copy_only() {
        for codename in crate::official::OFFICIAL {
            let lines = record(&config(codename));
            for rule in crate::official::monitor_names() {
                let cleaned: Vec<&String> = lines.iter().filter(|l| l.starts_with("~ ") && l.contains("/home/liveuser/") && l.contains(&rule.path)).collect();
                assert_eq!(cleaned.len(), 1, "{codename}: {}", rule.path);
                assert!(cleaned[0].starts_with(&format!("~ {WORK_DIR}/home/liveuser/")), "{codename}: {}", cleaned[0]);
            }
            assert!(!lines.iter().any(|l| l.starts_with("$ rm ") && (l.contains("monitors.xml") || l.contains("kwinoutputconfig"))), "{codename}");
        }
    }

    #[test]
    fn the_identity_is_written_only_as_the_user_wrote_it() {
        let mut c = config("tyron");
        let lines = record(&c);
        assert!(!lines.iter().any(|l| l.starts_with("> ") && (l.contains("os-release") || l.contains("lsb-release") || l.contains("issue") || l.contains("metainfo"))));
        assert!(!lines.iter().any(|l| l.starts_with("$ ln") && l.contains("os-release")));
        c.identity.insert("/etc/issue".into(), "Soplos Linux Tyron 2027.01".into());
        let lines = record(&c);
        let written: Vec<&String> = lines.iter().filter(|l| l.starts_with("> ") && l.contains(WORK_DIR) && !l.contains("/etc/hostname")).collect();
        assert_eq!(written.len(), 1, "{written:?}");
        assert!(written[0].starts_with(&format!("> {WORK_DIR}/etc/issue")));
    }

    #[test]
    fn the_choices_of_the_user_change_the_commands() {
        let mut c = config("tyson");
        c.excludes.push("/home/*/Vídeos".into());
        c.cleanup.push("/home/liveuser/.config/mine".into());
        c.compression = "zstd".into();
        c.hostname = "soplos-tyson".into();
        c.iso_name = "tyson-{version}-final.iso".into();
        c.output_dir = "/home/liveuser/ISOs".into();
        c.remove_builder = false;
        let lines = record(&c);
        let rsync = lines.iter().find(|l| l.starts_with("$ rsync")).unwrap();
        assert!(rsync.contains("'--exclude=/home/*/Vídeos'") || rsync.contains("--exclude=/home/*/Vídeos"), "{rsync}");
        assert!(lines.iter().any(|l| l == &format!("$ rm -rf {WORK_DIR}/home/liveuser/.config/mine")));
        assert!(lines.iter().any(|l| l.starts_with("$ mksquashfs") && l.contains("-comp zstd")));
        assert!(lines.iter().any(|l| l.starts_with(&format!("> {WORK_DIR}/etc/hostname")) && l.contains("soplos-tyson")));
        assert!(lines.iter().any(|l| l.contains("grub-mkrescue") && l.contains("-o /home/liveuser/ISOs/tyson-2027.01-final.iso")));
        assert!(!lines.iter().any(|l| l.contains("dpkg") && l.contains("--purge")));
    }

    /// The plan as the window sends it (`start_official_build`) is read by the helper and the
    /// whole build runs from it.
    #[test]
    fn the_plan_of_the_window_runs_the_official_build() {
        for codename in crate::official::OFFICIAL {
            let config = config(codename);
            let text = serde_json::json!({ "edition": codename, "official": config }).to_string();
            let plan: super::super::plan::Plan = serde_json::from_str(&text).unwrap();
            assert_eq!(plan.official.as_ref(), Some(&config));
            let seen = Rc::new(RefCell::new(Vec::new()));
            let sink = Rc::clone(&seen);
            let ctx = Ctx::recorder(Box::new(move |event| {
                if let Event::Log { line } = event {
                    sink.borrow_mut().push(one_line(line));
                }
            }));
            super::super::execute(&plan, &ctx).unwrap();
            assert!(seen.borrow().iter().any(|l| l.starts_with("$ grub-mkrescue")), "{codename}");
            assert!(!seen.borrow().iter().any(|l| (l.starts_with("+ ") || l.starts_with("~ ") || l.starts_with("> ")) && l.contains(TREE_DIR)), "{codename}: the tree was touched");
        }
        // A plan that names one edition and carries the settings of another is refused.
        let text = serde_json::json!({ "edition": "boro", "official": config("tyron") }).to_string();
        let plan: super::super::plan::Plan = serde_json::from_str(&text).unwrap();
        assert!(super::super::execute(&plan, &Ctx::recorder(Box::new(|_| {}))).is_err());
    }

    #[test]
    fn the_commands_are_the_ones_of_the_scripts() {
        let lines = record(&config("tyron"));
        assert!(lines.iter().any(|l| l.starts_with("$ rsync -aAXv --ignore-errors --delete-excluded / /home/live-build --exclude=/dev/*")));
        assert!(lines.iter().any(|l| l.starts_with("$ grub-mkrescue -V soplos-linux-live -o /home/liveuser/soplos-linux-tyron-2027.01.iso /home/iso/")));
        assert!(lines.iter().any(|l| l.starts_with("$ mksquashfs /home/live-build /home/iso/live/filesystem.squashfs -comp xz -processors")));
        assert!(lines.iter().any(|l| l == "$ rm -rf /home/live-build/home/liveuser/.local/share/xfce4/clipman"));
        assert!(lines.iter().any(|l| l == "$ chown liveuser:liveuser /home/liveuser/soplos-linux-tyron-2027.01.iso"));
    }
}
