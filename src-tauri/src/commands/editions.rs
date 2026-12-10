// The editions the builder knows, for the window.

use crate::edition::{self, Edition, NewEdition};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// An edition with what the window shows of it and cannot work out alone.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditionDetails {
    #[serde(flatten)]
    pub edition: Edition,
    /// The name of the ISO file with the default version.
    pub iso_file: String,
    /// Every rule of rsync for the copy, in the order they are given.
    pub rsync_filters: Vec<String>,
    /// The files that tell which edition the system is, as they would be written.
    pub identity_files: Vec<IdentityFile>,
    /// One of the family, whose identity files come in a package of its repository.
    pub official: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityFile {
    pub path: String,
    pub text: String,
}

/// The files that carry the identity and the version of the system, as the build writes them
/// in the copy: the four of the edition and the metainfo of the distribution, which is the
/// file of this system with the release of this build added.
fn identity_preview(edition: &Edition, version: &str, date: &str) -> Result<Vec<IdentityFile>, String> {
    let mut files: Vec<IdentityFile> =
        edition.identity_files(version).into_iter().map(|(path, text)| IdentityFile { path: format!("/{path}"), text }).collect();
    let metainfo = edition::metainfo_with_release(edition::system_metainfo().as_deref(), version, date)?;
    files.push(IdentityFile { path: format!("/{}", edition::METAINFO_PATH), text: metainfo });
    Ok(files)
}

/// What the build would write for a version and a date of release, for the window to show.
#[tauri::command]
pub fn preview_identity(codename: String, version: String, release_date: String) -> Result<Vec<IdentityFile>, String> {
    let edition = edition::load(&codename).ok_or_else(|| format!("unknown edition: {codename}"))?;
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if !plain(&version) || !crate::helper::plan::is_date(&release_date) {
        return Err("the version or the date is not valid".into());
    }
    identity_preview(&edition, &version, &release_date)
}

fn details(edition: Edition) -> EditionDetails {
    // A metainfo that cannot be made (a strange file in this system) leaves the four files.
    let files = identity_preview(&edition, &edition.version, &crate::live_tree::today_utc()).unwrap_or_else(|_| {
        edition.identity_files(&edition.version).into_iter().map(|(path, text)| IdentityFile { path: format!("/{path}"), text }).collect()
    });
    EditionDetails {
        iso_file: edition.iso_file_name(None),
        rsync_filters: edition.rsync_filters(),
        identity_files: files,
        official: edition::is_official(&edition.codename),
        edition,
    }
}

#[tauri::command]
pub fn list_editions() -> Vec<EditionDetails> {
    edition::list().into_iter().map(details).collect()
}

/// An edition just made, and the file it was saved in.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    pub edition: EditionDetails,
    pub path: String,
}

/// Makes a new edition from the form of the window and saves it in the folder of
/// the user; the program reads it from there from then on.
#[tauri::command]
pub fn create_edition(input: NewEdition) -> Result<Created, String> {
    let edition = input.build();
    let path = edition::create_user_edition(&edition)?;
    Ok(Created { edition: details(edition), path: path.display().to_string() })
}

#[tauri::command]
pub fn load_edition(codename: String) -> Result<EditionDetails, String> {
    edition::load(&codename).map(details).ok_or_else(|| format!("unknown edition: {codename}"))
}

// --- The session managers installed in this system --------------------------------------

/// Where systemd keeps the unit files.
const UNIT_DIRS: [&str; 3] = ["/usr/lib/systemd/system", "/lib/systemd/system", "/etc/systemd/system"];

/// The link systemd makes to the session manager that starts at boot.
const ACTIVE_LINK: &str = "/etc/systemd/system/display-manager.service";

/// The session managers of this system, and the one that starts at boot.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayManagers {
    pub installed: Vec<String>,
    pub active: Option<String>,
}

/// The names of the units in these folders that declare themselves a session manager:
/// `Alias=display-manager.service` in their `[Install]`. Whatever the user installed
/// (gdm3, lightdm, sddm, plasmalogin, greetd...) is found, not only the usual ones.
fn managers_in(dirs: &[PathBuf]) -> Vec<String> {
    let mut found = BTreeSet::new();
    for dir in dirs {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            let Some(stem) = name.strip_suffix(".service") else { continue };
            // The alias itself is not a manager, and the names go into paths and
            // commands: only plain ones (a template like `x@.service` is out).
            let plain = !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
            if stem == "display-manager" || !plain {
                continue;
            }
            // A masked unit points to /dev/null and reads empty.
            let Ok(text) = fs::read_to_string(&path) else { continue };
            if text.lines().any(|line| line.trim() == "Alias=display-manager.service") {
                found.insert(stem.to_string());
            }
        }
    }
    found.into_iter().collect()
}

/// The unit the link of the session manager points to, without `.service`.
fn active_in(link: &Path) -> Option<String> {
    let target = fs::read_link(link).ok()?;
    let name = target.file_name()?.to_str()?;
    name.strip_suffix(".service").map(String::from).filter(|n| !n.is_empty())
}

/// Read-only: what the form of a new edition offers as session manager.
#[tauri::command(async)]
pub fn list_display_managers() -> DisplayManagers {
    let dirs: Vec<PathBuf> = UNIT_DIRS.iter().map(PathBuf::from).collect();
    let installed = managers_in(&dirs);
    // The active one only counts when it is one of those found, so it can be chosen.
    let active = active_in(Path::new(ACTIVE_LINK)).filter(|name| installed.contains(name));
    DisplayManagers { installed, active }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test, removed when the test ends, even if it fails.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("soplos-iso-builder-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        fn unit(&self, file: &str, text: &str) {
            fs::write(self.0.join(file), text).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const MANAGER: &str = "[Unit]\nDescription=A session manager\n\n[Service]\nExecStart=/usr/sbin/x\n\n[Install]\nAlias=display-manager.service\n";

    #[test]
    fn a_session_manager_is_the_unit_that_says_so() {
        let dir = Scratch::new("managers");
        dir.unit("lightdm.service", MANAGER);
        dir.unit("greetd.service", MANAGER);
        dir.unit("sddm.service", &format!("{MANAGER}\n"));
        // Not session managers: a plain service, the alias itself, a template and a
        // masked unit (empty, as the link to /dev/null reads).
        dir.unit("ssh.service", "[Unit]\nDescription=Secure shell\n\n[Install]\nWantedBy=multi-user.target\n");
        dir.unit("display-manager.service", MANAGER);
        dir.unit("getty@.service", MANAGER);
        dir.unit("gdm3.service", "");
        dir.unit("notes.txt", MANAGER);
        assert_eq!(managers_in(&[dir.0.clone()]), ["greetd", "lightdm", "sddm"]);
    }

    #[test]
    fn the_same_manager_in_two_folders_is_listed_once() {
        let (a, b) = (Scratch::new("first"), Scratch::new("second"));
        a.unit("lightdm.service", MANAGER);
        b.unit("lightdm.service", MANAGER);
        b.unit("gdm3.service", MANAGER);
        assert_eq!(managers_in(&[a.0.clone(), b.0.clone(), PathBuf::from("/does/not/exist")]), ["gdm3", "lightdm"]);
    }

    #[test]
    fn the_active_manager_is_the_one_the_link_points_to() {
        let dir = Scratch::new("active");
        let link = dir.0.join("display-manager.service");
        std::os::unix::fs::symlink("/usr/lib/systemd/system/lightdm.service", &link).unwrap();
        assert_eq!(active_in(&link).as_deref(), Some("lightdm"));
        assert_eq!(active_in(&dir.0.join("nothing.service")), None);
    }

    #[test]
    fn this_system_gives_an_answer_without_failing() {
        let answer = list_display_managers();
        assert!(answer.installed.windows(2).all(|pair| pair[0] < pair[1]), "sorted and without repeats");
        if let Some(active) = &answer.active {
            assert!(answer.installed.contains(active));
        }
    }
}
