// What the window shows of the system the builder runs on: the checks of the
// first step and the state of everything the next steps will touch. It only
// reads: nothing is written and no program changes anything.

use crate::edition::{self, Edition};
use crate::helper::steps::{kernel_release, FIRMWARE_DIRS, GPU_DRIVERS, INPUT_DRIVERS, STORAGE_DRIVERS, TREE_DIR, WORK_DIR};
use crate::live_tree;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

/// One thing the system needs. `state` is "ok", "warn" (the build goes on) or
/// "fail" (it would stop); `values` fill in the sentence the window writes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: String,
    pub state: String,
    pub values: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub size: u64,
    /// Seconds since 1970.
    pub modified: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkelEntry {
    /// Relative to /etc/skel.
    pub path: String,
    pub dir: bool,
    pub size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopInfo {
    /// The user whose settings would be saved: the one running the builder.
    pub user: String,
    pub skel_entries: Vec<SkelEntry>,
    /// More entries than the list holds.
    pub skel_truncated: bool,
    pub dconf: Option<FileInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub path: String,
    pub found: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitrdInfo {
    pub vmlinuz: bool,
    pub initrd_link: bool,
    pub firmware: Vec<Found>,
    pub storage_drivers: Vec<String>,
    pub gpu_drivers: Vec<String>,
    pub input_drivers: Vec<String>,
    /// The initrd and the kernel already in the tree of the ISO.
    pub tree_initrd: Option<FileInfo>,
    pub tree_vmlinuz: Option<FileInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IsoInfo {
    /// Where the ISO would be made.
    pub path: String,
    /// The ISO that is already there, if any.
    pub file: Option<FileInfo>,
    pub tree_exists: bool,
    pub static_present: usize,
    pub static_total: usize,
    pub squashfs: Option<FileInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemReport {
    pub kernel: String,
    pub checks: Vec<Check>,
    /// How the builder solves what the checks found lacking (`fixes.rs`).
    pub fixes: Vec<super::fixes::Fix>,
    /// Free space in /home and space used in / (bytes); None when df does not answer.
    pub free: Option<u64>,
    pub used: Option<u64>,
    pub desktop: DesktopInfo,
    pub initrd: InitrdInfo,
    pub iso: IsoInfo,
}

fn check(id: &str, state: &str, values: &[(&str, String)]) -> Check {
    Check { id: id.into(), state: state.into(), values: values.iter().map(|(k, v)| (k.to_string(), v.clone())).collect() }
}

/// ok, or the state the check has when it is not.
fn verdict(ok: bool, otherwise: &str) -> &'static str {
    if ok {
        "ok"
    } else if otherwise == "warn" {
        "warn"
    } else {
        "fail"
    }
}

fn which(program: &str) -> bool {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend(["/usr/sbin", "/sbin", "/usr/bin", "/bin"].iter().map(PathBuf::from));
    dirs.iter().any(|dir| dir.join(program).is_file())
}

/// The version of an installed package, from the dpkg database.
fn package_version(name: &str) -> Option<String> {
    let text = std::fs::read_to_string("/var/lib/dpkg/status").ok()?;
    let header = format!("Package: {name}");
    text.split("\n\n")
        .find(|block| block.lines().any(|l| l == header) && block.lines().any(|l| l == "Status: install ok installed"))
        .and_then(|block| block.lines().find_map(|l| l.strip_prefix("Version: ")).map(String::from))
}

fn package_installed(name: &str) -> bool {
    package_version(name).is_some()
}

/// The KEY=value lines of os-release or lsb-release, without the quotes.
fn key_values(path: &str) -> BTreeMap<String, String> {
    std::fs::read_to_string(path)
        .map(|text| {
            text.lines()
                .filter_map(|line| {
                    let (key, value) = line.split_once('=')?;
                    Some((key.trim().to_string(), value.trim().trim_matches('"').to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn unit_exists(name: &str) -> bool {
    ["/usr/lib/systemd/system", "/lib/systemd/system", "/etc/systemd/system"].iter().any(|dir| Path::new(dir).join(format!("{name}.service")).exists())
}

fn file_info(path: &Path) -> Option<FileInfo> {
    let meta = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    Some(FileInfo { size: meta.len(), modified })
}

/// A number of bytes from `df`.
fn df(field: &str, path: &str) -> Option<u64> {
    let column = format!("--output={field}");
    let output = Command::new("df").args(["-B1", column.as_str(), path]).env("LC_ALL", "C").output().ok()?;
    String::from_utf8_lossy(&output.stdout).lines().nth(1)?.trim().parse().ok()
}

const SKEL_LIMIT: usize = 400;

fn walk(dir: &Path, base: &Path, depth: usize, out: &mut Vec<SkelEntry>) {
    if depth > 3 {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        if out.len() > SKEL_LIMIT {
            return;
        }
        let path = entry.path();
        let dir_entry = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let size = if dir_entry { 0 } else { entry.metadata().map(|m| m.len()).unwrap_or(0) };
        out.push(SkelEntry { path: path.strip_prefix(base).unwrap_or(&path).to_string_lossy().into_owned(), dir: dir_entry, size });
        if dir_entry {
            walk(&path, base, depth + 1, out);
        }
    }
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

fn checks(edition: &Edition, kernel: &str, free: Option<u64>, used: Option<u64>) -> Vec<Check> {
    let mut list = Vec::new();
    let privilege = which("sudo") || which("pkexec");
    list.push(check("privilege", verdict(privilege, "fail"), &[]));

    // (program, package, whether this edition needs it)
    let gnome = edition.desktop.skel_export == "gnome-dconf";
    let tools = [
        ("rsync", "rsync", true),
        ("dracut", "dracut", true),
        ("mksquashfs", "squashfs-tools", true),
        ("grub-mkrescue", "grub-common", true),
        ("xorriso", "xorriso", true),
        ("mformat", "mtools", true),
        ("dconf", "dconf-cli", gnome),
        ("runuser", "util-linux", gnome),
    ];
    for (program, package, needed) in tools {
        if needed {
            list.push(check("tool", verdict(which(program), "fail"), &[("name", program.into()), ("package", package.into())]));
        }
    }
    // grub-mkrescue makes an ISO that starts in BIOS and in UEFI only with the modules
    // of both platforms (verified with dpkg -S: grub-pc-bin and grub-efi-amd64-bin).
    let platforms = [("/usr/lib/grub/i386-pc", "grub-pc-bin"), ("/usr/lib/grub/x86_64-efi", "grub-efi-amd64-bin")];
    let missing: Vec<&str> = platforms.iter().filter(|(dir, _)| !Path::new(dir).is_dir()).map(|(_, package)| *package).collect();
    list.push(check("grubPlatforms", verdict(missing.is_empty(), "fail"), &[("packages", missing.join(", "))]));

    // A system installed from an ISO has had out what its hardware does not need
    // (Soplos Linux Installer does it), so this one may well be missing: it is a
    // warning, with what it is for, and not a reason to stop.
    list.push(check(
        "package",
        verdict(package_installed("firmware-nvidia-graphics"), "warn"),
        &[("name", "firmware-nvidia-graphics".into())],
    ));
    list.push(check(
        "displayManager",
        verdict(unit_exists(&edition.display_manager), "fail"),
        &[("name", edition.display_manager.clone())],
    ));
    list.push(check("kernel", verdict(Path::new(&format!("/boot/vmlinuz-{kernel}")).exists(), "fail"), &[("kernel", kernel.into())]));
    list.push(check("initrdLink", verdict(Path::new(&format!("/boot/initrd.img-{kernel}")).exists(), "fail"), &[("kernel", kernel.into())]));
    let microcode: Vec<&str> = ["intel-ucode", "amd-ucode"].into_iter().filter(|d| Path::new("/lib/firmware").join(d).is_dir()).collect();
    list.push(check("microcode", verdict(!microcode.is_empty(), "warn"), &[("dirs", microcode.join(", "))]));
    let user_there = std::fs::read_to_string("/etc/passwd").map(|t| t.lines().any(|l| l.split(':').next() == Some(edition.live_user.as_str()))).unwrap_or(false);
    list.push(check("liveUser", verdict(user_there, "fail"), &[("user", edition.live_user.clone())]));

    // Everything of the system goes into the ISO, accounts and homes included: the
    // live user is the only one that should be there.
    let others: Vec<String> = std::fs::read_to_string("/etc/passwd")
        .map(|text| {
            text.lines()
                .filter_map(|line| {
                    let fields: Vec<&str> = line.split(':').collect();
                    let uid: u32 = fields.get(2)?.parse().ok()?;
                    let shell = fields.get(6)?;
                    let human = (1000..60000).contains(&uid) && !shell.ends_with("nologin") && !shell.ends_with("false");
                    (human && fields[0] != edition.live_user).then(|| fields[0].to_string())
                })
                .collect()
        })
        .unwrap_or_default();
    list.push(check("otherUsers", verdict(others.is_empty(), "warn"), &[("users", others.join(", "))]));

    // The identity of the system must be the edition's: the ISO is made from this
    // system, so it would carry what these files say. They belong to the package
    // soplos-release, which keeps them away from base-files with dpkg-divert.
    let mut os = key_values("/usr/lib/os-release");
    if os.is_empty() {
        os = key_values("/etc/os-release");
    }
    let lsb = key_values("/etc/lsb-release");
    let shown = |map: &BTreeMap<String, String>, key: &str| map.get(key).cloned().unwrap_or_else(|| "-".to_string());
    // The version is not checked: the builder writes the one of the build in the copy
    // (a system of 2026.12 can make an ISO of 2027.01), so only the edition counts.
    let expected = edition.codename.clone();
    let official = edition::is_official(&edition.codename);
    if official {
        let os_ok = os.get("ID").map(String::as_str) == Some("soplos") && os.get("VERSION_CODENAME") == Some(&edition.codename);
        list.push(check(
            "identity",
            verdict(os_ok, "fail"),
            &[("name", shown(&os, "NAME")), ("version", shown(&os, "VERSION_ID")), ("codename", shown(&os, "VERSION_CODENAME")), ("expected", expected.clone())],
        ));
        let lsb_ok = lsb.get("DISTRIB_CODENAME") == Some(&edition.codename);
        list.push(check(
            "lsb",
            verdict(lsb_ok, "fail"),
            &[("version", shown(&lsb, "DISTRIB_RELEASE")), ("codename", shown(&lsb, "DISTRIB_CODENAME")), ("expected", expected)],
        ));
    } else {
        // An edition of the community is never the one the system was installed from:
        // the system carries the identity of its base, and the builder writes the one
        // of the edition in the copy. That is not a failure.
        list.push(check("identityDraft", "ok", &[("name", shown(&os, "NAME")), ("codename", shown(&os, "VERSION_CODENAME"))]));
        list.push(check("lsbDraft", "ok", &[("codename", shown(&lsb, "DISTRIB_CODENAME"))]));
    }
    match package_version("soplos-release") {
        // An update of the package would bring back the identity of the base edition
        // until the new edition has a repository of its own.
        Some(version) if !official => list.push(check("releaseDraft", "warn", &[("version", version), ("codename", shown(&os, "VERSION_CODENAME"))])),
        Some(version) => list.push(check("release", "ok", &[("version", version)])),
        None => list.push(check("release", "warn", &[])),
    }
    if let (Some(free), Some(used)) = (free, used) {
        list.push(check("space", verdict(free >= used, "warn"), &[("free", free.to_string()), ("used", used.to_string())]));
    }
    list.push(check("tree", verdict(Path::new(TREE_DIR).exists(), "warn"), &[("path", TREE_DIR.into())]));
    list.push(check("workDir", verdict(!Path::new(WORK_DIR).exists(), "warn"), &[("path", WORK_DIR.into())]));
    list
}

/// Everything the window shows of this system, for an edition.
#[tauri::command(async)]
pub fn inspect_system(codename: String) -> Result<SystemReport, String> {
    let edition = edition::load(&codename).ok_or_else(|| format!("unknown edition: {codename}"))?;
    let kernel = kernel_release();
    let free = df("avail", "/home");
    let used = df("used", "/");

    let checks = checks(&edition, &kernel, free, used);
    let fixes = super::fixes::fixes(&edition, &checks, &super::fixes::Context::read());

    let skel = Path::new("/etc/skel");
    let mut skel_entries = Vec::new();
    walk(skel, skel, 0, &mut skel_entries);
    let skel_truncated = skel_entries.len() > SKEL_LIMIT;
    skel_entries.truncate(SKEL_LIMIT);

    let boot = Path::new(TREE_DIR).join("boot");
    let iso_name = edition.iso_file_name(None);
    let static_present = live_tree::STATIC_FILES.iter().filter(|(path, _)| Path::new(TREE_DIR).join(path).exists()).count();

    Ok(SystemReport {
        checks,
        fixes,
        free,
        used,
        desktop: DesktopInfo {
            user: std::env::var("USER").unwrap_or_default(),
            skel_entries,
            skel_truncated,
            dconf: file_info(&skel.join(".config/dconf/user")),
        },
        initrd: InitrdInfo {
            vmlinuz: Path::new(&format!("/boot/vmlinuz-{kernel}")).exists(),
            initrd_link: Path::new(&format!("/boot/initrd.img-{kernel}")).exists(),
            firmware: FIRMWARE_DIRS.iter().map(|d| Found { path: d.to_string(), found: Path::new(d).exists() }).collect(),
            storage_drivers: words(STORAGE_DRIVERS),
            gpu_drivers: words(GPU_DRIVERS),
            input_drivers: words(INPUT_DRIVERS),
            tree_initrd: file_info(&boot.join("initrd.img")),
            tree_vmlinuz: file_info(&boot.join("vmlinuz")),
        },
        iso: IsoInfo {
            file: file_info(&Path::new("/home").join(&edition.live_user).join(&iso_name)),
            path: format!("/home/{}/{iso_name}", edition.live_user),
            tree_exists: Path::new(TREE_DIR).exists(),
            static_present,
            static_total: live_tree::STATIC_FILES.len(),
            squashfs: file_info(&Path::new(TREE_DIR).join("live/filesystem.squashfs")),
        },
        kernel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verdict_says_ok_or_how_bad() {
        assert_eq!(verdict(true, "fail"), "ok");
        assert_eq!(verdict(true, "warn"), "ok");
        assert_eq!(verdict(false, "warn"), "warn");
        assert_eq!(verdict(false, "fail"), "fail");
    }

    #[test]
    fn a_report_is_made_for_every_edition_and_refused_for_others() {
        for codename in ["boro", "tyron", "tyson"] {
            let report = inspect_system(codename.into()).unwrap();
            assert!(!report.kernel.is_empty());
            assert_eq!(report.iso.static_total, live_tree::STATIC_FILES.len());
            assert!(report.iso.path.ends_with(&format!("soplos-linux-{codename}-2026.12.iso")), "{}", report.iso.path);
            assert_eq!(report.initrd.firmware.len(), FIRMWARE_DIRS.len());
            // The checks of every edition have the ones that do not depend on the desktop.
            let ids: Vec<&str> = report.checks.iter().map(|c| c.id.as_str()).collect();
            for needed in [
                "privilege", "tool", "grubPlatforms", "package", "displayManager", "kernel", "initrdLink", "microcode", "liveUser", "otherUsers", "identity",
                "lsb", "release", "tree", "workDir",
            ] {
                assert!(ids.contains(&needed), "{codename} lacks {needed}");
            }
            assert!(report.checks.iter().all(|c| ["ok", "warn", "fail"].contains(&c.state.as_str())));
        }
        assert!(inspect_system("nope".into()).is_err());
    }

    #[test]
    fn only_gnome_asks_for_dconf() {
        let tools = |codename: &str| -> Vec<String> {
            let edition = edition::load(codename).unwrap();
            checks(&edition, "k", None, None).iter().filter(|c| c.id == "tool").filter_map(|c| c.values.get("name").cloned()).collect()
        };
        assert!(tools("boro").contains(&"dconf".to_string()));
        assert!(!tools("tyron").contains(&"dconf".to_string()));
        assert!(tools("tyson").contains(&"rsync".to_string()));
    }

    #[test]
    fn an_edition_of_the_community_is_not_failed_for_the_identity_of_its_base() {
        let sway = edition::NewEdition {
            name: "Soplos Linux Sway".into(),
            codename: "sway".into(),
            version: "2026.12".into(),
            desktop_id: "sway".into(),
            display_manager: "lightdm".into(),
        }
        .build();
        let list = checks(&sway, "k", None, None);
        let ids: Vec<&str> = list.iter().map(|c| c.id.as_str()).collect();
        // It has its own checks, and not the ones that ask the system to be the edition.
        assert!(ids.contains(&"identityDraft") && ids.contains(&"lsbDraft"));
        assert!(!ids.contains(&"identity") && !ids.contains(&"lsb"));
        assert!(list.iter().filter(|c| c.id.ends_with("Draft")).all(|c| c.state != "fail"));
        // The three of the family keep asking.
        let tyron = checks(&edition::load("tyron").unwrap(), "k", None, None);
        assert!(tyron.iter().any(|c| c.id == "identity") && tyron.iter().any(|c| c.id == "lsb"));
        assert!(!tyron.iter().any(|c| c.id.ends_with("Draft")));
    }

    #[test]
    fn the_space_check_needs_both_numbers() {
        let edition = edition::load("boro").unwrap();
        let has_space = |free, used| checks(&edition, "k", free, used).iter().any(|c| c.id == "space");
        assert!(!has_space(None, Some(1)));
        assert!(!has_space(Some(1), None));
        assert!(has_space(Some(2), Some(1)));
        let state = |free, used| checks(&edition, "k", Some(free), Some(used)).into_iter().find(|c| c.id == "space").unwrap().state;
        assert_eq!(state(10, 5), "ok");
        assert_eq!(state(5, 10), "warn");
    }
}
