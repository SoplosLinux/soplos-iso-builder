// The tree the ISO is made from (/home/iso in the scripts used until now): the
// boot loader of the live session, its theme and the little files that name the
// edition. The builder makes it when it is not there, so a new edition needs no
// folder copied by hand.
//
// Two kinds of files:
//   - static ones, the same in every edition (theme, fonts, memtest, icon):
//     built into the program, from resources/live-tree/;
//   - generated ones, which carry the name of the edition: made here from its
//     data file, with the templates of resources/live-tree-templates/.
//
// The kernel (boot/vmlinuz) and the initrd (boot/initrd.img) are neither: the
// step "Live initrd" makes them for the kernel in use.

use crate::edition::Edition;

const GRUB_CFG: &str = include_str!("../resources/live-tree-templates/grub.cfg.tpl");
const THEME: &str = include_str!("../resources/live-tree-templates/theme.txt.tpl");

macro_rules! tree {
    ($($path:literal),+ $(,)?) => {
        &[$(($path, include_bytes!(concat!("../resources/live-tree/", $path)) as &[u8])),+]
    };
}

/// (path inside the tree, content)
pub const STATIC_FILES: &[(&str, &[u8])] = tree![
    ".disk/base_installable",
    ".disk/release_notes_url",
    "autorun.inf",
    "start.bat",
    "soplos.ico",
    "boot/memtest86+x64.bin",
    "boot/memtest86+x64.efi",
    "boot/grub/font.pf2",
    "boot/grub/unicode.pf2",
    "boot/grub/themes/soploslinux/background.png",
    "boot/grub/themes/soploslinux/dejavu_mono_14.pf2",
    "boot/grub/themes/soploslinux/noto_sans_14.pf2",
    "boot/grub/themes/soploslinux/noto_sans_18.pf2",
    "boot/grub/themes/soploslinux/noto_sans_bold_18.pf2",
    "boot/grub/themes/soploslinux/preview.png",
    "boot/grub/themes/soploslinux/menu_c.png",
    "boot/grub/themes/soploslinux/menu_e.png",
    "boot/grub/themes/soploslinux/menu_n.png",
    "boot/grub/themes/soploslinux/menu_ne.png",
    "boot/grub/themes/soploslinux/menu_nw.png",
    "boot/grub/themes/soploslinux/menu_s.png",
    "boot/grub/themes/soploslinux/menu_se.png",
    "boot/grub/themes/soploslinux/menu_sw.png",
    "boot/grub/themes/soploslinux/menu_w.png",
    "boot/grub/themes/soploslinux/select_c.png",
    "boot/grub/themes/soploslinux/select_e.png",
    "boot/grub/themes/soploslinux/select_n.png",
    "boot/grub/themes/soploslinux/select_ne.png",
    "boot/grub/themes/soploslinux/select_nw.png",
    "boot/grub/themes/soploslinux/select_s.png",
    "boot/grub/themes/soploslinux/select_se.png",
    "boot/grub/themes/soploslinux/select_sw.png",
    "boot/grub/themes/soploslinux/select_w.png",
    "boot/grub/themes/soploslinux/icons/advanced.png",
    "boot/grub/themes/soploslinux/icons/debian.png",
    "boot/grub/themes/soploslinux/icons/efi.png",
    "boot/grub/themes/soploslinux/icons/firmware.png",
    "boot/grub/themes/soploslinux/icons/gnu-linux.png",
    "boot/grub/themes/soploslinux/icons/install.png",
    "boot/grub/themes/soploslinux/icons/memtest.png",
    "boot/grub/themes/soploslinux/icons/os.png",
    "boot/grub/themes/soploslinux/icons/recovery.png",
    "boot/grub/themes/soploslinux/icons/soplos.png",
    "boot/grub/themes/soploslinux/icons/submenu.png",
    "boot/grub/themes/soploslinux/icons/uefi.png",
    "boot/grub/themes/soploslinux/icons/windows.png",
];

/// Folders the tree has that no file fills (the layout of a Debian disc).
pub const EMPTY_DIRS: &[&str] = &["pool"];

/// A file made for an edition.
pub struct Generated {
    pub path: &'static str,
    pub text: String,
}

fn fill(template: &str, pairs: &[(&str, &str)]) -> String {
    pairs.iter().fold(template.to_string(), |text, (key, value)| text.replace(&format!("{{{key}}}"), value))
}

/// The files that carry the name of the edition. `date` is the one written in
/// `dists/stable/Release`, as `rfc2822_utc` gives it.
pub fn generated(edition: &Edition, version: &str, date: &str) -> Vec<Generated> {
    let t = &edition.tree;
    vec![
        Generated {
            path: "boot/grub/grub.cfg",
            text: fill(GRUB_CFG, &[("menuName", &t.menu_name), ("volumeId", &edition.iso.volume_id)]),
        },
        Generated {
            path: "boot/grub/themes/soploslinux/theme.txt",
            text: fill(THEME, &[("welcomeText", &t.welcome_text)]),
        },
        Generated { path: ".disk/info", text: format!("{}\n", t.disk_info) },
        Generated {
            path: "README.diskdefines",
            text: fill(
                "#define DISKNAME  {name}\n#define TYPE  binary\n#define TYPEbinary  1\n#define ARCH  amd64\n#define ARCHamd64  1\n\
                 #define DISKNUM  1\n#define DISKNUM1  1\n#define TOTALNUM  0\n#define TOTALNUM0  1\n",
                &[("name", &edition.name)],
            ),
        },
        Generated {
            path: "live/osinfo.ini",
            text: fill(
                "[osinfo]\nid=debian\nname={name}\nversion={version}\nfamily=linux\ndistro=debian\narch=x86_64\nkernel=linux\n",
                &[("name", &edition.name), ("version", version)],
            ),
        },
        Generated { path: "live/filesystem.packages-remove", text: format!("# {} Live System\n", edition.name) },
        Generated {
            path: "dists/stable/Release",
            text: fill(
                "Origin: Soplos Linux\nLabel: {label}\nSuite: stable\nCodename: {codename}\nVersion: {version}\nDate: {date}\n\
                 Architectures: amd64\nComponents: main\nDescription: {description}\n",
                &[
                    ("label", &t.release_label),
                    ("codename", &edition.codename),
                    ("version", version),
                    ("date", date),
                    ("description", &t.release_description),
                ],
            ),
        },
    ]
}

/// A moment in seconds since 1970 as `Release` writes it: "Tue, 01 Dec 2026 12:00:00 UTC".
pub fn rfc2822_utc(secs: u64) -> String {
    // 1970-01-01 was a Thursday.
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    let (year, month, day) = civil_date(days);
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} UTC",
        DAYS[(days % 7) as usize],
        day,
        MONTHS[(month - 1) as usize],
        year,
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// The calendar date (year, month, day) of a day count since 1970-01-01
/// (Howard Hinnant's algorithm).
fn civil_date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// Today, as `2026-12-01` (UTC): the default date of a release.
pub fn today_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (year, month, day) = civil_date((secs / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The moment of the build, for `Release`.
pub fn now_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    rfc2822_utc(secs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edition;
    use std::collections::BTreeSet;
    use std::path::Path;

    #[test]
    fn the_static_files_are_all_there_and_plain() {
        assert_eq!(STATIC_FILES.len(), 46);
        let paths: BTreeSet<_> = STATIC_FILES.iter().map(|(p, _)| *p).collect();
        assert_eq!(paths.len(), STATIC_FILES.len(), "a path is repeated");
        for (path, bytes) in STATIC_FILES {
            assert!(!path.starts_with('/') && !path.contains(".."), "{path}");
            // Only the marker of an installable disc is empty.
            assert!(!bytes.is_empty() || *path == ".disk/base_installable", "{path} is empty");
        }
        // What the generated files and the boot menu ask for is in the tree.
        for needed in ["boot/memtest86+x64.efi", "boot/grub/unicode.pf2", "boot/grub/themes/soploslinux/background.png", "start.bat"] {
            assert!(paths.contains(needed), "{needed}");
        }
        // The kernel and the initrd are made by the step of the initrd.
        assert!(!paths.contains("boot/vmlinuz") && !paths.contains("boot/initrd.img"));
    }

    #[test]
    fn the_dates_are_written_as_release_writes_them() {
        assert_eq!(rfc2822_utc(946_684_800), "Sat, 01 Jan 2000 00:00:00 UTC");
        assert_eq!(rfc2822_utc(1_709_251_199), "Thu, 29 Feb 2024 23:59:59 UTC");
        assert_eq!(rfc2822_utc(1_796_126_400), "Tue, 01 Dec 2026 12:00:00 UTC");
        assert_eq!(rfc2822_utc(0), "Thu, 01 Jan 1970 00:00:00 UTC");
    }

    fn text_of(edition: &Edition, path: &str) -> String {
        generated(edition, &edition.version, "Tue, 01 Dec 2026 12:00:00 UTC")
            .into_iter()
            .find(|g| g.path == path)
            .unwrap_or_else(|| panic!("{path} is not generated"))
            .text
    }

    #[test]
    fn every_file_carries_the_name_of_its_edition() {
        let boro = edition::load("boro").unwrap();
        let grub = text_of(&boro, "boot/grub/grub.cfg");
        assert!(grub.contains("menuentry \"Soplos Boro - Live\" --class os {"));
        assert!(grub.contains("menuentry \"Soplos Boro - Basic Mode\" --class recovery {"));
        assert_eq!(grub.matches("root=live:LABEL=soplos-linux-live").count(), 2);
        assert!(!grub.contains("{menuName}") && !grub.contains("{volumeId}"));
        assert!(text_of(&boro, "boot/grub/themes/soploslinux/theme.txt").contains("text = \"Welcome to Soplos Linux Boro\""));
        assert_eq!(text_of(&boro, ".disk/info"), "Soplos Linux Boro\n");
        assert!(text_of(&boro, "README.diskdefines").starts_with("#define DISKNAME  Soplos Linux Boro\n"));
        assert!(text_of(&boro, "live/osinfo.ini").contains("name=Soplos Linux Boro\nversion=2026.12\n"));
        assert_eq!(text_of(&boro, "live/filesystem.packages-remove"), "# Soplos Linux Boro Live System\n");

        let tyson = edition::load("tyson").unwrap();
        let release = text_of(&tyson, "dists/stable/Release");
        assert!(release.starts_with("Origin: Soplos Linux\nLabel: Soplos Linux Tyson\nSuite: stable\nCodename: tyson\nVersion: 2026.12\n"));
        assert!(release.contains("Date: Tue, 01 Dec 2026 12:00:00 UTC\n") && release.ends_with("Description: Soplos Linux Tyson (Live)\n"));
        assert_eq!(text_of(&tyson, ".disk/info"), "Soplos Linux Tyson - Release amd64 (Live)\n");
    }

    #[test]
    fn nothing_is_left_to_fill_in() {
        for edition in edition::list() {
            for file in generated(&edition, &edition.version, "x") {
                for key in ["{menuName}", "{volumeId}", "{welcomeText}", "{name}", "{version}", "{label}", "{codename}", "{date}", "{description}"] {
                    assert!(!file.text.contains(key), "{} still has {key}", file.path);
                }
            }
        }
    }

    /// The words of a file, without spaces, blank lines or (when asked) comments,
    /// and in order of text: the scripts leave blank lines and swap a few lines.
    fn words(text: &str, comments: bool) -> Vec<String> {
        let mut lines: Vec<String> = text
            .lines()
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|l| !l.is_empty() && !(comments && l.starts_with('#')))
            .collect();
        lines.sort();
        lines
    }

    /// While the folder the scripts used is in the project, what is generated says
    /// what those trees say. Without it the test has nothing to compare with.
    #[test]
    fn the_generated_files_say_what_the_old_trees_say() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../isobuilder");
        if !root.is_dir() {
            return;
        }
        for codename in ["boro", "tyron", "tyson"] {
            let edition = edition::load(codename).unwrap();
            for (path, comments) in [
                (".disk/info", false),
                ("README.diskdefines", false),
                ("live/osinfo.ini", false),
                ("live/filesystem.packages-remove", false),
                ("dists/stable/Release", false),
            ] {
                let old = std::fs::read_to_string(root.join(codename).join("iso").join(path)).unwrap();
                let new = text_of(&edition, path);
                assert_eq!(words(&new, comments), words(&old, comments), "{codename}/{path}");
            }
        }
    }
}
