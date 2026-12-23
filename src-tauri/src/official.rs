// The official ISOs of Soplos (Boro, Tyron and Tyson), built as they always were: from the
// machine as it is. Nothing here generates or fixes anything. The tree of the ISO (/home/iso),
// /etc/skel, the identity of the system and the home of the live user are the user's work and
// are used as they are; the build writes only what the user chose in the window.
//
// The settings of each edition are the user's: the first time they are the ones of the scripts
// the ISOs were made with (`iso_scripts` of each edition), and once saved they are read from
// ~/.config/soplos-iso-builder/official/<codename>.json. The window sends them whole to the
// helper, which checks them again: it runs as root and does not trust them more than a file.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The editions of this section.
pub const OFFICIAL: [&str; 4] = ["boro", "tyron", "tyson", "sway"];

/// Compressions mksquashfs knows and the user can choose.
pub const COMPRESSIONS: [&str; 4] = ["xz", "zstd", "gzip", "lz4"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OfficialConfig {
    pub codename: String,
    /// The version of this ISO: it goes in the name of the file.
    pub version: String,
    /// The name of the ISO file; `{version}` is replaced by the version.
    pub iso_name: String,
    pub volume_id: String,
    /// The folder where the ISO is left, and the user who owns it.
    pub output_dir: String,
    pub owner: String,
    /// What /etc/hostname says in the ISO.
    pub hostname: String,
    /// The user of the live session, in the copy.
    pub live_user: String,
    /// Script `gsettings` (Boro): the settings of GNOME of `dconf_user` compiled to /etc/skel.
    pub dconf_to_skel: bool,
    pub dconf_user: String,
    /// The settings of the desktop of `skel_user` copied, file by file, to /etc/skel (Tyron and
    /// Tyson, as `gsettings` does for Boro): the files of `skel_files`, the links of
    /// `skel_links` ("path -> target") and, with `skel_clean`, the names of the monitors and the
    /// paths of this machine taken out of them.
    #[serde(default)]
    pub files_to_skel: bool,
    #[serde(default)]
    pub skel_user: String,
    #[serde(default)]
    pub skel_files: Vec<String>,
    #[serde(default)]
    pub skel_links: Vec<String>,
    #[serde(default)]
    pub skel_clean: bool,
    /// The dconf of /etc/skel copied to the live user in the copy (script `iso` of Boro).
    pub dconf_to_live_user: bool,
    /// Script `initrd`: the initrd and the kernel of the live session made again in /home/iso/boot.
    pub make_initrd: bool,
    /// Rules of rsync, as `--exclude=` and `--include=`.
    pub excludes: Vec<String>,
    pub includes: Vec<String>,
    /// Paths removed from the copy (a `*` matches any name inside one folder).
    pub cleanup: Vec<String>,
    /// The session manager of GNOME must have all its libraries in the copy (script `iso` of Boro).
    pub check_gdm: bool,
    /// ISO Builder is installed in the machine and is taken out of the copy.
    pub remove_builder: bool,
    pub compression: String,
    /// The date of the release, `2027-01-15`, for the metainfo; empty is the day of the build.
    #[serde(default)]
    pub release_date: String,
    /// Files of identity written in the copy as the user wrote them (path -> text). The others
    /// are the ones of the machine with the version of this ISO in them (`with_version`).
    #[serde(default)]
    pub identity: BTreeMap<String, String>,
    /// The rules the program has added to `excludes` (see `with_new_rules`).
    #[serde(default)]
    pub rules_version: u32,
}

/// The rules of rsync the three scripts share.
const SHARED_EXCLUDES: [&str; 22] = [
    "/dev/*",
    "/proc/*",
    "/sys/*",
    "/tmp/*",
    "/run/*",
    "/mnt/*",
    "/media/*",
    "/lost+found",
    "/home/live-build",
    "/home/iso",
    "/var/log/*",
    "/.distro/*",
    "/var/cache/*",
    "/var/tmp/*",
    "/var/lib/apt/lists/*",
    "/var/lib/dkms/*",
    "/home/*/.bash_history",
    "/home/*/.local/share/flatpak/*",
    "/home/*/.xsession-errors*",
    "/home/*/.zsh_history",
    "/root/.cache/*",
    "/root/.bash_history",
];

const SHARED_TAIL: [&str; 9] = [
    "/usr/share/doc/*",
    "/usr/src/*",
    "/usr/include/*",
    "/swapfile",
    "/etc/fstab",
    "/etc/hostname",
    "/etc/resolv.conf",
    "/boot/grub/grub.cfg",
    "/boot/grub/x86_64-efi/core.efi",
];

/// Two rules the scripts did not have, shown in the list so the user can take them out: the
/// ISOs left in the home by earlier builds, and the settings of the builder itself.
const BUILDER_EXCLUDES: [&str; 2] = ["/home/*/*.iso", "/home/*/.config/soplos-iso-builder"];

/// The traces of whoever used the machine: browsing, recent files and histories, of every user, of
/// root and of the skel. The scripts knew `.mozilla`, but Firefox keeps its profile in
/// `.config/mozilla` now, and the text editor of GNOME has its own list of recent files. None of
/// them is a setting of the desktop.
const LEFTOVERS: [&str; 36] = [
    "/home/*/.mozilla",
    "/home/*/.config/mozilla",
    "/home/*/.local/share/recently-used.xbel*",
    "/home/*/.local/share/RecentDocuments",
    "/home/*/.local/share/org.gnome.TextEditor",
    "/home/*/.local/share/gnome-shell/session-active-history.json",
    "/home/*/.local/share/ark/ark_recentfiles",
    "/home/*/.local/share/gwenview/recentfolders",
    "/home/*/.local/share/fish/fish_history",
    "/home/*/.local/share/nano/search_history",
    "/home/*/.local/state/lesshst",
    "/home/*/.bash_history*",
    "/home/*/.zsh_history",
    "/home/*/.python_history",
    "/home/*/.lesshst",
    "/home/*/.viminfo",
    "/home/*/.wget-hsts",
    "/home/*/.ssh/agent",
    "/home/*/.Xauthority",
    "/root/.mozilla",
    "/root/.config/mozilla",
    "/root/.local/share/recently-used.xbel*",
    "/root/.local/share/nano/search_history",
    "/root/.local/share/Trash",
    "/root/.local/state/lesshst",
    "/root/.bash_history*",
    "/root/.zsh_history",
    "/root/.python_history",
    "/root/.lesshst",
    "/root/.viminfo",
    "/root/.wget-hsts",
    "/root/.ssh/agent",
    "/root/.Xauthority",
    "/root/.xsession-errors*",
    "/etc/skel/.config/mozilla",
    "/etc/skel/.local/share/gnome-shell/session-active-history.json",
];

/// The terminals and the shell Soplos no longer has: Soplos Terminal took their place. What is left
/// of them in a home or in the skel does not go into the ISO, nor do their files to the skel.
const RETIRED: [&str; 3] = ["fish", "ghostty", "kitty"];

fn retired_rules() -> Vec<String> {
    ["/home/*", "/etc/skel"].iter().flat_map(|home| RETIRED.iter().map(move |name| format!("{home}/.config/{name}"))).collect()
}

pub(crate) fn is_retired(file: &str) -> bool {
    RETIRED.iter().any(|name| file == format!(".config/{name}") || file.starts_with(&format!(".config/{name}/")))
}

/// The links to the Orchis themes: Soplos-Dark and Soplos-Light took their place. The ones left in
/// a home or in the skel do not go into the ISO.
const ORCHIS_LINKS: [&str; 2] = ["/home/*/.themes/Orchis-Orange*", "/etc/skel/.themes/Orchis-Orange*"];

fn is_orchis_link(line: &str) -> bool {
    line.trim().starts_with(".themes/Orchis-Orange")
}

/// The files that describe the screens of this machine: of GNOME, and of Plasma, its login screen
/// included. The ISO starts on any hardware, so they stay out of the copy; the machine keeps them.
const MONITORS: [&str; 6] = [
    "/home/*/.config/monitors.xml",
    "/home/*/.config/monitors.xml~",
    "/home/*/.config/kwinoutputconfig.json",
    "/home/*/.local/share/kscreen",
    "/root/.config/kwinoutputconfig.json",
    "/var/lib/plasmalogin/.config/kwinoutputconfig.json",
];

/// The files of the live user that have names of monitors among other settings: only the names are
/// taken out, and only in the copy. The rest of each file stays as the user has it.
pub(crate) fn monitor_names() -> [crate::edition::SkelClean; 2] {
    [
        crate::edition::SkelClean {
            path: ".local/state/dolphinstaterc".into(),
            drop_lines_containing: vec!["Virtual-".into()],
            drop_property_blocks: Vec::new(),
        },
        crate::edition::SkelClean {
            path: ".config/xfce4/xfconf/xfce-perchannel-xml/xfce4-desktop.xml".into(),
            drop_lines_containing: Vec::new(),
            drop_property_blocks: vec!["monitor".into()],
        },
    ]
}

/// The launcher `helpers.rc` names as the default terminal: without it Xfce and Thunar find none.
const XFCE_TERMINAL: &str = ".local/share/xfce4/helpers/custom-TerminalEmulator.desktop";

/// The files of the home added to the lists of 3.0.0-6: the live session had them and a new user
/// did not. Boro had no list at all, so it takes the whole one.
pub(crate) fn new_skel_files(codename: &str) -> &'static [&'static str] {
    match codename {
        "tyron" => &[".config/btop/btop.conf", ".config/htop/htoprc", ".config/soplos-terminal/config", XFCE_TERMINAL],
        "tyson" => &[
            ".config/btop/btop.conf",
            ".config/htop/htoprc",
            ".config/soplos-terminal/config",
            ".config/arkrc",
            ".config/fontconfig/fonts.conf",
            ".config/kiorc",
        ],
        "sway" => &[
            ".config/btop/btop.conf",
            ".config/htop/htoprc",
            ".config/soplos-terminal/config",
            ".config/swappy/config",
            ".config/xfce4/helpers.rc",
            XFCE_TERMINAL,
        ],
        _ => &[],
    }
}

/// Raised when the program has new rules: settings saved with a lower number take them once.
/// 1: `LEFTOVERS`. 2: `RETIRED`, `new_skel_files` and the list of files of Boro. 3: the links to
/// the Soplos themes instead of the ones to Orchis. 4: `MONITORS`.
const RULES_VERSION: u32 = 4;

/// Settings saved by an earlier version keep their own lists, so new rules never reached them.
/// They are added once, at the end of the list, where the user sees them; one that the user takes
/// out later and saves is not added again.
fn with_new_rules(mut config: OfficialConfig) -> OfficialConfig {
    if config.rules_version < 1 {
        add_leftovers(&mut config.excludes);
    }
    if config.rules_version < 2 {
        add_missing(&mut config.excludes, retired_rules());
        config.skel_files.retain(|f| !is_retired(f));
        if config.codename == "boro" && config.skel_files.is_empty() {
            config.skel_files = defaults("boro").map(|c| c.skel_files).unwrap_or_default();
        }
        add_missing(&mut config.skel_files, new_skel_files(&config.codename).iter().map(|f| f.to_string()));
    }
    if config.rules_version < 3 {
        add_missing(&mut config.excludes, ORCHIS_LINKS.iter().map(|r| r.to_string()));
        config.skel_links.retain(|l| !is_orchis_link(l));
        add_missing(&mut config.skel_links, defaults(&config.codename).map(|c| c.skel_links).unwrap_or_default());
    }
    if config.rules_version < 4 {
        add_missing(&mut config.excludes, strings(&MONITORS));
    }
    config.rules_version = config.rules_version.max(RULES_VERSION);
    config
}

fn add_leftovers(excludes: &mut Vec<String>) {
    add_missing(excludes, LEFTOVERS.iter().map(|r| r.to_string()));
}

fn add_missing(list: &mut Vec<String>, items: impl IntoIterator<Item = String>) {
    for item in items {
        if !list.contains(&item) {
            list.push(item);
        }
    }
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The version of the machine, from its os-release, as the first version offered.
fn system_version() -> String {
    let text = std::fs::read_to_string("/usr/lib/os-release").or_else(|_| std::fs::read_to_string("/etc/os-release")).unwrap_or_default();
    text.lines()
        .find_map(|l| l.strip_prefix("VERSION_ID="))
        .map(|v| v.trim_matches('"').to_string())
        .filter(|v| is_plain(v))
        .unwrap_or_default()
}

/// The settings of the scripts of an edition.
pub fn defaults(codename: &str) -> Option<OfficialConfig> {
    let home = "/home/liveuser";
    let (mut excludes, cleanup): (Vec<String>, Vec<String>) = match codename {
        "boro" => {
            let mut ex = strings(&[
                "/.distro/*",
                "/proc/*",
                "/sys/*",
                "/dev/*",
                "/tmp/*",
                "/run/*",
                "/mnt/*",
                "/media/*",
                "/lost+found",
                "/home/*/.cache/*",
                "/home/*/.local/share/Trash/*",
                "/home/*/.local/share/gvfs-metadata/*",
                "/home/*/.local/share/recently-used.xbel",
                "/home/*/.local/share/recently-used.xbel.bak",
                "/home/*/.recently-used",
                "/home/*/.recently-used.xbel",
                "/home/*/.config/gtk-3.0/bookmarks",
                "/home/*/.thumbnails/*",
                "/home/*/.local/share/thumbnails/*",
                "/home/*/.gvfs",
                "/home/*/.dbus",
                "/home/*/.Xauthority",
                "/home/*/.ICEauthority",
                "/home/*/.config/session/*",
                "/home/*/.xsession-errors*",
                "/home/*/.local/share/xorg/*",
                "/home/*/.local/share/sddm/xorg-session.log",
                "/home/*/.zsh_history",
                "/home/*/.viminfo",
                "/home/*/.lesshst",
                "/home/*/.python_history",
                "/root/.cache/*",
                "/root/.bash_history",
                "/var/lib/mlocate/mlocate.db",
                "/var/lib/dkms/*",
                "/var/log/*",
                "/var/cache/*",
                "/var/tmp/*",
                "/var/lib/gdm3/seat0/*",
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
            ]);
            ex.extend(strings(&BUILDER_EXCLUDES));
            // What the script of Boro removed from the home of the live user on the machine is
            // removed from the copy: the ISO comes out the same and the machine is not touched.
            let clean = vec![
                format!("{home}/.mozilla"),
                format!("{home}/.cache/clipboard-indicator"),
                format!("{home}/.local/share/clipboard-indicator"),
                format!("{home}/.local/share/gnome-shell/extensions/clipboard-indicator@tudmotu.com/history.json"),
                format!("{home}/.local/share/gnome-shell/notifications"),
                "/etc/skel/.local/share/gnome-shell/notifications".to_string(),
            ];
            (ex, clean)
        }
        "tyron" | "tyson" | "sway" => {
            let mut ex = strings(&SHARED_EXCLUDES);
            if codename == "tyson" {
                ex.extend(strings(&["/var/lib/tpm2-tss/*", "/var/lib/systemd/coredump/*"]));
            }
            ex.extend(strings(&["/home/*/.mozilla", "/home/*/.cache", "/home/*/Plantillas", "/home/*/.local/share/Trash"]));
            ex.extend(strings(&SHARED_TAIL));
            ex.push("/boot/efi/*".to_string());
            ex.extend(strings(&BUILDER_EXCLUDES));
            let clean = if codename == "tyron" {
                vec![
                    format!("{home}/.local/share/recently-used.xbel"),
                    format!("{home}/.local/share/xfce4/clipman"),
                    "/var/log/*".into(),
                    "/var/cache/apt/archives/*.deb".into(),
                    "/var/tmp/*".into(),
                    "/tmp/*".into(),
                ]
            } else if codename == "sway" {
                vec![
                    format!("{home}/.local/share/recently-used.xbel"),
                    "/var/log/*".into(),
                    "/var/cache/apt/archives/*.deb".into(),
                    "/var/tmp/*".into(),
                    "/tmp/*".into(),
                ]
            } else {
                vec![
                    format!("{home}/.local/share/RecentDocuments"),
                    format!("{home}/.local/share/recently-used.xbel"),
                    format!("{home}/.local/share/user-places.xbel.bak"),
                    format!("{home}/.local/share/kate"),
                    format!("{home}/.config/katerc"),
                    format!("{home}/.config/katemetainfos"),
                    format!("{home}/.local/share/kactivitymanagerd"),
                    format!("{home}/.local/share/klipper"),
                    format!("{home}/.cache"),
                    format!("{home}/.local/share/Trash"),
                    format!("{home}/.bash_history"),
                    format!("{home}/.local/share/fish/fish_history"),
                ]
            };
            (ex, clean)
        }
        _ => return None,
    };
    add_leftovers(&mut excludes);
    add_missing(&mut excludes, retired_rules());
    add_missing(&mut excludes, ORCHIS_LINKS.iter().map(|r| r.to_string()));
    add_missing(&mut excludes, strings(&MONITORS));
    let boro = codename == "boro";
    // The lists of files of Tyron and Tyson are the ones of their data files, taken from the
    // skels of their machines.
    let skel = crate::edition::load(codename).map(|e| e.desktop.skel).unwrap_or_default();
    Some(OfficialConfig {
        files_to_skel: !boro,
        skel_user: "liveuser".into(),
        skel_files: skel.sync.clone(),
        skel_links: skel.links.iter().map(|l| format!("{} -> {}", l.path, l.target)).collect(),
        skel_clean: !boro,
        codename: codename.to_string(),
        version: system_version(),
        iso_name: format!("soplos-linux-{codename}-{{version}}.iso"),
        volume_id: "soplos-linux-live".into(),
        output_dir: home.into(),
        owner: "liveuser".into(),
        hostname: "soplos".into(),
        live_user: "liveuser".into(),
        dconf_to_skel: boro,
        dconf_user: "liveuser".into(),
        dconf_to_live_user: boro,
        make_initrd: true,
        excludes,
        includes: strings(&["/boot/", "/boot/grub/"]),
        cleanup,
        check_gdm: boro,
        remove_builder: true,
        compression: "xz".into(),
        release_date: String::new(),
        identity: BTreeMap::new(),
        rules_version: RULES_VERSION,
    })
}

fn is_plain(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// A path or a rule of rsync: no line breaks, no NUL, no `..`.
fn is_safe_rule(s: &str) -> bool {
    !s.trim().is_empty() && s.len() < 4096 && !s.contains(['\n', '\r', '\0']) && !s.split('/').any(|p| p == "..")
}

const IDENTITY_MAX: usize = 64 * 1024;

impl OfficialConfig {
    /// The name of the ISO file, with the version in it.
    pub fn iso_file(&self) -> String {
        self.iso_name.replace("{version}", &self.version)
    }

    fn parse_link<'a>(&self, line: &'a str) -> Option<(&'a str, &'a str)> {
        let (path, target) = line.split_once("->")?;
        Some((path.trim(), target.trim()))
    }

    /// The settings of the desktop to /etc/skel, in the form the step takes them.
    pub fn skel_sync(&self, codename_rules: bool) -> crate::edition::SkelSync {
        let clean = if codename_rules && self.skel_clean {
            crate::edition::load(&self.codename).map(|e| e.desktop.skel.clean).unwrap_or_default()
        } else {
            Vec::new()
        };
        crate::edition::SkelSync {
            sync: self.skel_files.clone(),
            links: self
                .skel_links
                .iter()
                .filter_map(|l| self.parse_link(l))
                .map(|(path, target)| crate::edition::SkelLink { path: path.into(), target: target.into() })
                .collect(),
            clean,
        }
    }

    pub fn iso_path(&self) -> String {
        format!("{}/{}", self.output_dir.trim_end_matches('/'), self.iso_file())
    }

    /// What the helper accepts. Everything here ends in a path or a command run as root.
    pub fn check(&self) -> Result<(), String> {
        if !OFFICIAL.contains(&self.codename.as_str()) {
            return Err(format!("{} is not an official edition", self.codename));
        }
        if !is_plain(&self.version) {
            return Err("the version is empty or has characters that are not allowed".into());
        }
        let file = self.iso_file();
        if !is_plain(&file) || !file.ends_with(".iso") {
            return Err("the name of the ISO must be a plain name ending in .iso".into());
        }
        if !is_plain(&self.volume_id) || self.volume_id.len() > 32 {
            return Err("the volume name must be a plain name of 32 characters at most".into());
        }
        for (what, name) in [("owner", &self.owner), ("hostname", &self.hostname), ("live user", &self.live_user), ("user of dconf", &self.dconf_user)] {
            if !is_plain(name) {
                return Err(format!("the {what} has characters that are not allowed"));
            }
        }
        if !self.output_dir.starts_with('/') || !is_safe_rule(&self.output_dir) || self.output_dir.contains(' ') {
            return Err("the folder of the ISO must be an absolute path".into());
        }
        if !is_plain(&self.skel_user) && !(self.skel_user.is_empty() && !self.files_to_skel) {
            return Err("the user of the settings of the desktop has characters that are not allowed".into());
        }
        for path in &self.skel_files {
            if path.starts_with('/') || !is_safe_rule(path) {
                return Err(format!("{path:?} must be a path inside the home"));
            }
        }
        for link in &self.skel_links {
            match self.parse_link(link) {
                Some((path, target)) if !path.starts_with('/') && is_safe_rule(path) && target.starts_with('/') && is_safe_rule(target) => {}
                _ => return Err(format!("{link:?} must be written as: path -> /target")),
            }
        }
        if !self.release_date.is_empty() && !crate::helper::plan::is_date(&self.release_date) {
            return Err("the date of the release must be written as 2027-01-15".into());
        }
        if !COMPRESSIONS.contains(&self.compression.as_str()) {
            return Err(format!("unknown compression: {}", self.compression));
        }
        for rule in self.excludes.iter().chain(&self.includes) {
            if !is_safe_rule(rule) {
                return Err(format!("the rule of rsync {rule:?} is not allowed"));
            }
        }
        for path in &self.cleanup {
            let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
            if !path.starts_with('/') || !is_safe_rule(path) || parts.is_empty() || parts.iter().all(|p| *p == "*") {
                return Err(format!("{path:?} cannot be removed from the copy"));
            }
        }
        for (path, text) in &self.identity {
            if !crate::edition::IDENTITY_PATHS.contains(&path.as_str()) {
                return Err(format!("{path} is not a file of identity"));
            }
            if text.len() > IDENTITY_MAX || text.contains('\0') {
                return Err(format!("the text of {path} is too long or has a character that is not allowed"));
            }
        }
        Ok(())
    }
}

/// A file of identity of the machine with the version of the ISO in it: `VERSION_ID` of
/// os-release, `DISTRIB_RELEASE` of lsb-release and the release of the metainfo (its list of
/// releases becomes the one of this build). The rest of each file stays as it is.
pub fn with_version(path: &str, text: &str, version: &str, date: &str) -> Result<String, String> {
    let replace = |key: &str, value: String| -> String {
        let mut out: Vec<String> = text.lines().map(|l| if l.starts_with(key) { value.clone() } else { l.to_string() }).collect();
        if text.ends_with('\n') {
            out.push(String::new());
        }
        out.join("\n")
    };
    Ok(match path {
        "/usr/lib/os-release" => replace("VERSION_ID=", format!("VERSION_ID=\"{version}\"")),
        "/etc/lsb-release" => replace("DISTRIB_RELEASE=", format!("DISTRIB_RELEASE={version}")),
        p if p == crate::edition::IDENTITY_PATHS[4] => crate::edition::metainfo_with_release(Some(text), version, date)?,
        _ => text.to_string(),
    })
}

/// Where the settings of the user are kept.
fn config_dir() -> Option<PathBuf> {
    crate::edition::user_dir().and_then(|d| d.parent().map(|p| p.join("official")))
}

/// The settings of an edition: the user's, or the ones of the scripts until there are.
pub fn load(codename: &str) -> Option<OfficialConfig> {
    let saved = config_dir()
        .and_then(|dir| std::fs::read_to_string(dir.join(format!("{codename}.json"))).ok())
        .and_then(|text| serde_json::from_str::<OfficialConfig>(&text).ok())
        .filter(|c| c.codename == codename);
    saved.map(forget_unchanged_identity).map(with_new_rules).or_else(|| defaults(codename))
}

/// A file of identity kept as the user's but with the same text the machine has (it was only
/// opened, or saved before the version followed by itself) is not the user's: without it, the
/// file takes the version of the ISO again.
fn forget_unchanged_identity(mut config: OfficialConfig) -> OfficialConfig {
    let date = if config.release_date.is_empty() { crate::live_tree::today_utc() } else { config.release_date.clone() };
    let version = config.version.clone();
    config.identity.retain(|path, text| match std::fs::read_to_string(path) {
        Ok(machine) => {
            let versioned = with_version(path, &machine, &version, &date).unwrap_or_else(|_| machine.clone());
            text.trim_end() != machine.trim_end() && text.trim_end() != versioned.trim_end()
        }
        Err(_) => true,
    });
    config
}

fn save(config: &OfficialConfig) -> Result<(), String> {
    config.check()?;
    let dir = config_dir().ok_or("there is no folder of settings")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", config.codename));
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

// --- Commands of the window -------------------------------------------------------------

#[tauri::command]
pub fn official_config(codename: String) -> Result<OfficialConfig, String> {
    load(&codename).ok_or_else(|| format!("{codename} is not an official edition"))
}

#[tauri::command]
pub fn save_official_config(config: OfficialConfig) -> Result<(), String> {
    save(&config)
}

/// Back to the settings of the scripts: the file of the user is removed.
#[tauri::command]
pub fn reset_official_config(codename: String) -> Result<OfficialConfig, String> {
    let defaults = defaults(&codename).ok_or_else(|| format!("{codename} is not an official edition"))?;
    if let Some(dir) = config_dir() {
        let path = dir.join(format!("{codename}.json"));
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(defaults)
}

#[derive(Serialize)]
pub struct SystemFile {
    path: String,
    /// None when the machine does not have it.
    text: Option<String>,
}

/// The files of identity of this machine as the ISO will carry them unless the user writes
/// them: with the version (and the date) of the ISO.
#[tauri::command]
pub fn official_identity(version: String, release_date: String) -> Vec<SystemFile> {
    let date = if crate::helper::plan::is_date(&release_date) { release_date } else { crate::live_tree::today_utc() };
    crate::edition::IDENTITY_PATHS
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).ok().map(|t| if is_plain(&version) { with_version(path, &t, &version, &date).unwrap_or(t) } else { t });
            SystemFile { path: path.to_string(), text }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_ones_of_the_scripts() {
        for codename in OFFICIAL {
            let mut c = defaults(codename).unwrap();
            c.version = "2027.01".into();
            assert!(c.check().is_ok(), "{codename}: {:?}", c.check());
            assert_eq!(c.iso_path(), format!("/home/liveuser/soplos-linux-{codename}-2027.01.iso"));
            assert!(c.identity.is_empty(), "nothing of the identity is written unless the user writes it");
            assert_eq!(c.includes, ["/boot/", "/boot/grub/"]);
        }
        let boro = defaults("boro").unwrap();
        assert!(boro.dconf_to_skel && boro.dconf_to_live_user && boro.check_gdm);
        assert!(!boro.files_to_skel);
        let tyron = defaults("tyron").unwrap();
        assert!(!tyron.dconf_to_skel && !tyron.dconf_to_live_user && !tyron.check_gdm);
        assert!(tyron.files_to_skel && tyron.skel_clean && tyron.skel_files.len() > 30 && tyron.skel_links.len() == 2);
        let sync = tyron.skel_sync(true);
        assert_eq!(sync.links[0].target, "/usr/share/themes/Soplos-Dark");
        assert!(!sync.clean.is_empty());
        assert!(tyron.excludes.contains(&"/home/*/Plantillas".to_string()));
        assert!(defaults("tyson").unwrap().excludes.contains(&"/var/lib/tpm2-tss/*".to_string()));
        assert!(defaults("sway").is_some());
        assert!(defaults("niri").is_none());
    }

    /// Settings saved before the rules of the leftovers existed get them once, and a rule the user
    /// takes out afterwards stays out.
    #[test]
    fn saved_settings_get_the_new_rules_once() {
        for codename in OFFICIAL {
            let mut old = serde_json::to_value(defaults(codename).unwrap()).unwrap();
            old.as_object_mut().unwrap().remove("rulesVersion");
            old["excludes"] = serde_json::json!(["/home/*/Mine", "/home/*/.mozilla"]);
            let mut c = with_new_rules(serde_json::from_value(old).unwrap());
            assert_eq!(c.excludes[0], "/home/*/Mine");
            for rule in LEFTOVERS {
                assert_eq!(c.excludes.iter().filter(|r| *r == rule).count(), 1, "{codename}: {rule}");
            }
            c.check().unwrap();
            c.excludes.retain(|r| r != "/home/*/.config/mozilla");
            assert_eq!(with_new_rules(c.clone()), c);
        }
    }

    /// Boro saved its dconf only, so its settings saved until now have no list of files.
    #[test]
    fn saved_settings_of_boro_get_the_files_of_the_home_once() {
        let mut old = defaults("boro").unwrap();
        assert!(old.skel_files.contains(&".config/mimeapps.list".to_string()));
        old.skel_files.clear();
        old.rules_version = 1;
        let excludes = old.excludes.clone();
        let mut c = with_new_rules(old);
        assert_eq!((&c.skel_files, &c.excludes), (&defaults("boro").unwrap().skel_files, &excludes));
        assert!(!c.skel_files.iter().any(|f| is_retired(f)));
        c.check().unwrap();
        c.skel_files.clear();
        assert!(with_new_rules(c).skel_files.is_empty());
    }

    /// The lists already saved of the other three lose the files of the terminals that are gone, get
    /// the new ones, and keep what the user had or had taken out.
    #[test]
    fn saved_lists_of_files_are_brought_up_to_date_once() {
        for codename in ["tyron", "tyson", "sway"] {
            let mut old = defaults(codename).unwrap();
            old.rules_version = 1;
            old.excludes.retain(|r| !retired_rules().contains(r));
            old.skel_files = vec![".bashrc".into(), ".config/ghostty/config".into(), ".config/mine".into()];
            let mut c = with_new_rules(old);
            let mut wanted = vec![".bashrc".to_string(), ".config/mine".into()];
            wanted.extend(new_skel_files(codename).iter().map(|f| f.to_string()));
            assert_eq!(c.skel_files, wanted);
            assert!(retired_rules().iter().all(|r| c.excludes.contains(r)));
            c.check().unwrap();
            c.skel_files.pop();
            assert_eq!(with_new_rules(c.clone()), c);
        }
        for codename in OFFICIAL {
            let files = defaults(codename).unwrap().skel_files;
            assert!(new_skel_files(codename).iter().all(|f| files.contains(&f.to_string())), "{codename}");
            assert!(files.contains(&".config/soplos-terminal/config".to_string()) && !files.iter().any(|f| is_retired(f)), "{codename}");
        }
    }

    /// The links saved to Orchis become the ones to the Soplos themes, once; the links of the user
    /// stay, and one taken out afterwards is not added again.
    #[test]
    fn saved_links_to_orchis_become_the_soplos_ones_once() {
        for codename in OFFICIAL {
            let mut old = defaults(codename).unwrap();
            old.rules_version = 2;
            old.excludes.retain(|r| !ORCHIS_LINKS.contains(&r.as_str()));
            let mine = ".themes/Mine -> /usr/share/themes/Mine".to_string();
            old.skel_links = vec![".themes/Orchis-Orange-Dark -> /usr/share/themes/Orchis-Orange-Dark".into(), mine.clone()];
            let mut c = with_new_rules(old);
            assert_eq!(
                c.skel_links,
                [mine, ".themes/Soplos-Dark -> /usr/share/themes/Soplos-Dark".into(), ".themes/Soplos-Light -> /usr/share/themes/Soplos-Light".into()],
                "{codename}"
            );
            assert!(ORCHIS_LINKS.iter().all(|r| c.excludes.contains(&r.to_string())), "{codename}");
            c.check().unwrap();
            c.skel_links.pop();
            assert_eq!(with_new_rules(c.clone()), c);
        }
    }

    /// The files of the monitors reach the lists already saved once, without repeating the one the
    /// user had written by hand; one taken out afterwards is not added again.
    #[test]
    fn saved_settings_leave_the_monitors_out_once() {
        for codename in OFFICIAL {
            let mut old = defaults(codename).unwrap();
            old.rules_version = 3;
            old.excludes = vec!["/home/*/Mine".into(), "/home/*/.config/monitors.xml".into()];
            let mut c = with_new_rules(old);
            assert_eq!(c.excludes[0], "/home/*/Mine");
            for rule in MONITORS {
                assert_eq!(c.excludes.iter().filter(|r| *r == rule).count(), 1, "{codename}: {rule}");
                assert!(defaults(codename).unwrap().excludes.contains(&rule.to_string()), "{codename}: {rule}");
            }
            c.check().unwrap();
            c.excludes.pop();
            assert_eq!(with_new_rules(c.clone()), c);
        }
    }

    /// The rules as rsync applies them, on files the ISOs of 2027.01 had, and on settings of the
    /// desktop that must stay.
    #[test]
    fn rsync_leaves_the_leftovers_out_and_keeps_the_settings() {
        if std::process::Command::new("rsync").arg("--version").output().is_err() {
            return;
        }
        let root = std::env::temp_dir().join(format!("soplos-leftovers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let out = [
            "home/liveuser/.config/mozilla/firefox/x.default-release/places.sqlite",
            "home/liveuser/.mozilla/firefox/x/cookies.sqlite",
            "home/liveuser/.local/share/recently-used.xbel",
            "home/liveuser/.local/share/recently-used.xbel.51O152",
            "home/liveuser/.local/share/org.gnome.TextEditor/recently-used.xbel",
            "home/liveuser/.local/share/org.gnome.TextEditor/drafts/1182df5e",
            "home/liveuser/.local/share/gnome-shell/session-active-history.json",
            "home/liveuser/.local/share/fish/fish_history",
            "home/liveuser/.bash_history-03973.tmp",
            "root/.local/share/recently-used.xbel",
            "root/.local/share/Trash/files/Next",
            "etc/skel/.local/share/gnome-shell/session-active-history.json",
            "home/liveuser/.config/fish/config.fish",
            "etc/skel/.config/ghostty/config.ghostty",
            "home/liveuser/.themes/Orchis-Orange-Dark-Compact",
            "etc/skel/.themes/Orchis-Orange",
            "home/liveuser/.config/monitors.xml",
            "home/liveuser/.config/kwinoutputconfig.json",
            "home/liveuser/.local/share/kscreen/outputs/cca5b2c6",
            "root/.config/kwinoutputconfig.json",
            "var/lib/plasmalogin/.config/kwinoutputconfig.json",
        ];
        let stays = [
            "home/liveuser/.config/dconf/user",
            "home/liveuser/.config/sway/config",
            "home/liveuser/.config/kdeglobals",
            "home/liveuser/.config/kwinrc",
            "home/liveuser/.local/state/dolphinstaterc",
            "home/liveuser/.config/xfce4/xfconf/xfce-perchannel-xml/displays.xml",
            "var/lib/plasmalogin/.config/kwinrc",
            "home/liveuser/.local/share/gnome-shell/extensions/a/extension.js",
            "home/liveuser/.local/share/keyrings/login.keyring",
            "home/liveuser/.bashrc",
            "root/.bashrc",
            "etc/skel/.config/dconf/user",
            "etc/skel/.themes/Soplos-Dark",
        ];
        for path in out.iter().chain(&stays) {
            let file = root.join("from").join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
        }
        for codename in OFFICIAL {
            let to = root.join(codename);
            let ok = std::process::Command::new("rsync")
                .args(["-a", "--delete-excluded"])
                .arg(format!("{}/", root.join("from").display()))
                .arg(&to)
                .args(defaults(codename).unwrap().excludes.iter().map(|r| format!("--exclude={r}")))
                .status()
                .unwrap();
            assert!(ok.success());
            for path in out {
                assert!(!to.join(path).exists(), "{codename}: {path} is in the copy");
            }
            for path in stays {
                assert!(to.join(path).exists(), "{codename}: {path} is not in the copy");
            }
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Every rule of the scripts of `iso_scripts` is in the defaults, and the only ones added
    /// are the two of the builder, the ones of the leftovers and the ones of the monitors.
    #[test]
    fn the_excludes_match_the_scripts_when_they_are_there() {
        for (codename, script) in [
            ("boro", "../../Boro/boro_beta_1_packages/iso_scripts/iso"),
            ("tyron", "../../Tyron/tyron_beta_1_packages/iso_scripts/iso"),
            ("tyson", "../../Tyson/tyson_beta_1_packages/iso_scripts/iso"),
        ] {
            let Ok(text) = std::fs::read_to_string(script) else { continue };
            let from_script: Vec<String> = text
                .lines()
                .filter_map(|l| l.trim().strip_prefix("--exclude=\""))
                .map(|l| l.split('"').next().unwrap_or("").to_string())
                .collect();
            let mut mine = defaults(codename).unwrap().excludes;
            mine.retain(|r| from_script.contains(r) || !BUILDER_EXCLUDES.contains(&r.as_str()) && !LEFTOVERS.contains(&r.as_str()) && !retired_rules().contains(r) && !ORCHIS_LINKS.contains(&r.as_str()) && !MONITORS.contains(&r.as_str()));
            let (mut a, mut b) = (from_script.clone(), mine.clone());
            a.sort();
            b.sort();
            assert_eq!(a, b, "{codename}");
        }
    }

    #[test]
    fn the_version_goes_in_the_identity_and_the_rest_stays() {
        let os = "PRETTY_NAME=\"Soplos Linux Tyron\"\nVERSION=\"Tyron\"\nVERSION_ID=\"2026.12\"\nID=soplos\n";
        let out = with_version("/usr/lib/os-release", os, "2027.01", "2027-01-01").unwrap();
        assert_eq!(out, "PRETTY_NAME=\"Soplos Linux Tyron\"\nVERSION=\"Tyron\"\nVERSION_ID=\"2027.01\"\nID=soplos\n");
        let lsb = "DISTRIB_ID=soplos\nDISTRIB_RELEASE=2026.12\nDISTRIB_CODENAME=tyron\n";
        assert_eq!(with_version("/etc/lsb-release", lsb, "2027.01", "2027-01-01").unwrap(), "DISTRIB_ID=soplos\nDISTRIB_RELEASE=2027.01\nDISTRIB_CODENAME=tyron\n");
        assert_eq!(with_version("/etc/issue", "Soplos Linux Tyron\n", "2027.01", "2027-01-01").unwrap(), "Soplos Linux Tyron\n");
        let meta = "<component>\n  <releases>\n    <release version=\"2026.12\" date=\"2026-12-01\"/>\n  </releases>\n</component>\n";
        let out = with_version(crate::edition::IDENTITY_PATHS[4], meta, "2027.01", "2027-01-01").unwrap();
        assert!(out.contains("<release version=\"2027.01\" date=\"2027-01-01\"/>") && !out.contains("2026.12"), "{out}");
    }

    #[test]
    fn what_ends_in_a_command_is_checked() {
        let good = || {
            let mut c = defaults("tyron").unwrap();
            c.version = "2027.01".into();
            c
        };
        for bad in [
            |c: &mut OfficialConfig| c.codename = "niri".into(),
            |c: &mut OfficialConfig| c.version = "2027 01".into(),
            |c: &mut OfficialConfig| c.version = String::new(),
            |c: &mut OfficialConfig| c.iso_name = "../x-{version}.iso".into(),
            |c: &mut OfficialConfig| c.iso_name = "x-{version}.img".into(),
            |c: &mut OfficialConfig| c.volume_id = "a b".into(),
            |c: &mut OfficialConfig| c.owner = "x;rm".into(),
            |c: &mut OfficialConfig| c.output_dir = "home/liveuser".into(),
            |c: &mut OfficialConfig| c.output_dir = "/home/../etc".into(),
            |c: &mut OfficialConfig| c.compression = "rar".into(),
            |c: &mut OfficialConfig| c.release_date = "2027/01/01".into(),
            |c: &mut OfficialConfig| c.excludes.push("/a\n--b".into()),
            |c: &mut OfficialConfig| c.cleanup.push("/".into()),
            |c: &mut OfficialConfig| c.cleanup.push("/*".into()),
            |c: &mut OfficialConfig| c.cleanup.push("relative".into()),
            |c: &mut OfficialConfig| c.cleanup.push("/home/../etc".into()),
            |c: &mut OfficialConfig| {
                c.identity.insert("/etc/passwd".into(), "x".into());
            },
            |c: &mut OfficialConfig| c.skel_files.push("/etc/passwd".into()),
            |c: &mut OfficialConfig| c.skel_files.push("../x".into()),
            |c: &mut OfficialConfig| c.skel_links.push(".themes/x".into()),
            |c: &mut OfficialConfig| c.skel_links.push(".themes/x -> relative".into()),
        ] {
            let mut c = good();
            bad(&mut c);
            assert!(c.check().is_err(), "{c:?}");
        }
        let mut c = good();
        c.identity.insert("/etc/issue".into(), "Soplos Linux Tyron 2027.01\n".into());
        c.excludes.push("/home/*/Vídeos".into());
        assert!(c.check().is_ok());
    }
}
