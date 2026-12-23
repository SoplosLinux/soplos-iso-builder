// What changes from one edition to another lives in a data file, not in the
// code: /usr/share/soplos-iso-builder/editions/<codename>.json. A community
// edition (Sway, Niri...) only has to ship its own file. The files of the Soplos
// editions are also built into the program, so it works from the source tree too.
//
// The files were written from the scripts the ISOs were made with until now
// (`iso`, `initrd` and `gsettings` of Boro, Tyron and Tyson).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const EDITIONS_DIR: &str = "/usr/share/soplos-iso-builder/editions";

/// Left out of the copy of the system by every edition: the virtual file
/// systems, the logs and caches, the files of the machine (fstab, hostname,
/// resolv.conf), the work folders of the builder and the boot loader files that
/// the live session makes again. Four things the scripts did not exclude are left out
/// too: the keys of ssh and gnupg of whoever builds (an ISO is published), the ISOs
/// of earlier builds, which are made in the home of the live user and would end up inside
/// the next one, the settings of this builder, which is installed in the machine the ISO
/// is made from and must not be in the ISO, and the files that only describe the monitors of
/// a machine (GNOME, Plasma): an ISO starts on hardware nobody knows.
const COMMON_EXCLUDES: &[&str] = &[
    "/.distro/*",
    "/proc/*",
    "/sys/*",
    "/dev/*",
    "/tmp/*",
    "/run/*",
    "/mnt/*",
    "/media/*",
    "/lost+found",
    "/home/*/.xsession-errors*",
    "/home/*/.zsh_history",
    "/root/.cache/*",
    "/root/.bash_history",
    "/root/.ssh",
    "/root/.gnupg",
    "/home/*/.ssh",
    "/home/*/.gnupg",
    "/home/*/*.iso",
    "/root/.config/soplos-iso-builder",
    "/home/*/.config/soplos-iso-builder",
    "/home/*/.config/monitors.xml",
    "/home/*/.config/kwinoutputconfig.json",
    "/home/*/.local/share/kscreen",
    "/var/lib/dkms/*",
    "/var/log/*",
    "/var/cache/*",
    "/var/tmp/*",
    "/usr/share/doc/*",
    "/usr/src/*",
    "/usr/include/*",
    "/etc/fstab",
    "/etc/hostname",
    "/etc/resolv.conf",
    "/home/live-build",
    "/home/iso",
    "/home/*/.bash_history",
    "/home/*/.local/share/flatpak/*",
    "/var/lib/apt/lists/*",
    "/swapfile",
    "/boot/grub/grub.cfg",
    "/boot/grub/x86_64-efi/core.efi",
    "/boot/efi/*",
];

/// The rules the scripts did not have (see COMMON_EXCLUDES).
#[cfg(test)]
pub const BUILDER_EXCLUDES: [&str; 10] = [
    "--exclude=/root/.ssh",
    "--exclude=/root/.gnupg",
    "--exclude=/home/*/.ssh",
    "--exclude=/home/*/.gnupg",
    "--exclude=/home/*/*.iso",
    "--exclude=/root/.config/soplos-iso-builder",
    "--exclude=/home/*/.config/soplos-iso-builder",
    "--exclude=/home/*/.config/monitors.xml",
    "--exclude=/home/*/.config/kwinoutputconfig.json",
    "--exclude=/home/*/.local/share/kscreen",
];

/// The AppStream file that declares the distribution (the software centres show it as the
/// operating system and its releases). It belongs to the package `soplos-release`, it is the
/// same for the three editions of the family, and it lists one `<release>` per version.
pub const METAINFO_PATH: &str = "usr/share/metainfo/org.soploslinux.soplos.metainfo.xml";

/// The files that say which system and which version the ISO is, as the window lists them
/// (paths from the root of the system). The user can edit every one of them before building.
pub const IDENTITY_PATHS: [&str; 5] = [
    "/usr/lib/os-release",
    "/etc/lsb-release",
    "/etc/issue",
    "/etc/issue.net",
    "/usr/share/metainfo/org.soploslinux.soplos.metainfo.xml",
];

/// What `soplos-release` 1.0.1-3 brings, without its release: the base for a system that has
/// no such file (an edition of the community made from a system without the package).
const METAINFO_BASE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<component type="operating-system">
  <id>org.soploslinux.soplos</id>
  <name>Soplos Linux</name>
  <summary>GNU/Linux distribution focused on usability and modern desktop experience</summary>
  <description>
    <p>Soplos Linux is a modern, user-friendly GNU/Linux distribution with a focus on simplicity, performance, and a great out-of-the-box experience.</p>
  </description>
  <url type="homepage">https://soplos.org</url>
  <developer_name>Sergi Perich</developer_name>
  <metadata_license>CC0-1.0</metadata_license>
  <project_license>GPL-3.0+</project_license>
  <releases>
  </releases>
</component>
"#;

/// The metainfo of this system, when it has one.
pub fn system_metainfo() -> Option<String> {
    std::fs::read_to_string(format!("/{METAINFO_PATH}")).ok()
}

/// The metainfo with the release of this build: `existing` is the file of the system the ISO is
/// made from (or None for the base), and everything in it stays as it is except its releases,
/// which are replaced by the one of this build (`version` and `date`): the list does not grow
/// with every build. A file with no `</component>` is an error and not a guess.
pub fn metainfo_with_release(existing: Option<&str>, version: &str, date: &str) -> Result<String, String> {
    let text = existing.unwrap_or(METAINFO_BASE);
    let release = format!("<release version=\"{version}\" date=\"{date}\"/>");
    // Every release is taken out: the ones that close on their line and the ones with content.
    let mut kept: Vec<&str> = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if inside {
            inside = !trimmed.contains("</release>");
            continue;
        }
        if trimmed.starts_with("<release ") || trimmed == "<release>" {
            inside = !trimmed.ends_with("/>") && !trimmed.contains("</release>");
            continue;
        }
        kept.push(line);
    }
    let mut out = kept.join("\n");
    out.push('\n');
    if let Some(at) = out.find("<releases>") {
        let end = at + "<releases>".len();
        out.insert_str(end, &format!("\n    {release}"));
    } else if let Some(at) = out.find("<releases/>") {
        out.replace_range(at..at + "<releases/>".len(), &format!("<releases>\n    {release}\n  </releases>"));
    } else if let Some(at) = out.find("</component>") {
        out.insert_str(at, &format!("  <releases>\n    {release}\n  </releases>\n"));
    } else {
        return Err("the metainfo has no </component>: it is not the file of a distribution".into());
    }
    Ok(out)
}

/// Always the last rules of the copy, as in the scripts.
const INCLUDES: &[&str] = &["/boot/", "/boot/grub/"];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IsoNames {
    /// Name of the ISO file; `{codename}` and `{version}` are replaced.
    pub file_name: String,
    /// Volume label of the ISO. The boot entries ask for it (`root=live:LABEL=...`).
    pub volume_id: String,
    /// Host name written in the copy.
    pub hostname: String,
}

/// The words of the files of the ISO that name the edition.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TreeTexts {
    /// The name in the boot menu: "Soplos Boro - Live".
    pub menu_name: String,
    /// `.disk/info`
    pub disk_info: String,
    /// The line of the boot theme that welcomes the user.
    pub welcome_text: String,
    /// `Label` of `dists/stable/Release`.
    pub release_label: String,
    /// `Description` of `dists/stable/Release`.
    pub release_description: String,
}

/// A link the skel has: `path` (from the skel) points to `target`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkelLink {
    pub path: String,
    pub target: String,
}

/// What is taken out of a file of the skel after it is copied from the home of the user: what
/// belongs to the machine and not to the desktop (the names of the monitors of a virtual
/// machine, a path of the home).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkelClean {
    /// The file, from the skel.
    pub path: String,
    /// Every line that has one of these texts goes out.
    #[serde(default)]
    pub drop_lines_containing: Vec<String>,
    /// Every `<property name="...">` of an XML file whose name begins with one of these goes
    /// out, with what is inside it.
    #[serde(default)]
    pub drop_property_blocks: Vec<String>,
}

/// The settings of the desktop that are taken from the home of the user to /etc/skel
/// (`skelExport` "sync"): an allowed list of files, never "everything".
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkelSync {
    /// Files (or folders) of the home, from the home, copied to the same place of the skel.
    #[serde(default)]
    pub sync: Vec<String>,
    /// Links the skel must have.
    #[serde(default)]
    pub links: Vec<SkelLink>,
    /// What is taken out of the files after the copy.
    #[serde(default)]
    pub clean: Vec<SkelClean>,
}

/// What depends on the desktop of the edition.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DesktopProfile {
    /// "gnome", "xfce", "plasma"...
    pub id: String,
    /// How the settings of the desktop are saved to /etc/skel: "gnome-dconf" (the dump of
    /// dconf), "sync" (the files of `skel`, from the home of the user), or "none".
    pub skel_export: String,
    /// The files, links and cleaning of the "sync" way.
    #[serde(default)]
    pub skel: SkelSync,
    /// Folders of /etc/skel copied to the home of the live user in the copy.
    #[serde(default)]
    pub inject_into_live_user: Vec<String>,
    /// Left out of the copy, besides the common list.
    #[serde(default)]
    pub extra_excludes: Vec<String>,
    /// Removed from the home of the live user, in the copy.
    #[serde(default)]
    pub cleanup_home: Vec<String>,
    /// Removed from the copy; absolute paths inside it.
    #[serde(default)]
    pub cleanup_root: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Edition {
    pub codename: String,
    pub name: String,
    /// The version the ISO carries by default, "2026.12".
    pub version: String,
    pub iso: IsoNames,
    pub live_user: String,
    /// "gdm3", "lightdm" or "plasmalogin": the session manager the checks look for.
    pub display_manager: String,
    pub tree: TreeTexts,
    pub desktop: DesktopProfile,
}

impl Edition {
    /// The name of the ISO file for a version (the default one when None).
    pub fn iso_file_name(&self, version: Option<&str>) -> String {
        self.iso
            .file_name
            .replace("{codename}", &self.codename)
            .replace("{version}", version.unwrap_or(&self.version))
    }

    /// The rules of rsync for the copy: what every edition leaves out, what this
    /// desktop adds, and the two `include` rules last.
    pub fn rsync_filters(&self) -> Vec<String> {
        let mut rules: Vec<String> = Vec::new();
        for path in COMMON_EXCLUDES.iter().map(|p| p.to_string()).chain(self.desktop.extra_excludes.iter().cloned()) {
            rules.push(format!("--exclude={path}"));
        }
        rules.extend(INCLUDES.iter().map(|p| format!("--include={p}")));
        rules
    }

    /// The files that tell which edition a system is, written as the package
    /// `soplos-release` of each edition writes them: the only ones that change from
    /// one edition to another (the rest of what the package brings is of the whole
    /// family). A variant of the community is still Soplos, so `ID` and the
    /// addresses are the family's. Paths are relative to the root of the system.
    pub fn identity_files(&self, version: &str) -> Vec<(&'static str, String)> {
        let mut letters = self.codename.chars();
        let capitalized: String = letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default();
        vec![
            (
                "usr/lib/os-release",
                format!(
                    "PRETTY_NAME=\"{name}\"\nNAME=\"{name}\"\nVERSION=\"{capitalized}\"\nVERSION_ID=\"{version}\"\nVERSION_CODENAME={codename}\nID=soplos\nID_LIKE=debian\n\
                     HOME_URL=\"https://soplos.org/\"\nSUPPORT_URL=\"https://soplos.org/wiki/\"\nBUG_REPORT_URL=\"https://github.com/SoplosLinux/\"\n",
                    name = self.name,
                    version = version,
                    codename = self.codename,
                ),
            ),
            (
                "etc/lsb-release",
                format!(
                    "DISTRIB_ID=soplos\nDISTRIB_RELEASE={}\nDISTRIB_CODENAME={}\nDISTRIB_DESCRIPTION=\"{}\"\n",
                    version, self.codename, self.name
                ),
            ),
            ("etc/issue", format!("{}\n", self.name)),
            ("etc/issue.net", format!("{}\n", self.name)),
        ]
    }

    /// A community file can name things that end up in paths and commands: only
    /// plain names are accepted.
    pub fn is_valid(&self) -> bool {
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
        let safe_path = |s: &String| !s.is_empty() && !s.split('/').any(|part| part == "..") && !s.contains('\n');
        // The texts go inside quotes of GRUB and of its theme: no quotes, no
        // escapes, no variables and no line breaks.
        let text = |s: &String| !s.is_empty() && !s.chars().any(|c| matches!(c, '"' | '\\' | '$' | '`' | '\n' | '\r' | '{' | '}'));
        plain(&self.codename)
            && plain(&self.live_user)
            && plain(&self.iso.volume_id)
            && plain(&self.iso.hostname)
            && plain(&self.display_manager)
            && plain(&self.desktop.id)
            && text(&self.name)
            && text(&self.tree.menu_name)
            && text(&self.tree.disk_info)
            && text(&self.tree.welcome_text)
            && text(&self.tree.release_label)
            && text(&self.tree.release_description)
            && !self.iso.file_name.contains('/')
            && self.iso.file_name.ends_with(".iso")
            && self.version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
            && self.desktop.extra_excludes.iter().all(safe_path)
            && self.desktop.cleanup_home.iter().all(|p| safe_path(p) && !p.starts_with('/'))
            && self.desktop.cleanup_root.iter().all(|p| safe_path(p) && p.starts_with('/'))
            && self.desktop.inject_into_live_user.iter().all(|p| safe_path(p) && !p.starts_with('/'))
            && ["gnome-dconf", "sync", "none"].contains(&self.desktop.skel_export.as_str())
            && self.desktop.skel.sync.iter().all(|p| safe_path(p) && !p.starts_with('/'))
            && self.desktop.skel.links.iter().all(|l| safe_path(&l.path) && !l.path.starts_with('/') && l.target.starts_with('/') && !l.target.contains('\n'))
            && self.desktop.skel.clean.iter().all(|c| {
                safe_path(&c.path)
                    && !c.path.starts_with('/')
                    && c.drop_lines_containing.iter().chain(&c.drop_property_blocks).all(|t| !t.is_empty() && !t.contains('\n'))
            })
    }
}

const BUILT_IN: &[(&str, &str)] = &[
    ("boro", include_str!("../resources/editions/boro.json")),
    ("tyron", include_str!("../resources/editions/tyron.json")),
    ("tyson", include_str!("../resources/editions/tyson.json")),
    ("sway", include_str!("../resources/editions/sway.json")),
];

fn parse(text: &str) -> Option<Edition> {
    serde_json::from_str::<Edition>(text).ok().filter(Edition::is_valid)
}

/// The editions of the Soplos family: nobody can make another one with these names.
const RESERVED: [&str; 4] = ["boro", "tyron", "tyson", "sway"];

/// Whether an edition is one of the family's, whose identity files come in the
/// package `soplos-release` of its repository.
pub fn is_official(codename: &str) -> bool {
    RESERVED.contains(&codename)
}

/// The folder of the editions the user makes with the builder: it is the user's
/// own, so making one needs no administrator rights.
pub fn user_dir() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config.join("soplos-iso-builder/editions"))
}

/// The file of an edition in a folder; its name has to be the codename.
fn from_dir(dir: &Path, codename: &str) -> Option<Edition> {
    let edition = fs::read_to_string(dir.join(format!("{codename}.json"))).ok().and_then(|text| parse(&text))?;
    (edition.codename == codename).then_some(edition)
}

/// The data of an edition: the installed file wins over the built-in one, and
/// those over the ones the user made.
pub fn load(codename: &str) -> Option<Edition> {
    let plain = !codename.is_empty() && codename.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !plain {
        return None;
    }
    from_dir(Path::new(EDITIONS_DIR), codename)
        .or_else(|| BUILT_IN.iter().find(|(name, _)| *name == codename).and_then(|(_, text)| parse(text)))
        .or_else(|| user_dir().and_then(|dir| from_dir(&dir, codename)))
}

/// Every edition the builder knows: the Soplos ones first, then the ones found
/// in the editions folder and in the one of the user, by name.
pub fn list() -> Vec<Edition> {
    let mut editions: Vec<Edition> = BUILT_IN.iter().filter_map(|(name, _)| load(name)).collect();
    let mut found: Vec<Edition> = Vec::new();
    for dir in [Some(PathBuf::from(EDITIONS_DIR)), user_dir()].into_iter().flatten() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let Some(edition) = fs::read_to_string(&path).ok().and_then(|text| parse(&text)) else { continue };
            let taken = editions.iter().chain(found.iter()).any(|known| known.codename == edition.codename);
            if edition.codename == stem && !taken {
                found.push(edition);
            }
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    editions.extend(found);
    editions
}

/// What the form of a new edition asks for. The rest has the values the Soplos
/// editions have, and can be changed in the file afterwards.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewEdition {
    /// "Soplos Linux Sway".
    pub name: String,
    /// "sway": lowercase letters, digits and hyphens.
    pub codename: String,
    pub version: String,
    /// The id of the desktop: "sway", "niri"...
    pub desktop_id: String,
    /// "gdm3", "lightdm" or "plasmalogin".
    pub display_manager: String,
}

impl NewEdition {
    pub fn build(&self) -> Edition {
        let name = self.name.trim().to_string();
        let menu_name = name.strip_prefix("Soplos Linux ").map(|rest| format!("Soplos {rest}")).unwrap_or_else(|| name.clone());
        Edition {
            codename: self.codename.trim().to_string(),
            version: self.version.trim().to_string(),
            iso: IsoNames {
                file_name: "soplos-linux-{codename}-{version}.iso".into(),
                volume_id: "soplos-linux-live".into(),
                hostname: "soplos".into(),
            },
            live_user: "liveuser".into(),
            display_manager: self.display_manager.trim().to_string(),
            tree: TreeTexts {
                menu_name,
                disk_info: name.clone(),
                welcome_text: format!("Welcome to {name}"),
                release_label: name.clone(),
                release_description: format!("{name} (Live)"),
            },
            desktop: DesktopProfile {
                id: self.desktop_id.trim().to_string(),
                skel_export: "none".into(),
                skel: SkelSync::default(),
                inject_into_live_user: vec![],
                extra_excludes: vec!["/home/*/.mozilla".into(), "/home/*/.cache".into(), "/home/*/.local/share/Trash".into()],
                cleanup_home: vec![".local/share/recently-used.xbel".into()],
                cleanup_root: vec![],
            },
            name,
        }
    }
}

/// Saves a new edition in the folder of the user. It is refused when the
/// codename is one of the family, is not lowercase, or already exists.
pub fn create_user_edition(edition: &Edition) -> Result<PathBuf, String> {
    if !edition.is_valid() {
        return Err("the edition has names that are not allowed".into());
    }
    let codename = &edition.codename;
    if codename != &codename.to_lowercase() {
        return Err("the codename must be in lowercase".into());
    }
    if RESERVED.contains(&codename.as_str()) || load(codename).is_some() {
        return Err(format!("the codename {codename} is already in use"));
    }
    let dir = user_dir().ok_or("the folder of the user was not found")?;
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{codename}.json"));
    let text = serde_json::to_string_pretty(edition).map_err(|e| e.to_string())?;
    fs::write(&path, format!("{text}\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn edition(codename: &str) -> Edition {
        load(codename).unwrap_or_else(|| panic!("{codename} does not load"))
    }

    #[test]
    fn the_built_in_editions_load() {
        for (codename, _) in BUILT_IN {
            let e = edition(codename);
            assert_eq!(&e.codename, codename);
            assert_eq!(e.iso.volume_id, "soplos-linux-live");
            assert_eq!(e.live_user, "liveuser");
        }
        assert_eq!(list().iter().map(|e| e.codename.as_str()).collect::<Vec<_>>()[..4], ["boro", "tyron", "tyson", "sway"]);
    }

    #[test]
    fn the_iso_names_are_the_ones_of_the_scripts() {
        assert_eq!(edition("boro").iso_file_name(None), "soplos-linux-boro-2026.12.iso");
        assert_eq!(edition("tyron").iso_file_name(None), "soplos-linux-tyron-2026.12.iso");
        assert_eq!(edition("tyson").iso_file_name(Some("2027.01")), "soplos-linux-tyson-2027.01.iso");
    }

    #[test]
    fn every_edition_copies_what_its_script_copied() {
        // (rules in the script, of which `include`) plus the ten the scripts did not have
        // (BUILDER_EXCLUDES): Boro 57, Tyron 38, Tyson 40.
        for (codename, total) in [("boro", 67), ("tyron", 48), ("tyson", 50)] {
            let rules = edition(codename).rsync_filters();
            assert_eq!(rules.len(), total, "{codename}");
            let unique: BTreeSet<_> = rules.iter().collect();
            assert_eq!(unique.len(), rules.len(), "{codename} repeats a rule");
            // The two include rules are the last ones, as in the scripts.
            assert_eq!(rules[rules.len() - 2..], ["--include=/boot/", "--include=/boot/grub/"], "{codename}");
            assert!(rules[..rules.len() - 2].iter().all(|r| r.starts_with("--exclude=")), "{codename}");
        }
    }

    #[test]
    fn what_is_only_of_one_desktop_stays_there() {
        let has = |codename: &str, path: &str| edition(codename).rsync_filters().contains(&format!("--exclude={path}"));
        assert!(has("boro", "/home/*/.config/gtk-4.0/bookmarks"));
        assert!(!has("tyron", "/home/*/.config/gtk-4.0/bookmarks"));
        assert!(has("tyson", "/var/lib/tpm2-tss/*"));
        assert!(!has("boro", "/var/lib/tpm2-tss/*"));
        assert!(has("tyron", "/home/*/Plantillas") && has("tyson", "/home/*/Plantillas") && !has("boro", "/home/*/Plantillas"));
        assert!(has("boro", "/boot/efi/*") && has("tyron", "/boot/efi/*") && has("tyson", "/boot/efi/*"));
    }

    #[test]
    fn each_desktop_saves_its_settings_its_own_way() {
        // GNOME by the dump of dconf, Xfce and Plasma by the files of the home.
        assert_eq!(edition("boro").desktop.skel_export, "gnome-dconf");
        assert_eq!(edition("boro").desktop.inject_into_live_user, [".config/dconf"]);
        for codename in ["tyron", "tyson"] {
            let desktop = edition(codename).desktop;
            assert_eq!(desktop.skel_export, "sync");
            assert!(desktop.inject_into_live_user.is_empty());
            assert!(desktop.skel.sync.len() > 40, "{codename}");
            // No file is listed twice, no secret is listed, and the two links are the ones of the Soplos themes.
            let unique: BTreeSet<_> = desktop.skel.sync.iter().collect();
            assert_eq!(unique.len(), desktop.skel.sync.len(), "{codename} lists a file twice");
            for secret in [".ssh", ".gnupg", ".mozilla", "token", "credentials", ".netrc", "cookies", "chromium", "BraveSoftware"] {
                assert!(!desktop.skel.sync.iter().any(|p| p.contains(secret)), "{codename}: {secret}");
            }
            assert_eq!(desktop.skel.links.len(), 2, "{codename}");
            assert!(desktop.skel.links.iter().all(|l| l.path.starts_with(".themes/Soplos-") && l.target == format!("/usr/share/themes/{}", &l.path[8..])));
        }
    }

    #[test]
    fn what_the_skel_has_is_either_taken_from_the_home_or_left_as_it_is_on_purpose() {
        // The skels of the VMs (shared in isobuilder/): every file is in the allowed list, or one
        // of the few left out until the user decides what to do with it.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../isobuilder");
        if !root.is_dir() {
            return;
        }
        let left_out: [(&str, &[&str]); 2] = [
            ("tyron", &[".config/dconf/user"]),
            ("tyson", &[".config/dconf/user", ".config/kactivitymanagerd-statsrc", ".config/drkonqirc", ".config/fastfetch/config.jsonc.bak"]),
        ];
        for (codename, aside) in left_out {
            let skel = root.join(codename).join("skel");
            let list = edition(codename).desktop.skel.sync;
            let mut found = Vec::new();
            fn walk(dir: &std::path::Path, base: &std::path::Path, out: &mut Vec<String>) {
                for entry in std::fs::read_dir(dir).unwrap().flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        walk(&path, base, out);
                    } else {
                        out.push(path.strip_prefix(base).unwrap().display().to_string());
                    }
                }
            }
            walk(&skel, &skel, &mut found);
            for file in found {
                let listed = list.iter().any(|p| &file == p || file.starts_with(&format!("{p}/")));
                let apart = aside.contains(&file.as_str()) || crate::official::is_retired(&file);
                // The links of .themes are not in the copy shared by SMB: only real files count here.
                assert!(listed || apart, "{codename}: {file} is in the skel and in neither list");
                assert!(!(listed && apart), "{codename}: {file} is in both lists");
            }
            // And everything listed exists in the skel of the VM, but for what was added later.
            for p in list.iter().filter(|p| !crate::official::new_skel_files(codename).contains(&p.as_str())) {
                assert!(skel.join(p).exists(), "{codename}: {p} is listed and the skel has not got it");
            }
        }
    }

    #[test]
    fn a_file_with_odd_names_is_refused() {
        let good = include_str!("../resources/editions/boro.json");
        assert!(parse(good).is_some());
        for (from, to) in [
            ("\"soplos-linux-{codename}-{version}.iso\"", "\"../x-{codename}.iso\""),
            ("\"soplos-linux-{codename}-{version}.iso\"", "\"{codename}.img\""),
            ("\"hostname\": \"soplos\"", "\"hostname\": \"so plos; rm\""),
            ("\"menuName\": \"Soplos Boro\"", "\"menuName\": \"Soplos \\\" {\\n boot\""),
            ("\"welcomeText\": \"Welcome to Soplos Linux Boro\"", "\"welcomeText\": \"Hi $USER\""),
            ("\"codename\": \"boro\"", "\"codename\": \"boro/../x\""),
            ("\".mozilla\"", "\"../../etc\""),
            ("\"/etc/skel/.local/share/gnome-shell/notifications\"", "\"etc/skel\""),
        ] {
            assert!(good.contains(from), "{from}");
            assert!(parse(&good.replace(from, to)).is_none(), "{to}");
        }
    }

    fn new_edition(name: &str, codename: &str) -> NewEdition {
        NewEdition {
            name: name.into(),
            codename: codename.into(),
            version: "2026.12".into(),
            desktop_id: "sway".into(),
            display_manager: "lightdm".into(),
        }
    }

    #[test]
    fn a_new_edition_has_what_the_family_has() {
        let edition = new_edition("Soplos Linux Sway", "sway").build();
        assert!(edition.is_valid());
        assert_eq!(edition.name, "Soplos Linux Sway");
        assert_eq!(edition.tree.menu_name, "Soplos Sway");
        assert_eq!(edition.tree.welcome_text, "Welcome to Soplos Linux Sway");
        assert_eq!(edition.tree.release_description, "Soplos Linux Sway (Live)");
        assert_eq!(edition.iso_file_name(None), "soplos-linux-sway-2026.12.iso");
        assert_eq!((edition.live_user.as_str(), edition.iso.volume_id.as_str()), ("liveuser", "soplos-linux-live"));
        assert_eq!(edition.desktop.skel_export, "none");
        // It is a file the builder reads back as it wrote it.
        let again = parse(&serde_json::to_string_pretty(&edition).unwrap()).expect("the file parses");
        assert_eq!(again.codename, "sway");
        assert_eq!(again.rsync_filters(), edition.rsync_filters());
        // A name that is not a Soplos one is its own menu name.
        assert_eq!(new_edition("Mi Distro", "mi").build().tree.menu_name, "Mi Distro");
    }

    #[test]
    fn the_identity_files_say_what_the_packages_of_the_family_say() {
        let files = |codename: &str| edition(codename).identity_files("2026.12");
        let os_release = |codename: &str| files(codename).into_iter().find(|(p, _)| *p == "usr/lib/os-release").unwrap().1;
        let boro = os_release("boro");
        assert!(boro.starts_with("PRETTY_NAME=\"Soplos Linux Boro\"\nNAME=\"Soplos Linux Boro\"\nVERSION=\"Boro\"\nVERSION_ID=\"2026.12\"\nVERSION_CODENAME=boro\nID=soplos\nID_LIKE=debian\n"));
        assert!(boro.ends_with("BUG_REPORT_URL=\"https://github.com/SoplosLinux/\"\n"));
        let lsb = files("tyson").into_iter().find(|(p, _)| *p == "etc/lsb-release").unwrap().1;
        assert_eq!(lsb, "DISTRIB_ID=soplos\nDISTRIB_RELEASE=2026.12\nDISTRIB_CODENAME=tyson\nDISTRIB_DESCRIPTION=\"Soplos Linux Tyson\"\n");
        let paths: Vec<&str> = files("tyron").iter().map(|(p, _)| *p).collect();
        assert_eq!(paths, ["usr/lib/os-release", "etc/lsb-release", "etc/issue", "etc/issue.net"]);
        // A variant is still Soplos: it changes its name, its codename and its version.
        let sway = new_edition("Soplos Linux Sway", "sway").build();
        let text = &sway.identity_files("2026.12")[0].1;
        assert!(text.contains("NAME=\"Soplos Linux Sway\"\nVERSION=\"Sway\"\n") && text.contains("VERSION_CODENAME=sway\nID=soplos\n"));
    }

    #[test]
    fn the_metainfo_gets_only_the_release_of_the_build() {
        let package = METAINFO_BASE.replace("<releases>\n  </releases>", "<releases>\n    <release version=\"2026.12\" date=\"2026-12-01\"/>\n  </releases>");
        let text = metainfo_with_release(Some(&package), "2027.01", "2027-01-15").unwrap();
        // The old release is gone, the new one is the only one, the rest of the file is untouched.
        assert_eq!(text.matches("<release ").count(), 1);
        assert!(text.contains("<release version=\"2027.01\" date=\"2027-01-15\"/>") && !text.contains("2026"));
        assert_eq!(text.replace("2027.01\" date=\"2027-01-15", "2026.12\" date=\"2026-12-01"), package);
        // A build made again, or on the file of an earlier build, never piles up lines.
        let again = metainfo_with_release(Some(&text), "2027.01", "2027-02-01").unwrap();
        assert_eq!(again.matches("<release ").count(), 1);
        assert!(again.contains("date=\"2027-02-01\"") && !again.contains("2027-01-15"));
        // Many releases, some with content, become one.
        let many = "<component>\n  <releases>\n    <release version=\"3\" date=\"d\"/>\n    <release version=\"2\" date=\"d\">\n      <description><p>x</p></description>\n    </release>\n    <release version=\"1\" date=\"d\"/>\n  </releases>\n</component>\n";
        let one = metainfo_with_release(Some(many), "4", "2027-01-01").unwrap();
        assert_eq!(one, "<component>\n  <releases>\n    <release version=\"4\" date=\"2027-01-01\"/>\n  </releases>\n</component>\n");
        // A system with no metainfo gets the base, with the one release.
        let base = metainfo_with_release(None, "2027.01", "2027-01-15").unwrap();
        assert!(base.contains("<id>org.soploslinux.soplos</id>") && base.matches("<release ").count() == 1);
        assert!(base.ends_with("</component>\n"));
        // Other shapes of the file.
        assert!(metainfo_with_release(Some("<component>\n  <releases/>\n</component>\n"), "1", "2027-01-01").unwrap().contains("<releases>\n    <release version=\"1\""));
        assert!(metainfo_with_release(Some("<component>\n</component>\n"), "1", "2027-01-01").unwrap().contains("<releases>"));
        assert!(metainfo_with_release(Some("not a metainfo"), "1", "2027-01-01").is_err());
    }

    #[test]
    fn the_metainfo_of_the_package_is_what_the_base_says() {
        // The base is what soplos-release 1.0.1-3 brings, with no release.
        let deb = std::path::Path::new("/home").join(std::env::var("USER").unwrap_or_default()).join("Descargas/SoplosApps/tyron/beta/core/soplos-release_1.0.1-3_all.deb");
        if !deb.is_file() {
            return;
        }
        let out = std::process::Command::new("dpkg-deb").arg("--fsys-tarfile").arg(&deb).output();
        let Ok(out) = out else { return };
        let tar = std::process::Command::new("tar").args(["-xO", "./usr/share/metainfo/org.soploslinux.soplos.metainfo.xml"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn();
        let Ok(mut tar) = tar else { return };
        std::io::Write::write_all(&mut tar.stdin.take().unwrap(), &out.stdout).unwrap();
        let text = String::from_utf8(tar.wait_with_output().unwrap().stdout).unwrap();
        let made = metainfo_with_release(None, "2026.12", "2026-12-01").unwrap();
        assert_eq!(made, text);
        eprintln!("metainfo compared with the package: equal");
    }

    #[test]
    fn the_identity_files_follow_the_version_that_is_asked_for() {
        let files = edition("tyron").identity_files("2027.01");
        let text = |path: &str| files.iter().find(|(p, _)| *p == path).unwrap().1.clone();
        assert!(text("usr/lib/os-release").contains("VERSION_ID=\"2027.01\"\n"));
        assert!(text("etc/lsb-release").contains("DISTRIB_RELEASE=2027.01\n"));
        assert!(!files.iter().any(|(_, t)| t.contains("2026.12")));
    }

    #[test]
    fn only_the_four_of_the_family_are_official() {
        assert!(is_official("boro") && is_official("tyron") && is_official("tyson") && is_official("sway"));
        assert!(!is_official("niri") && !is_official(""));
    }

    #[test]
    fn a_new_edition_with_odd_names_is_refused() {
        for (name, codename) in [("Sway \"x\"", "sway"), ("Sway {x}", "sway"), ("Sway", "sw ay"), ("Sway", "../sway"), ("", "sway"), ("Sway", "")] {
            let edition = new_edition(name, codename).build();
            assert!(!edition.is_valid(), "{name:?} {codename:?}");
        }
    }

    #[test]
    fn the_names_of_the_family_cannot_be_taken() {
        for reserved in ["boro", "tyron", "tyson", "sway"] {
            let edition = new_edition("Soplos Linux Otra", reserved).build();
            assert!(create_user_edition(&edition).unwrap_err().contains("already in use"), "{reserved}");
        }
        let upper = new_edition("Soplos Linux Sway", "Sway").build();
        assert!(create_user_edition(&upper).unwrap_err().contains("lowercase"));
    }

    #[test]
    fn an_unknown_edition_does_not_load() {
        assert!(load("nope").is_none());
        assert!(load("../boro").is_none());
        assert!(load("").is_none());
    }
}
