// The steps of the build, written from the scripts the ISOs were made with
// until now (`initrd`, `iso` and `gsettings`, in the folder of each edition).
// All of them run for real, in order, and the build stops at the first one that
// fails or is cancelled.
//
// The builder touches the system it runs on only where the build needs it: the
// tree of the ISO (TREE_DIR), the copy (WORK_DIR), the ISO itself and, in the step
// of the settings of the desktop, /etc/skel of this system, as the script
// `gsettings` did. Everything else is done in the copy: what the scripts of Boro
// did on the host (links in /boot, removing ~/.mozilla and the clipboard history of
// the live user) is done there, and what is cleaned is cleaned in the copy.

use super::exec::Ctx;
use super::Event;
use crate::edition::Edition;
use crate::live_tree;
use std::collections::{BTreeMap, BTreeSet};

/// Where the copy of the system is made, and where the tree of the ISO is.
pub const WORK_DIR: &str = "/home/live-build";
pub const TREE_DIR: &str = "/home/iso";

/// The steps in order, each with the percentage the bar is at when it starts.
pub const STEPS: [(&str, u8); 8] = [
    ("tree", 0),
    ("skel", 4),
    ("initrd", 10),
    ("copy", 20),
    ("cleanup", 70),
    ("squashfs", 76),
    ("iso", 92),
    ("finish", 99),
];

// The initrd of the live session (script `initrd`). It is big on purpose: it
// carries what the live session needs to start on any hardware.
pub const STORAGE_DRIVERS: &str = "nvme nvme-core ahci sd_mod usb_storage uas xhci_hcd ehci_hcd ohci_hcd uhci_hcd sr_mod cdrom";
pub const GPU_DRIVERS: &str = "i915 amdgpu radeon nouveau xe drm drm_kms_helper ttm gpu-sched qxl virtio-gpu vmwgfx bochs cirrus-qemu";
pub const INPUT_DRIVERS: &str = "hid_generic usbhid";
pub const FIRMWARE_DIRS: [&str; 5] =
    ["/lib/firmware/amdgpu", "/lib/firmware/intel", "/lib/firmware/radeon", "/lib/firmware/intel-ucode", "/lib/firmware/amd-ucode"];
const DRACUT_OMIT: &str = "iscsi fcoe fcoe-uefi multipath livenet";
const DRACUT_ADD: &str = "kernel-modules rootfs-block resume udev-rules base dmsquash-live dm usrmount plymouth";
const DRACUT_INSTALL: &str = "modprobe lsblk blkid findmnt";
const KERNEL_CMDLINE: &str = "rd.live.overlay.overlayfs=1 splash quiet rd.driver.pre=amdgpu,i915,nouveau,radeon,qxl,virtio-gpu";
const CRITICAL_MODULES: [&str; 7] = ["dmsquash-live", "plymouth", "amdgpu", "i915", "nvme", "vmwgfx", "virtio-gpu"];

/// The kernel the system runs, as `uname -r` says.
pub fn kernel_release() -> String {
    std::fs::read_to_string("/proc/sys/kernel/osrelease").map(|s| s.trim().to_string()).unwrap_or_else(|_| "unknown".into())
}

fn begin(ctx: &Ctx, id: &str) {
    let index = STEPS.iter().position(|(step, _)| *step == id).unwrap_or(0);
    ctx.emit(&Event::Step { id: id.into(), index, total: STEPS.len() });
    ctx.emit(&Event::Progress { percent: STEPS[index].1 });
}

/// The build: every step in order, until one fails or is cancelled. `date` is the date of the
/// release (`2027-01-15`); `desktop_user` is the user whose settings of the desktop are saved
/// to /etc/skel.
pub fn build(
    ctx: &Ctx,
    edition: &Edition,
    version: &str,
    date: &str,
    desktop_user: &str,
    identity: &BTreeMap<String, String>,
) -> Result<(), String> {
    let kernel = kernel_release();
    let mut iso_path = String::new();
    for (id, _) in STEPS {
        ctx.check_cancelled()?;
        begin(ctx, id);
        match id {
            "tree" => tree(ctx, edition, version, TREE_DIR)?,
            "skel" => skel(ctx, edition, desktop_user)?,
            "initrd" => initrd(ctx, &kernel)?,
            "copy" => copy(ctx, edition, version, date, identity, &kernel)?,
            "cleanup" => cleanup(ctx, edition)?,
            "squashfs" => squashfs(ctx)?,
            "iso" => iso_path = iso(ctx, edition, version)?,
            "finish" => finish(ctx, &iso_path)?,
            other => return Err(format!("the step '{other}' has no code")),
        }
    }
    ctx.emit(&Event::Progress { percent: 100 });
    Ok(())
}

// --- 1. The tree of the ISO ---------------------------------------------------

/// Makes the tree of the ISO. Every file the program carries is written, and the one that
/// is there with another content is replaced (a tree of an earlier build, or one edited
/// by hand, never stays); the files that carry the name of the edition are written again,
/// because they follow the edition and the version. What the program does not know, and
/// the kernel and the initrd (the initrd step), is not touched.
fn tree(ctx: &Ctx, edition: &Edition, version: &str, root: &str) -> Result<(), String> {
    if ctx.exists(root) {
        ctx.note(&format!("{root} exists: the files of the program are written over it"));
    } else {
        ctx.note(&format!("{root} does not exist: the builder makes it"));
    }
    let generated = live_tree::generated(edition, version, &live_tree::now_utc());

    // Every folder the files need, in one command.
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    dirs.insert(root.to_string());
    for path in live_tree::STATIC_FILES.iter().map(|(p, _)| *p).chain(generated.iter().map(|g| g.path)) {
        if let Some(parent) = std::path::Path::new(path).parent().and_then(|p| p.to_str()).filter(|p| !p.is_empty()) {
            dirs.insert(format!("{root}/{parent}"));
        }
    }
    dirs.extend(live_tree::EMPTY_DIRS.iter().map(|d| format!("{root}/{d}")));
    let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
    let mut args = vec!["-p"];
    args.extend(dirs);
    ctx.run("mkdir", &args)?;

    for (path, bytes) in live_tree::STATIC_FILES {
        let target = format!("{root}/{path}");
        match std::fs::read(&target) {
            Ok(current) if current == *bytes && !ctx.recording() => ctx.log(&format!("= {target}  (the same)")),
            Ok(_) if path.starts_with("boot/grub/themes/") && !ctx.recording() => {
                ctx.log(&format!("= {target}  (kept)"));
            }
            Ok(_) if !ctx.recording() => ctx.replace_bytes(&target, bytes)?,
            _ => ctx.write_bytes(&target, bytes)?,
        }
    }
    for file in &generated {
        let target = format!("{root}/{}", file.path);
        if file.path.starts_with("boot/grub/themes/") && std::path::Path::new(&target).exists() && !ctx.recording() {
            ctx.log(&format!("= {target}  (kept)"));
            continue;
        }
        ctx.write(&target, &file.text)?;
    }
    ctx.note("boot/vmlinuz and boot/initrd.img are made by the initrd step");
    Ok(())
}

// --- 2. The settings of the desktop to /etc/skel ------------------------------------

/// The keys the script `gsettings` took out of the dump of dconf: the keyboard (the
/// installer's choice is respected), the histories and the notifications, and the
/// region and the languages (left blank).
const DCONF_DROPPED: [&str; 20] = [
    "sources=",
    "mru-sources=",
    "xkb-options=",
    "recent-files=",
    "file-history=",
    "history-search-for=",
    "last-folder-path=",
    "connection-history=",
    "saved-view=",
    "window-position=",
    "window-size=",
    "notification-list=",
    "region=",
    "languages=",
    // Of Mousepad and the text editors, and the keyboard of ibus.
    "search-history=",
    "replace-history=",
    "session=[",
    "command-history=",
    "last-save-directory=",
    "preload-engines=",
];
const DCONF_SYNC_KEY: &str = "panel-element-positions-monitors-sync=";
const DCONF_DASH_SECTION: &str = "[org/gnome/shell/extensions/dash-to-panel]";

/// `'Virtual-1'`, `"Virtual-2"`, `'VMware Virtual SVGA...'` and `'unknown-unknown'`
/// are the names of the monitors of a virtual machine: they all become `'0'`.
fn replace_monitor_ids(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    'scan: while !rest.is_empty() {
        for quote in ['\'', '"'] {
            if let Some(after) = rest.strip_prefix(quote) {
                let end = after.find(quote);
                let is_monitor = |name: &str| {
                    let virtual_n = name.strip_prefix("Virtual-").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
                    virtual_n || name.starts_with("VMware Virtual SVGA") || name == "unknown-unknown"
                };
                if let Some(end) = end.filter(|&e| is_monitor(&after[..e])) {
                    out.push(quote);
                    out.push('0');
                    out.push(quote);
                    rest = &after[end + 1..];
                    continue 'scan;
                }
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// The dump of dconf of the user, ready to be the settings of a new one (the rules of the
/// script `gsettings`): the monitors of the virtual machine become `0`, Dash to Panel
/// keeps its panels in sync, and the keyboard, the histories and the locale go out.
pub fn dconf_clean(dump: &str) -> String {
    let has_sync = dump.lines().any(|l| l.contains(DCONF_SYNC_KEY));
    let mut out = String::new();
    let mut in_locale = false;
    for raw in dump.lines() {
        // The section [system/locale], up to the first blank line.
        if in_locale {
            in_locale = !raw.trim().is_empty();
            continue;
        }
        if raw.starts_with("[system/locale]") {
            in_locale = true;
            continue;
        }
        if DCONF_DROPPED.iter().any(|key| raw.starts_with(key)) {
            continue;
        }
        let mut line = replace_monitor_ids(raw);
        if let Some(at) = line.find(DCONF_SYNC_KEY) {
            line = format!("{}{DCONF_SYNC_KEY}true", &line[..at]);
        }
        out.push_str(&line);
        out.push('\n');
        if !has_sync && line.starts_with(DCONF_DASH_SECTION) {
            out.push_str(&format!("{DCONF_SYNC_KEY}true\n"));
        }
    }
    out
}

/// The home folder of a user, from /etc/passwd.
pub(crate) fn home_of(user: &str) -> Option<String> {
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().filter_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() >= 6 && f[0] == user).then(|| f[5].to_string())
    }).next()
}

// --- The skel by files: Xfce and Plasma ------------------------------------------------------

/// How much of a line of an XML file opens or closes a `<property>`: a property that closes
/// on its own line changes nothing.
fn property_depth(line: &str) -> i32 {
    let t = line.trim();
    if t.starts_with("<property ") {
        if t.ends_with("/>") { 0 } else { 1 }
    } else if t.starts_with("</property>") {
        -1
    } else {
        0
    }
}

/// A file of the skel after the rule took out of it what belongs to the machine: the lines that
/// have one of the texts, and the `<property>` blocks whose name begins with one of the names.
pub fn skel_clean(text: &str, rule: &crate::edition::SkelClean) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut depth = 0;
    for line in text.lines() {
        if depth > 0 {
            depth += property_depth(line);
            continue;
        }
        let t = line.trim_start();
        if rule.drop_property_blocks.iter().any(|name| t.starts_with(&format!("<property name=\"{name}"))) {
            depth = property_depth(line).max(0);
            continue;
        }
        if rule.drop_lines_containing.iter().any(|piece| line.contains(piece.as_str())) {
            continue;
        }
        out.push(line);
    }
    let mut result = out.join("\n");
    if text.ends_with('\n') {
        result.push('\n');
    }
    result
}

/// The settings of the desktop go from the home of the user to the skel, file by file, for the
/// desktops that have no dump of their own (Xfce, Plasma). Only the allowed list is taken, as
/// it is in the edition; what is in the home and not in the list is not touched. What is taken
/// is copied with the links as links and the owner of the skel (root, not the user of the
/// session), and then cleaned of what belongs to the machine. Home and skel are parameters so a
/// test works in folders of its own.
pub(crate) fn sync_skel(ctx: &Ctx, skel: &crate::edition::SkelSync, who: &str, home: &str, skel_root: &str) -> Result<(), String> {
    let mut missing: Vec<&str> = Vec::new();
    for path in &skel.sync {
        let (from, to) = (format!("{home}/{path}"), format!("{skel_root}/{path}"));
        let kind = std::fs::symlink_metadata(&from).ok();
        if kind.is_none() && !ctx.recording() {
            missing.push(path);
            continue;
        }
        let parent = std::path::Path::new(&to).parent().and_then(|p| p.to_str()).unwrap_or(skel_root).to_string();
        ctx.run("mkdir", &["-p", &parent])?;
        if kind.is_some_and(|m| m.is_dir()) {
            ctx.run("mkdir", &["-p", &to])?;
            ctx.run("cp", &["-a", "--no-preserve=ownership", &format!("{from}/."), &format!("{to}/")])?;
        } else {
            ctx.run("cp", &["-a", "--no-preserve=ownership", &from, &to])?;
        }
    }
    if !missing.is_empty() {
        ctx.note(&format!("WARNING: {} of the allowed files are not in the home of {who}; the skel keeps what it has:", missing.len()));
        for path in &missing {
            ctx.log(&format!("    {path}"));
        }
    }
    for rule in &skel.clean {
        let target = format!("{skel_root}/{}", rule.path);
        if ctx.recording() {
            ctx.log(&format!("~ {target}: what belongs to the machine is taken out"));
            continue;
        }
        let Ok(current) = std::fs::read_to_string(&target) else { continue };
        let cleaned = skel_clean(&current, rule);
        if cleaned != current {
            ctx.note(&format!("{} lines of {} belong to the machine and go out", current.lines().count() - cleaned.lines().count(), rule.path));
            ctx.write_quiet(&target, &cleaned)?;
        }
    }
    for link in &skel.links {
        let at = format!("{skel_root}/{}", link.path);
        let parent = std::path::Path::new(&at).parent().and_then(|p| p.to_str()).unwrap_or(skel_root).to_string();
        ctx.run("mkdir", &["-p", &parent])?;
        ctx.run("ln", &["-sfn", &link.target, &at])?;
        if !ctx.recording() && !ctx.exists(&link.target) {
            ctx.note(&format!("WARNING: {} points to {}, which this system does not have", link.path, link.target));
        }
    }
    ctx.note(&format!("{} files of the home of {who} saved to {skel_root}", skel.sync.len() - missing.len()));
    Ok(())
}

/// Script `gsettings`: dump the settings of the user, take out what belongs to
/// this machine, and compile them to /etc/skel. Only GNOME has a way for now; for the
/// others the settings are saved by hand before building, as until now.
fn skel(ctx: &Ctx, edition: &Edition, desktop_user: &str) -> Result<(), String> {
    if edition.desktop.skel_export == "sync" {
        if desktop_user.is_empty() && !ctx.recording() {
            return Err("there is no user to take the settings of the desktop from".into());
        }
        let who = if desktop_user.is_empty() { "<user>" } else { desktop_user };
        let home = home_of(who).unwrap_or_else(|| format!("/home/{who}"));
        return sync_skel(ctx, &edition.desktop.skel, who, &home, "/etc/skel");
    }
    if edition.desktop.skel_export != "gnome-dconf" {
        ctx.note(&format!("Saving the settings of the desktop to /etc/skel is not available yet for {}", edition.desktop.id));
        ctx.note("They are taken as they are in /etc/skel: save them by hand before building, as until now");
        return Ok(());
    }
    dconf_to_skel(ctx, desktop_user)
}

/// Script `gsettings` of Boro: the settings of GNOME of a user, cleaned of what belongs to
/// this machine, compiled to /etc/skel/.config/dconf/user.
pub(crate) fn dconf_to_skel(ctx: &Ctx, desktop_user: &str) -> Result<(), String> {
    if desktop_user.is_empty() && !ctx.recording() {
        return Err("there is no user to take the settings of the desktop from".into());
    }
    let (tmp, db) = ("/tmp/dconf_build", "/tmp/dconf_build/db.d");
    let (skel_dir, skel_file) = ("/etc/skel/.config/dconf", "/etc/skel/.config/dconf/user");
    let who = if desktop_user.is_empty() { "<user>" } else { desktop_user };

    ctx.remove(tmp)?;
    ctx.run("mkdir", &["-p", db])?;
    // dconf reads the file of the user, so the home of that user is set: the helper is root.
    let home_var = format!("HOME={}", home_of(who).unwrap_or_else(|| format!("/home/{who}")));
    let dump = ctx.capture("runuser", &["-u", who, "--", "env", &home_var, "dconf", "dump", "/"])?;
    if dump.trim().is_empty() && !ctx.recording() {
        return Err(format!("the settings of the desktop of {who} are empty: is this the user of the session?"));
    }
    let cleaned = dconf_clean(&dump);
    ctx.note(&format!("{} lines of settings of {who}, {} after taking out what belongs to this machine", dump.lines().count(), cleaned.lines().count()));
    ctx.write_quiet(&format!("{db}/00-settings"), &cleaned)?;

    // The schemas of the extensions installed for the whole system; one that does not compile is not fatal.
    let extensions = "/usr/share/gnome-shell/extensions";
    let mut schemas: Vec<String> = std::fs::read_dir(extensions)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| format!("{}/schemas", e.path().display()))
        .filter(|p| ctx.exists(p))
        .collect();
    schemas.sort();
    if schemas.is_empty() {
        ctx.note(&format!("no schemas of extensions under {extensions}"));
    }
    for dir in &schemas {
        if !ctx.try_run("glib-compile-schemas", &[dir]) {
            ctx.note(&format!("WARNING: the schemas in {dir} did not compile"));
        }
    }

    ctx.run("mkdir", &["-p", skel_dir])?;
    ctx.run("dconf", &["compile", skel_file, db])?;
    ctx.run("chmod", &["644", skel_file])?;
    ctx.run("chmod", &["755", skel_dir])?;
    if !ctx.recording() && std::fs::metadata(skel_file).map(|m| m.len()).unwrap_or(0) == 0 {
        return Err(format!("{skel_file} was not made"));
    }
    ctx.remove(tmp)?;
    if dump.contains("dash-to-panel") {
        ctx.note("Dash to Panel must be installed under /usr/share/gnome-shell/extensions");
    }
    Ok(())
}

// --- 3. The initrd of the live session -----------------------------------------------

/// Script `initrd`: the initrd and the kernel of the live session go to the tree.
pub(crate) fn initrd(ctx: &Ctx, kernel: &str) -> Result<(), String> {
    let source = format!("/boot/vmlinuz-{kernel}");
    let boot = format!("{TREE_DIR}/boot");
    let initrd = format!("{boot}/initrd.img");
    let vmlinuz = format!("{boot}/vmlinuz");
    ctx.note(&format!("Kernel in use: {kernel}"));
    if !ctx.recording() && !ctx.exists(&source) {
        return Err(format!("{source} is not there"));
    }
    ctx.run("mkdir", &["-p", &boot])?;

    // Only the firmware folders this system has are included.
    let mut includes: Vec<&str> = Vec::new();
    for dir in FIRMWARE_DIRS {
        if ctx.exists(dir) {
            includes.extend(["--include", dir, dir]);
        } else {
            ctx.note(&format!("firmware not found: {dir}"));
        }
    }
    let all_drivers = format!("{STORAGE_DRIVERS} {GPU_DRIVERS} {INPUT_DRIVERS}");
    let mut args = vec![
        "--force",
        "--no-hostonly",
        "--omit",
        DRACUT_OMIT,
        "--add",
        DRACUT_ADD,
        "--add-drivers",
        all_drivers.as_str(),
        "--install",
        DRACUT_INSTALL,
    ];
    args.extend(includes);
    args.extend(["--kernel-cmdline", KERNEL_CMDLINE, "-v", initrd.as_str(), kernel]);
    ctx.note("dracut makes the initrd of the live session: it takes a few minutes");
    ctx.run_quiet("dracut", &args)?;

    ctx.run("cp", &[&source, &vmlinuz])?;
    ctx.run("chmod", &["644", &initrd, &vmlinuz])?;
    ctx.run("chown", &["root:root", &initrd, &vmlinuz])?;

    if !ctx.recording() {
        let size = std::fs::metadata(&initrd).map(|m| m.len()).unwrap_or(0);
        if size == 0 {
            return Err(format!("{initrd} was not made"));
        }
        ctx.note(&format!("initrd.img: {} MB", size / 1_000_000));
        // A module that is not there is a warning, as in the script: it may be built into the kernel.
        let listing = ctx.capture("lsinitrd", &[&initrd]).unwrap_or_default();
        if listing.is_empty() {
            ctx.note("WARNING: lsinitrd gave nothing: the content of the initrd was not checked");
        } else {
            for module in CRITICAL_MODULES {
                if !listing.contains(module) {
                    ctx.note(&format!("WARNING: module {module} not found in the initrd (it may be normal)"));
                }
            }
            // Turing and newer need the GSP firmware of NVIDIA inside the initrd.
            if !listing.contains("tu102/gsp/gsp-") {
                ctx.note("WARNING: the GSP firmware of NVIDIA is not in the initrd: install firmware-nvidia-graphics");
            }
        }
    }
    Ok(())
}

// --- 4. The copy of the system ----------------------------------------------------------

/// Script `iso`: rsync of / to the work folder, the host name and the links of the kernel.
fn copy(ctx: &Ctx, edition: &Edition, version: &str, date: &str, identity: &BTreeMap<String, String>, kernel: &str) -> Result<(), String> {
    // What an earlier build left is not mixed with this one.
    if ctx.exists(WORK_DIR) {
        ctx.note(&format!("{WORK_DIR} exists from an earlier build: it is removed first"));
        ctx.remove(WORK_DIR)?;
    }
    ctx.run("mkdir", &["-p", WORK_DIR])?;
    ctx.mark_work_dir();
    let filters = edition.rsync_filters();
    let mut args = vec!["-aAXv", "--ignore-errors", "--delete-excluded", "/", WORK_DIR];
    args.extend(filters.iter().map(String::as_str));
    ctx.note("rsync copies the system: it takes a few minutes, and what it copies is in the log file");
    // 24: a file vanished while it was copied (a running system does that).
    ctx.run_quiet_allowing("rsync", &args, &[24])?;
    remove_builder_from_copy(ctx)?;

    ctx.write(&format!("{WORK_DIR}/etc/hostname"), &format!("{}\n", edition.iso.hostname))?;

    // The identity of the system carries the version of this build. The package
    // soplos-release brings these files with the version it was made for, so they are
    // always written in the copy (never on this system): an ISO of 2027.01 is made from
    // a system that still says 2026.12. The user can edit any of them in the window: what
    // came edited is written as it is, and the others are made from the edition, the
    // version and the date. The metainfo that declares the distribution is the file of this
    // system with the releases replaced by the one of this build.
    ctx.note(&format!("The identity files (os-release, lsb-release, issue, metainfo) are written in the copy with the version {version}"));
    let mut files: Vec<(String, String)> = edition.identity_files(version).into_iter().map(|(path, text)| (format!("/{path}"), text)).collect();
    let metainfo_path = crate::edition::IDENTITY_PATHS[4];
    if identity.contains_key(metainfo_path) {
        files.push((metainfo_path.to_string(), String::new()));
    } else {
        let existing = if ctx.recording() { None } else { std::fs::read_to_string(format!("{WORK_DIR}{metainfo_path}")).ok() };
        if existing.is_none() && !ctx.recording() {
            ctx.note("this system has no metainfo of the distribution: the builder writes the base one");
        }
        files.push((metainfo_path.to_string(), crate::edition::metainfo_with_release(existing.as_deref(), version, date)?));
    }
    for (path, generated) in files {
        let text = match identity.get(&path) {
            Some(mine) => {
                ctx.note(&format!("{path} is written as it was edited"));
                // A file ends with a line break.
                if mine.is_empty() || mine.ends_with('\n') { mine.clone() } else { format!("{mine}\n") }
            }
            None => generated,
        };
        ctx.write(&format!("{WORK_DIR}{path}"), &text)?;
    }
    ctx.run("ln", &["-sf", "/usr/lib/os-release", &format!("{WORK_DIR}/etc/os-release")])?;

    // The links are made in the copy, never in the /boot of this system.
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
        // The session manager must have all its libraries, or the live session does not start.
        if edition.display_manager.starts_with("gdm") {
            let binary = "/usr/sbin/gdm3";
            if ctx.exists(&format!("{WORK_DIR}{binary}")) {
                let libraries = ctx.capture("chroot", &[WORK_DIR, "ldd", binary]).unwrap_or_default();
                if libraries.contains("not found") {
                    let missing: Vec<&str> = libraries.lines().filter(|l| l.contains("not found")).collect();
                    return Err(format!("{binary} has broken dependencies: {}", missing.join("; ").trim()));
                }
            }
        }
        if !ctx.exists(&format!("{WORK_DIR}/lib/firmware/intel-ucode")) && !ctx.exists(&format!("{WORK_DIR}/lib/firmware/amd-ucode")) {
            ctx.note("WARNING: no microcode in the copy");
        }
    }
    Ok(())
}

/// The package of this builder. It is installed in the machine the ISO is made from, and it
/// must not be in the ISO: it is taken out of the copy, as a package, so the database of
/// dpkg of the copy does not list files that are not there.
pub const BUILDER_PACKAGE: &str = "soplos-iso-builder";

/// Files the package puts in the system, and the folder of its editions: none can be in the ISO.
const BUILDER_FILES: [&str; 3] = ["/usr/bin/soplos-iso-builder", "/usr/share/applications/soplos-iso-builder.desktop", "/usr/share/soplos-iso-builder"];

pub(crate) fn remove_builder_from_copy(ctx: &Ctx) -> Result<(), String> {
    let admin = format!("{WORK_DIR}/var/lib/dpkg");
    let listed = |ctx: &Ctx| ctx.try_run("dpkg-query", &["--admindir", &admin, "-W", "-f=${Package}", BUILDER_PACKAGE]);
    if listed(ctx) || ctx.recording() {
        ctx.note("ISO Builder is installed in this system and is not part of the ISO: it is removed from the copy");
        ctx.run("chroot", &[WORK_DIR, "dpkg", "--purge", "--force-depends", BUILDER_PACKAGE])?;
    }
    for path in BUILDER_FILES {
        ctx.remove(&format!("{WORK_DIR}{path}"))?;
    }
    if !ctx.recording() {
        if listed(ctx) {
            return Err(format!("{BUILDER_PACKAGE} is still in the copy: the ISO would carry the builder"));
        }
        for path in BUILDER_FILES.iter().chain(["/usr/share/doc/soplos-iso-builder"].iter()) {
            if ctx.exists(&format!("{WORK_DIR}{path}")) {
                return Err(format!("{path} is still in the copy: the ISO would carry the builder"));
            }
        }
    }
    Ok(())
}

// --- 5. The cleaning of the copy -----------------------------------------------------------

/// The paths a pattern with `*` names, one folder level at a time. A path with no `*` is itself.
pub fn expand(pattern: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    for part in pattern.split('/').filter(|p| !p.is_empty()) {
        let mut next = Vec::new();
        for base in &found {
            if part.contains('*') {
                let Ok(entries) = std::fs::read_dir(if base.is_empty() { "/" } else { base }) else { continue };
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if glob_matches(part, &name) {
                        next.push(format!("{base}/{name}"));
                    }
                }
            } else {
                next.push(format!("{base}/{part}"));
            }
        }
        found = next;
    }
    found.sort();
    found
}

/// Whether a name fits a pattern with `*` (any run of characters, also none).
fn glob_matches(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if parts.len() == 1 {
        return pattern == name;
    }
    if !name.starts_with(first) || !name.ends_with(last) || name.len() < first.len() + last.len() {
        return false;
    }
    let mut at = first.len();
    let end = name.len() - last.len();
    for middle in &parts[1..parts.len() - 1] {
        match name[at..end].find(middle) {
            Some(i) => at += i + middle.len(),
            None => return false,
        }
    }
    true
}

/// Removes a path of the copy; one with `*` is expanded here, because no shell runs it.
pub(crate) fn remove_pattern(ctx: &Ctx, pattern: &str) -> Result<(), String> {
    if pattern.contains('*') {
        for path in expand(pattern) {
            ctx.remove(&path)?;
        }
        Ok(())
    } else {
        ctx.remove(pattern)
    }
}

/// Whether two files or two folders have the same content.
pub(crate) fn same_content(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) if x.is_dir() && y.is_dir() => {
            let names = |p: &std::path::Path| -> Option<BTreeSet<std::ffi::OsString>> {
                Some(std::fs::read_dir(p).ok()?.flatten().map(|e| e.file_name()).collect())
            };
            match (names(a), names(b)) {
                (Some(x), Some(y)) if x == y => x.iter().all(|n| same_content(&a.join(n), &b.join(n))),
                _ => false,
            }
        }
        (Ok(x), Ok(y)) if x.is_file() && y.is_file() => std::fs::read(a).ok() == std::fs::read(b).ok(),
        _ => false,
    }
}

/// The uid and the gid of a user, from the /etc/passwd of the copy.
pub(crate) fn ids_in_copy(user: &str) -> Option<(String, String)> {
    let passwd = std::fs::read_to_string(format!("{WORK_DIR}/etc/passwd")).ok()?;
    passwd.lines().filter_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() >= 4 && f[0] == user).then(|| (f[2].to_string(), f[3].to_string()))
    }).next()
}

/// The files of a home of the copy, without what the rules say belongs to the machine.
pub(crate) fn clean_home(ctx: &Ctx, rules: &[crate::edition::SkelClean], home: &str) -> Result<(), String> {
    for rule in rules {
        let target = format!("{home}/{}", rule.path);
        if ctx.recording() {
            ctx.log(&format!("~ {target}: what belongs to the machine is taken out"));
            continue;
        }
        if let Ok(current) = std::fs::read_to_string(&target) {
            let cleaned = skel_clean(&current, rule);
            if cleaned != current {
                ctx.write_quiet(&target, &cleaned)?;
            }
        }
    }
    Ok(())
}

/// What each desktop leaves in the home of the live user, removed from the copy.
fn cleanup(ctx: &Ctx, edition: &Edition) -> Result<(), String> {
    let home = format!("{WORK_DIR}/home/{}", edition.live_user);
    for path in &edition.desktop.cleanup_home {
        remove_pattern(ctx, &format!("{home}/{path}"))?;
    }
    for path in &edition.desktop.cleanup_root {
        remove_pattern(ctx, &format!("{WORK_DIR}{path}"))?;
    }
    // The home of the live user in the copy is the one of this machine, so it carries what the
    // skel carried: the same cleaning (no name of a monitor: the ISO starts on any hardware).
    clean_home(ctx, &edition.desktop.skel.clean, &home)?;
    for path in &edition.desktop.inject_into_live_user {
        let source = format!("{WORK_DIR}/etc/skel/{path}");
        let target = format!("{home}/{path}");
        let parent = std::path::Path::new(&target).parent().and_then(|p| p.to_str()).unwrap_or(&home).to_string();
        if !ctx.recording() && !ctx.exists(&source) {
            return Err(format!("{source} is not in the copy: the step of the settings of the desktop did not make it"));
        }
        ctx.run("mkdir", &["-p", &parent])?;
        ctx.run("cp", &["-a", &source, &format!("{parent}/")])?;
        let (uid, gid) = ids_in_copy(&edition.live_user).unwrap_or_else(|| ("<uid>".into(), "<gid>".into()));
        if !ctx.recording() && uid == "<uid>" {
            return Err(format!("{} is not in {WORK_DIR}/etc/passwd", edition.live_user));
        }
        ctx.run("chown", &["-R", &format!("{uid}:{gid}"), &target])?;
        if !ctx.recording() && !same_content(std::path::Path::new(&source), std::path::Path::new(&target)) {
            return Err(format!("{target} is not the same as {source}"));
        }
    }
    Ok(())
}

// --- 6. The squashfs ---------------------------------------------------------------------------

fn squashfs(ctx: &Ctx) -> Result<(), String> {
    let file = format!("{TREE_DIR}/live/filesystem.squashfs");
    // An old one is removed first: mksquashfs would add to it.
    ctx.remove(&file)?;
    let processors = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).to_string();
    ctx.note("mksquashfs compresses the copy: it takes several minutes");
    ctx.run_progress("mksquashfs", &[WORK_DIR, &file, "-comp", "xz", "-processors", &processors, "-percentage"], STEPS[5].1, STEPS[6].1)?;
    if !ctx.recording() && std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0) == 0 {
        return Err(format!("{file} was not made"));
    }
    ctx.remove(WORK_DIR)?;
    ctx.forget_work_dir();
    Ok(())
}

// --- 7. The ISO ------------------------------------------------------------------------------------

/// Returns the path of the ISO.
fn iso(ctx: &Ctx, edition: &Edition, version: &str) -> Result<String, String> {
    let out_dir = format!("/home/{}", edition.live_user);
    let iso_path = format!("{out_dir}/{}", edition.iso_file_name(Some(version)));
    let tree = format!("{TREE_DIR}/");
    ctx.note("grub-mkrescue makes the ISO");
    ctx.run_quiet("grub-mkrescue", &["-V", &edition.iso.volume_id, "-o", &iso_path, &tree])?;
    ctx.remove(&format!("{TREE_DIR}/live/filesystem.squashfs"))?;
    let owner = format!("{0}:{0}", edition.live_user);
    ctx.run("chown", &[&owner, &iso_path])?;
    if !ctx.recording() && std::fs::metadata(&iso_path).map(|m| m.len()).unwrap_or(0) == 0 {
        return Err(format!("{iso_path} was not made"));
    }
    Ok(iso_path)
}

// --- 8. The end ------------------------------------------------------------------------------------

fn finish(ctx: &Ctx, iso_path: &str) -> Result<(), String> {
    let size = std::fs::metadata(iso_path).map(|m| m.len()).unwrap_or(0);
    ctx.note(&format!("The ISO is {iso_path} ({} MB)", size / 1_000_000));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::exec::one_line;
    use super::super::{execute, plan::Plan};
    use super::*;
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;

    fn plan(edition: &str) -> Plan {
        Plan { edition: edition.into(), version: String::new(), desktop_user: "tester".into(), release_date: String::new(), identity_files: BTreeMap::new(), official: None }
    }

    /// Every line the helper writes to the log, with the long commands on one line.
    fn lines(edition: &str) -> Vec<String> {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&seen);
        let ctx = Ctx::recorder(Box::new(move |event| {
            if let Event::Log { line } = event {
                sink.borrow_mut().push(one_line(line));
            }
        }));
        let p = plan(edition);
        let loaded = crate::edition::load(edition).unwrap();
        let result = build(&ctx, &loaded, &loaded.version, "2026-12-01", &p.desktop_user, &BTreeMap::new());
        assert!(result.is_ok(), "{edition}: {result:?}");
        let out = seen.borrow().clone();
        out
    }

    fn command<'a>(lines: &'a [String], start: &str) -> &'a str {
        lines.iter().find(|l| l.starts_with(start)).unwrap_or_else(|| panic!("no line starts with {start}"))
    }

    #[test]
    fn an_unknown_edition_is_refused() {
        let ctx = Ctx::recorder(Box::new(|_| {}));
        assert!(execute(&plan("nope"), &ctx).unwrap_err().contains("unknown edition"));
    }

    /// A folder of the test, removed when it ends.
    struct Scratch(std::path::PathBuf);
    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("soplos-iso-builder-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
        fn path(&self, sub: &str) -> String {
            self.0.join(sub).display().to_string()
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A Ctx that runs for real, with the events it sends collected.
    fn real_ctx(sink: Rc<RefCell<Vec<String>>>) -> super::super::exec::Ctx {
        super::super::exec::Ctx::new(
            Box::new(move |event| {
                if let Event::Log { line } = event {
                    sink.borrow_mut().push(line.clone());
                }
            }),
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
        )
    }

    #[test]
    fn the_tree_is_really_made_and_the_files_that_are_there_stay() {
        let scratch = Scratch::new("tree");
        let root = scratch.path("iso");
        let edition = crate::edition::load("tyson").unwrap();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let ctx = real_ctx(Rc::clone(&seen));
        tree(&ctx, &edition, "2026.12", &root).unwrap();
        for (path, bytes) in live_tree::STATIC_FILES {
            assert_eq!(std::fs::read(format!("{root}/{path}")).unwrap(), *bytes, "{path}");
        }
        assert!(Path::new(&format!("{root}/pool")).is_dir());
        let grub = std::fs::read_to_string(format!("{root}/boot/grub/grub.cfg")).unwrap();
        assert!(grub.contains("Tyson"), "grub.cfg carries the name of the edition");
        assert!(std::fs::read_to_string(format!("{root}/live/osinfo.ini")).is_ok());

        // A static file that is there with another content is replaced, and one that is the same is not written.
        let autorun = format!("{root}/autorun.inf");
        std::fs::write(&autorun, "old").unwrap();
        let stale = format!("{root}/boot/grub/grub.cfg");
        std::fs::write(&stale, "from an earlier build").unwrap();
        let again = Rc::new(RefCell::new(Vec::new()));
        tree(&real_ctx(Rc::clone(&again)), &edition, "2026.12", &root).unwrap();
        let expected = live_tree::STATIC_FILES.iter().find(|(p, _)| *p == "autorun.inf").unwrap().1;
        assert_eq!(std::fs::read(&autorun).unwrap(), expected);
        assert!(std::fs::read_to_string(&stale).unwrap().contains("Tyson"), "the generated file is written again");
        let log = again.borrow().clone();
        assert!(log.iter().any(|l| l.starts_with("~ ") && l.contains("autorun.inf")));
        assert_eq!(log.iter().filter(|l| l.starts_with("~ ")).count(), 1, "only what differed is replaced");
        assert!(!log.iter().any(|l| l.starts_with("+ ")), "nothing is written twice");
        assert!(log.iter().any(|l| l.starts_with("= ")));
        // A third time changes nothing static.
        let third = Rc::new(RefCell::new(Vec::new()));
        tree(&real_ctx(Rc::clone(&third)), &edition, "2026.12", &root).unwrap();
        assert!(!third.borrow().iter().any(|l| l.starts_with("~ ") || l.starts_with("+ ")));

        // Custom GRUB theme files in /home/iso/boot/grub/themes/ are preserved, not overwritten.
        let custom_bg = format!("{root}/boot/grub/themes/soploslinux/background.png");
        let custom_theme = format!("{root}/boot/grub/themes/soploslinux/theme.txt");
        std::fs::write(&custom_bg, b"custom-png").unwrap();
        std::fs::write(&custom_theme, "custom-theme").unwrap();
        let fourth = Rc::new(RefCell::new(Vec::new()));
        tree(&real_ctx(Rc::clone(&fourth)), &edition, "2026.12", &root).unwrap();
        assert_eq!(std::fs::read(&custom_bg).unwrap(), b"custom-png");
        assert_eq!(std::fs::read_to_string(&custom_theme).unwrap(), "custom-theme");
    }

    #[test]
    fn the_build_has_a_step_for_every_stage() {
        let ids: Vec<&str> = STEPS.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, ["tree", "skel", "initrd", "copy", "cleanup", "squashfs", "iso", "finish"]);
        // The bar only goes forward.
        assert!(STEPS.windows(2).all(|w| w[0].1 < w[1].1));
    }

    #[test]
    fn a_cancelled_build_makes_nothing() {
        let scratch = Scratch::new("cancel");
        let root = scratch.path("iso");
        let edition = crate::edition::load("tyron").unwrap();
        let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let ctx = super::super::exec::Ctx::new(Box::new(|_| {}), cancelled, std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)));
        assert_eq!(build(&ctx, &edition, "2026.12", "2026-12-01", "tester", &BTreeMap::new()).unwrap_err(), super::super::exec::CANCELLED);
        assert!(!Path::new(&root).exists());
    }

    #[test]
    fn rsync_copies_with_the_rules_of_the_edition() {
        for codename in ["boro", "tyron", "tyson"] {
            let log = lines(codename);
            let rsync = command(&log, "$ rsync ");
            let words: Vec<&str> = rsync.split_whitespace().collect();
            // words: "$", "rsync", the five fixed arguments, then the rules.
            assert_eq!(words[..2], ["$", "rsync"], "{codename}");
            assert_eq!(words[2..7], ["-aAXv", "--ignore-errors", "--delete-excluded", "/", WORK_DIR], "{codename}");
            let expected = crate::edition::load(codename).unwrap().rsync_filters();
            assert_eq!(words[7..], expected.iter().map(String::as_str).collect::<Vec<_>>()[..], "{codename}");
        }
    }

    #[test]
    fn rsync_has_the_rules_of_the_script_when_it_is_there() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../isobuilder");
        if !root.is_dir() {
            return;
        }
        for codename in ["boro", "tyron", "tyson"] {
            let script = std::fs::read_to_string(root.join(codename).join("scripts/iso")).unwrap();
            let in_script: BTreeSet<String> = script
                .lines()
                .map(str::trim)
                .filter(|l| l.starts_with("--exclude=\"") || l.starts_with("--include=\""))
                .map(|l| l.trim_end_matches(" \\").replace('"', ""))
                .collect();
            let log = lines(codename);
            let words: BTreeSet<String> = command(&log, "$ rsync ")
                .split_whitespace()
                .skip(7)
                .filter(|w| !crate::edition::BUILDER_EXCLUDES.contains(w))
                .map(String::from)
                .collect();
            assert_eq!(words, in_script, "{codename}");
            // What the scripts did not exclude and an ISO must not carry.
            let all = command(&log, "$ rsync ");
            for rule in crate::edition::BUILDER_EXCLUDES {
                assert!(all.contains(rule), "{codename} lacks {rule}");
            }
        }
    }

    #[test]
    fn dracut_is_called_as_the_script_calls_it() {
        let log = lines("boro");
        let dracut = command(&log, "$ dracut ");
        let parts: Vec<String> = vec![
            "--force --no-hostonly".to_string(),
            format!("--omit '{DRACUT_OMIT}'"),
            format!("--add '{DRACUT_ADD}'"),
            format!("--add-drivers '{STORAGE_DRIVERS} {GPU_DRIVERS} {INPUT_DRIVERS}'"),
            format!("--install '{DRACUT_INSTALL}'"),
            format!("--kernel-cmdline '{KERNEL_CMDLINE}'"),
            "-v /home/iso/boot/initrd.img".to_string(),
        ];
        for part in &parts {
            assert!(dracut.contains(part.as_str()), "dracut lacks {part}");
        }
        // The kernel is the last argument.
        assert_eq!(dracut.split_whitespace().last().unwrap(), kernel_release());
    }

    #[test]
    fn dracut_asks_for_what_the_script_asks_for() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../isobuilder");
        if !root.is_dir() {
            return;
        }
        for codename in ["boro", "tyron", "tyson"] {
            let script = std::fs::read_to_string(root.join(codename).join("scripts/initrd")).unwrap();
            for part in [
                format!("STORAGE_DRIVERS=\"{STORAGE_DRIVERS}\""),
                format!("GPU_DRIVERS=\"{GPU_DRIVERS}\""),
                format!("INPUT_DRIVERS=\"{INPUT_DRIVERS}\""),
                format!("--omit \"{DRACUT_OMIT}\""),
                format!("--add \"{DRACUT_ADD}\""),
                format!("--install \"{DRACUT_INSTALL}\""),
                format!("--kernel-cmdline \"{KERNEL_CMDLINE}\""),
            ] {
                assert!(script.contains(&part), "{codename}: the script lacks {part}");
            }
            for dir in FIRMWARE_DIRS {
                assert!(script.contains(dir), "{codename}: the script lacks {dir}");
            }
            for module in CRITICAL_MODULES {
                assert!(script.contains(&format!("\"{module}\"")), "{codename}: the script lacks {module}");
            }
        }
    }

    #[test]
    fn the_iso_is_made_as_the_script_makes_it() {
        let log = lines("tyson");
        assert_eq!(
            command(&log, "$ grub-mkrescue "),
            "$ grub-mkrescue -V soplos-linux-live -o /home/liveuser/soplos-linux-tyson-2026.12.iso /home/iso/"
        );
        assert!(log.contains(&"$ chown liveuser:liveuser /home/liveuser/soplos-linux-tyson-2026.12.iso".to_string()));
        assert!(command(&log, "$ mksquashfs ").starts_with("$ mksquashfs /home/live-build /home/iso/live/filesystem.squashfs -comp xz -processors "));
    }

    #[test]
    fn gnome_dumps_dconf_and_the_others_copy_their_files() {
        assert!(lines("boro").iter().any(|l| l == "$ dconf compile /etc/skel/.config/dconf/user /tmp/dconf_build/db.d"));
        assert!(lines("boro").iter().any(|l| l == "$ runuser -u tester -- env HOME=/home/tester dconf dump /"));
        for (codename, sample) in [("tyron", ".config/xfce4/xfconf/xfce-perchannel-xml/xfwm4.xml"), ("tyson", ".config/kwinrc")] {
            let log = lines(codename);
            assert!(!log.iter().any(|l| l.contains("dconf")), "{codename}");
            // Each allowed file goes from the home to the skel, as a link when it is one, owned by root.
            assert!(log.contains(&format!("$ cp -a --no-preserve=ownership /home/tester/{sample} /etc/skel/{sample}")), "{codename}");
            assert!(log.contains(&"$ ln -sfn /usr/share/themes/Soplos-Dark /etc/skel/.themes/Soplos-Dark".to_string()), "{codename}");
            // What is not in the list is never copied: no secrets, no history.
            assert!(!log.iter().any(|l| l.starts_with("$ cp ") && (l.contains(".ssh") || l.contains(".gnupg") || l.contains("history"))), "{codename}");
        }
    }

    #[test]
    fn the_names_of_the_monitors_of_a_vm_go_out_of_an_xml_with_what_is_inside() {
        let xml = "<channel>\n  <property name=\"a\" type=\"empty\">\n    <property name=\"monitorVirtual-1\" type=\"empty\">\n      <property name=\"w\" type=\"empty\">\n        <property name=\"x\" type=\"int\" value=\"1\"/>\n      </property>\n    </property>\n    <property name=\"monitorVBOX0\" type=\"empty\"/>\n    <property name=\"monitorVirtual\" type=\"empty\"/>\n    <property name=\"keep\" type=\"int\" value=\"2\"/>\n  </property>\n</channel>\n";
        let rule = crate::edition::SkelClean { path: "x".into(), drop_lines_containing: vec![], drop_property_blocks: vec!["monitorVirtual".into()] };
        assert_eq!(
            skel_clean(xml, &rule),
            "<channel>\n  <property name=\"a\" type=\"empty\">\n    <property name=\"monitorVBOX0\" type=\"empty\"/>\n    <property name=\"keep\" type=\"int\" value=\"2\"/>\n  </property>\n</channel>\n"
        );
        // The real file of the VM of Tyron, when it is there, with the rule of the edition: no monitor
        // stays (each machine makes its own when it starts), and it is
        // still a whole XML.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../isobuilder/tyron/skel/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-desktop.xml");
        if let Ok(real) = std::fs::read_to_string(path) {
            let edition = crate::edition::load("tyron").unwrap();
            let rule = edition.desktop.skel.clean.iter().find(|c| c.path.ends_with("xfce4-desktop.xml")).unwrap();
            let clean = skel_clean(&real, rule);
            assert!(!clean.contains("<property name=\"monitor"), "a monitor stays");
            assert!(clean.contains("</channel>"), "the channel is whole");
            assert_eq!(clean.matches("<property").count() - clean.matches("/>").count(), clean.matches("</property>").count());
        }
    }

    /// The home of the live user of the official ISOs: the names of the monitors go out of the files
    /// that have them, what else is in them stays, and a home without them is left alone.
    #[test]
    fn the_live_home_loses_the_names_of_the_monitors_and_nothing_else() {
        let dir = Scratch::new("live-monitors");
        let ctx = real_ctx(Rc::new(RefCell::new(Vec::new())));
        let rules = crate::official::monitor_names();
        clean_home(&ctx, &rules, &dir.path("empty")).unwrap();
        assert!(!std::path::Path::new(&dir.path("empty")).exists());
        let (dolphin, xfce) = (dir.path(&format!("home/{}", rules[0].path)), dir.path(&format!("home/{}", rules[1].path)));
        for file in [&dolphin, &xfce] {
            std::fs::create_dir_all(std::path::Path::new(file).parent().unwrap()).unwrap();
        }
        std::fs::write(&dolphin, "[State]\nState=AAAA\nVirtual-1=Virtual-1\n").unwrap();
        let block = |name: &str| format!("      <property name=\"{name}\" type=\"empty\">\n        <property name=\"workspace0\" type=\"empty\">\n          <property name=\"last-image\" type=\"string\" value=\"x.svg\"/>\n        </property>\n      </property>\n");
        let text = |blocks: &str| format!("<channel name=\"xfce4-desktop\" version=\"1.0\">\n  <property name=\"backdrop\" type=\"empty\">\n    <property name=\"auto-assign-monitor\" type=\"empty\"/>\n    <property name=\"screen0\" type=\"empty\">\n{blocks}    </property>\n  </property>\n  <property name=\"desktop-icons\" type=\"empty\"/>\n</channel>\n");
        std::fs::write(&xfce, text(&format!("{}{}", block("monitor0"), block("monitorVirtual-1")))).unwrap();
        clean_home(&ctx, &rules, &dir.path("home")).unwrap();
        assert_eq!(std::fs::read_to_string(&dolphin).unwrap(), "[State]\nState=AAAA\n");
        assert_eq!(std::fs::read_to_string(&xfce).unwrap(), text(""));
    }

    #[test]
    fn the_lines_of_the_machine_go_out_and_the_rest_is_left_alone() {
        let rule = crate::edition::SkelClean { path: "x".into(), drop_lines_containing: vec!["/home/liveuser".into(), "Virtual-".into()], drop_property_blocks: vec![] };
        assert_eq!(skel_clean("a=1\nscreenshot_dir=file:/home/liveuser/Imágenes\nb=2\nVirtual-1=Virtual-1\n", &rule), "a=1\nb=2\n");
        assert_eq!(skel_clean("a=1", &rule), "a=1", "no line break is added to a file that had none");
        let screenshooter = Path::new(env!("CARGO_MANIFEST_DIR")).join("../isobuilder/tyron/skel/.config/xfce4/xfce4-screenshooter");
        if let Ok(real) = std::fs::read_to_string(screenshooter) {
            let edition = crate::edition::load("tyron").unwrap();
            let rule = edition.desktop.skel.clean.iter().find(|c| c.path.ends_with("xfce4-screenshooter")).unwrap();
            let clean = skel_clean(&real, rule);
            assert!(!clean.contains("/home/liveuser") && clean.contains("last_extension=png"));
        }
    }

    #[test]
    fn the_skel_is_really_taken_from_the_home_with_its_links_and_its_cleaning() {
        let scratch = Scratch::new("skel");
        let (home, skel) = (scratch.path("home"), scratch.path("skel"));
        let edition = crate::edition::load("tyson").unwrap();
        // A home with some of the allowed files, one of them with a line of the machine, a folder, and
        // things that are not in the list.
        let put = |path: &str, text: &str| {
            let full = format!("{home}/{path}");
            std::fs::create_dir_all(Path::new(&full).parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        };
        put(".config/kwinrc", "[Windows]\nBorderSize=Normal\n");
        put(".local/state/dolphinstaterc", "[General]\nVirtual-1=Virtual-1\nSize=2\n");
        put(".config/gtk-3.0/assets/close-normal.svg", "<svg/>");
        put(".ssh/id_ed25519", "SECRET");
        put(".config/new-app-rc", "not in the list");
        let seen = Rc::new(RefCell::new(Vec::new()));
        let ctx = real_ctx(Rc::clone(&seen));
        sync_skel(&ctx, &edition.desktop.skel, "tester", &home, &skel).unwrap();
        let read = |p: &str| std::fs::read_to_string(format!("{skel}/{p}")).unwrap();
        assert_eq!(read(".config/kwinrc"), "[Windows]\nBorderSize=Normal\n");
        assert_eq!(read(".config/gtk-3.0/assets/close-normal.svg"), "<svg/>", "a folder of the list goes with what it has");
        assert_eq!(read(".local/state/dolphinstaterc"), "[General]\nSize=2\n", "the monitor of the VM is taken out");
        assert!(!Path::new(&format!("{skel}/.ssh")).exists() && !Path::new(&format!("{skel}/.config/new-app-rc")).exists());
        // The links are made, whether their target is there or not.
        let link = std::fs::read_link(format!("{skel}/.themes/Soplos-Dark")).unwrap();
        assert_eq!(link, Path::new("/usr/share/themes/Soplos-Dark"));
        // What the home did not have is said, and the skel is not emptied for it.
        let log = seen.borrow().join("\n");
        assert!(log.contains("WARNING") && log.contains("are not in the home of tester"), "{log}");
        // A second time changes nothing and does not fail.
        sync_skel(&real_ctx(Rc::new(RefCell::new(Vec::new()))), &edition.desktop.skel, "tester", &home, &skel).unwrap();
        assert_eq!(read(".local/state/dolphinstaterc"), "[General]\nSize=2\n");
    }

    #[test]
    fn nothing_removed_is_outside_the_copy_and_the_work_files() {
        for codename in ["boro", "tyron", "tyson"] {
            for line in lines(codename).iter().filter(|l| l.starts_with("$ rm ")) {
                let ok = [WORK_DIR, "/home/iso/live/filesystem.squashfs", "/tmp/dconf_build"].iter().any(|allowed| line.contains(allowed));
                assert!(ok, "{codename}: {line}");
                // What Boro cleaned in the host is in the copy now.
                assert!(!line.contains(" /home/liveuser/"), "{codename}: {line}");
            }
        }
        let boro = lines("boro");
        assert!(boro.contains(&"$ rm -rf /home/live-build/home/liveuser/.mozilla".to_string()));
        assert!(boro.contains(&"$ rm -rf /home/live-build/home/liveuser/.cache/clipboard-indicator".to_string()));
    }

    #[test]
    fn the_links_of_the_kernel_are_made_in_the_copy() {
        let kernel = kernel_release();
        let log = lines("tyron");
        assert!(log.contains(&format!("$ ln -sf /boot/vmlinuz-{kernel} /home/live-build/boot/vmlinuz")));
        assert!(log.contains(&format!("$ ln -sf /boot/initrd.img-{kernel} /home/live-build/boot/initrd.img")));
        assert!(!log.iter().any(|l| l.starts_with("$ ln ") && l.ends_with(" /boot/vmlinuz")));
    }

    #[test]
    fn every_edition_gets_its_identity_written_with_the_version_of_the_build() {
        // A system that still says 2026.12 makes an ISO of 2027.01: the version is the build's.
        for codename in ["boro", "tyron", "tyson"] {
            let edition = crate::edition::load(codename).unwrap();
            let seen = Rc::new(RefCell::new(Vec::new()));
            let sink = Rc::clone(&seen);
            let ctx = Ctx::recorder(Box::new(move |event| {
                if let Event::Log { line } = event {
                    sink.borrow_mut().push(one_line(line));
                }
            }));
            build(&ctx, &edition, "2027.01", "2027-01-15", "tester", &BTreeMap::new()).unwrap();
            let log = seen.borrow().clone();
            let os = log.iter().find(|l| l.starts_with("> /home/live-build/usr/lib/os-release")).unwrap_or_else(|| panic!("{codename}: os-release not written"));
            assert!(os.contains("VERSION_ID=\"2027.01\"") && !os.contains("2026.12"), "{codename}: {os}");
            let lsb = log.iter().find(|l| l.starts_with("> /home/live-build/etc/lsb-release")).unwrap();
            assert!(lsb.contains("DISTRIB_RELEASE=2027.01"), "{codename}: {lsb}");
            assert!(log.iter().any(|l| l.starts_with("> /home/live-build/etc/issue")), "{codename}");
            assert!(log.contains(&"$ ln -sf /usr/lib/os-release /home/live-build/etc/os-release".to_string()), "{codename}");
            // The metainfo of the distribution declares the release.
            let metainfo = log.iter().find(|l| l.starts_with("> /home/live-build/usr/share/metainfo/org.soploslinux.soplos.metainfo.xml")).unwrap_or_else(|| panic!("{codename}: metainfo not written"));
            assert!(metainfo.contains("<release version=\"2027.01\" date=\"2027-01-15\"/>"), "{codename}: {metainfo}");
            // The tree of the ISO carries the same version.
            assert!(log.iter().any(|l| l.starts_with("> /home/iso/live/osinfo.ini") && l.contains("version=2027.01")), "{codename}");
            assert!(log.iter().any(|l| l.contains("soplos-linux-") && l.contains("-2027.01.iso")), "{codename}");
        }
        // A variant of the community, as before.
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&seen);
        let ctx = Ctx::recorder(Box::new(move |event| {
            if let Event::Log { line } = event {
                sink.borrow_mut().push(one_line(line));
            }
        }));
        let sway = crate::edition::NewEdition {
            name: "Soplos Linux Sway".into(),
            codename: "sway".into(),
            version: "2026.12".into(),
            desktop_id: "sway".into(),
            display_manager: "lightdm".into(),
        }
        .build();
        copy(&ctx, &sway, "2026.12", "2026-12-01", &BTreeMap::new(), "6.1.0").unwrap();
        let log = seen.borrow().clone();
        assert!(log.iter().any(|l| l.starts_with("> /home/live-build/usr/lib/os-release") && l.contains("NAME=\"Soplos Linux Sway\"")));
    }

    #[test]
    fn the_tree_is_listed_with_its_files() {
        let log = lines("boro");
        assert!(log.iter().any(|l| l.starts_with("$ mkdir -p /home/iso ")));
        assert!(log.iter().filter(|l| l.starts_with("+ /home/iso/") || l.starts_with("= /home/iso/") || l.starts_with("~ /home/iso/")).count() == live_tree::STATIC_FILES.len());
        assert!(log.iter().any(|l| l.starts_with("> /home/iso/boot/grub/grub.cfg")));
        assert!(log.iter().any(|l| l.starts_with("> /home/iso/dists/stable/Release")));
    }

    #[test]
    fn every_step_is_announced_once_in_order() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&seen);
        let ctx = Ctx::recorder(Box::new(move |event| {
            if let Event::Step { id, index, total } = event {
                sink.borrow_mut().push((id.clone(), *index, *total));
            }
        }));
        let edition = crate::edition::load("boro").unwrap();
        build(&ctx, &edition, &edition.version, "2026-12-01", "tester", &BTreeMap::new()).unwrap();
        let ids: Vec<String> = seen.borrow().iter().map(|(id, _, _)| id.clone()).collect();
        assert_eq!(ids, STEPS.iter().map(|(id, _)| id.to_string()).collect::<Vec<_>>());
        assert!(seen.borrow().iter().enumerate().all(|(i, (_, index, total))| *index == i && *total == STEPS.len()));
    }

    #[test]
    fn the_dump_of_dconf_is_cleaned_as_the_script_gsettings_cleaned_it() {
        let dump = "[org/gnome/desktop/input-sources]\nsources=[('xkb', 'es')]\nmru-sources=[('xkb', 'es')]\nxkb-options=['caps:none']\n\n\
[org/gnome/shell/extensions/dash-to-panel]\npanel-element-positions-monitors-sync=false\npanel-positions='{\"Virtual-1\":\"BOTTOM\"}'\n\n\
[system/locale]\nregion='es_ES.UTF-8'\n\n[org/gnome/mutter]\nprimary='VMware Virtual SVGA 3D'\nother='unknown-unknown'\nkept=true\nwindow-size=(800, 600)\nnotification-list=[]\nlanguages=['es']\n";
        let clean = dconf_clean(dump);
        for gone in ["sources=", "mru-sources=", "xkb-options=", "[system/locale]", "region=", "window-size=", "notification-list=", "languages=", "Virtual-1", "VMware", "unknown-unknown"] {
            assert!(!clean.contains(gone), "{gone} stays in:\n{clean}");
        }
        assert!(clean.contains("panel-element-positions-monitors-sync=true"));
        assert!(!clean.contains("monitors-sync=false"));
        assert!(clean.contains("panel-positions='{\"0\":\"BOTTOM\"}'"), "{clean}");
        assert!(clean.contains("primary='0'") && clean.contains("other='0'"));
        assert!(clean.contains("kept=true") && clean.contains("[org/gnome/mutter]"));
        // The locale section goes up to its blank line, and no further.
        assert!(clean.contains("[org/gnome/desktop/input-sources]"));
    }

    #[test]
    fn dash_to_panel_gets_its_sync_key_when_it_had_none() {
        let clean = dconf_clean("[org/gnome/shell/extensions/dash-to-panel]\nstyle='x'\n");
        assert_eq!(clean, "[org/gnome/shell/extensions/dash-to-panel]\npanel-element-positions-monitors-sync=true\nstyle='x'\n");
        // A dump without the section gets nothing added.
        assert_eq!(dconf_clean("[a]\nb=1\n"), "[a]\nb=1\n");
    }

    #[test]
    fn the_monitor_names_of_a_virtual_machine_become_zero() {
        assert_eq!(replace_monitor_ids("x='Virtual-12' y=\"Virtual-3\""), "x='0' y=\"0\"");
        assert_eq!(replace_monitor_ids("'Virtual-' 'Virtual-a' 'HDMI-1'"), "'Virtual-' 'Virtual-a' 'HDMI-1'");
        assert_eq!(replace_monitor_ids("'VMware Virtual SVGA 3D Graphics Adapter'"), "'0'");
    }

    #[test]
    fn a_pattern_with_a_star_is_expanded_in_rust() {
        let scratch = Scratch::new("glob");
        for file in ["var/log/a.log", "var/log/b", "var/cache/apt/archives/x.deb", "var/cache/apt/archives/y.deb", "var/cache/apt/archives/keep.txt"] {
            let path = scratch.path(file);
            std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
        let base = scratch.path("");
        let base = base.trim_end_matches('/');
        assert_eq!(expand(&format!("{base}/var/log/*")), [format!("{base}/var/log/a.log"), format!("{base}/var/log/b")]);
        assert_eq!(expand(&format!("{base}/var/cache/apt/archives/*.deb")), [format!("{base}/var/cache/apt/archives/x.deb"), format!("{base}/var/cache/apt/archives/y.deb")]);
        assert_eq!(expand(&format!("{base}/var/none/*")), Vec::<String>::new());
        assert_eq!(expand(&format!("{base}/var/log/b")), [format!("{base}/var/log/b")]);
        assert!(glob_matches("*.deb", "a.deb") && !glob_matches("*.deb", "a.deb.bak") && glob_matches("a*c*e", "abcde") && !glob_matches("a*c*e", "abde"));
    }

    #[test]
    fn two_copies_are_the_same_only_when_every_file_is() {
        let scratch = Scratch::new("same");
        for (dir, text) in [("one", "x"), ("two", "x"), ("three", "y")] {
            std::fs::create_dir_all(scratch.path(dir)).unwrap();
            std::fs::write(scratch.path(&format!("{dir}/user")), text).unwrap();
        }
        assert!(same_content(Path::new(&scratch.path("one")), Path::new(&scratch.path("two"))));
        assert!(!same_content(Path::new(&scratch.path("one")), Path::new(&scratch.path("three"))));
        std::fs::write(scratch.path("two/more"), "z").unwrap();
        assert!(!same_content(Path::new(&scratch.path("one")), Path::new(&scratch.path("two"))));
    }

    #[test]
    fn what_the_user_edited_is_written_as_it_is_and_the_rest_is_made() {
        let edition = crate::edition::load("tyron").unwrap();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&seen);
        let ctx = Ctx::recorder(Box::new(move |event| {
            if let Event::Log { line } = event {
                sink.borrow_mut().push(line.clone());
            }
        }));
        let mut mine = BTreeMap::new();
        mine.insert("/etc/issue".to_string(), "Soplos Linux Tyron 2027.01 (beta)".to_string());
        mine.insert("/usr/lib/os-release".to_string(), "PRETTY_NAME=\"Soplos Linux Tyron\"\nVERSION_ID=\"2027.01-rc1\"\n".to_string());
        mine.insert("/usr/share/metainfo/org.soploslinux.soplos.metainfo.xml".to_string(), "<component>\n</component>\n".to_string());
        copy(&ctx, &edition, "2027.01", "2027-01-15", &mine, "6.1.0").unwrap();
        let log = seen.borrow().clone();
        let written = |path: &str| log.iter().find(|l| l.starts_with(&format!("> /home/live-build{path}"))).unwrap_or_else(|| panic!("{path} not written")).clone();
        // Edited: exactly the text of the user, and a line break at the end that a file needs.
        assert_eq!(written("/etc/issue"), "> /home/live-build/etc/issue\n    Soplos Linux Tyron 2027.01 (beta)");
        assert!(written("/usr/lib/os-release").contains("VERSION_ID=\"2027.01-rc1\"") && !written("/usr/lib/os-release").contains("HOME_URL"));
        assert!(!written("/usr/share/metainfo/org.soploslinux.soplos.metainfo.xml").contains("<release "), "the metainfo is the one of the user");
        // Not edited: made from the edition and the version.
        assert!(written("/etc/lsb-release").contains("DISTRIB_RELEASE=2027.01"));
        assert!(written("/etc/issue.net").contains("Soplos Linux Tyron"));
        assert!(log.iter().any(|l| l.contains("/etc/issue is written as it was edited")));
    }

    #[test]
    fn the_builder_is_taken_out_of_the_copy_and_never_goes_in_the_iso() {
        for codename in ["boro", "tyron", "tyson"] {
            let log = lines(codename);
            let purge = log.iter().position(|l| l == "$ chroot /home/live-build dpkg --purge --force-depends soplos-iso-builder").unwrap_or_else(|| panic!("{codename}: the builder is not purged"));
            // After the copy, before anything of the copy is written or checked.
            let rsync = log.iter().position(|l| l.starts_with("$ rsync ")).unwrap();
            let hostname = log.iter().position(|l| l.starts_with("> /home/live-build/etc/hostname")).unwrap();
            assert!(rsync < purge && purge < hostname, "{codename}");
            for path in BUILDER_FILES {
                assert!(log.contains(&format!("$ rm -rf /home/live-build{path}")), "{codename}: {path}");
            }
            // The settings of the builder of whoever builds are left out of the copy.
            let rules = command(&log, "$ rsync ");
            assert!(rules.contains("--exclude=/home/*/.config/soplos-iso-builder"), "{codename}");
        }
        // The folder where the program installs what it needs is named like the package.
        assert!(BUILDER_FILES.iter().all(|f| f.contains(BUILDER_PACKAGE)));
    }
}
