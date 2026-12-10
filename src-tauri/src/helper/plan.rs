// What the window asks the helper to do. It travels as one JSON document on the
// stdin of the helper; the helper does not trust it more than a file of the
// system: what is used in a path or a command is checked.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// The codename of the edition (data file of the edition).
    pub edition: String,
    /// The version the ISO carries; empty is the default one of the edition.
    #[serde(default)]
    pub version: String,
    /// The user whose desktop settings are saved to /etc/skel; empty when the
    /// edition saves none.
    #[serde(default)]
    pub desktop_user: String,
    /// The date of the release, `2027-01-15`: it goes in the metainfo of the distribution.
    /// Empty is today.
    #[serde(default)]
    pub release_date: String,
    /// Files of identity the user edited in the window (path -> the whole text): the build
    /// writes them as they are, and generates the others.
    #[serde(default)]
    pub identity_files: BTreeMap<String, String>,
    /// An official ISO, built with the settings the user chose (`official.rs`). When it is
    /// here the rest of the plan, but the edition, is not used.
    #[serde(default)]
    pub official: Option<crate::official::OfficialConfig>,
}

/// The longest text of an identity file the helper accepts.
const IDENTITY_MAX: usize = 64 * 1024;

/// Whether a text is a date as `2027-01-15`.
pub fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && (1..=12).contains(&text[5..7].parse::<u32>().unwrap_or(0))
        && (1..=31).contains(&text[8..10].parse::<u32>().unwrap_or(0))
}

impl Plan {
    pub fn check(&self) -> Result<(), String> {
        let plain = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
        if self.edition.is_empty() || !plain(&self.edition) {
            return Err("the plan has no valid edition".into());
        }
        if !plain(&self.version) {
            return Err("the version of the plan has characters that are not allowed".into());
        }
        if !plain(&self.desktop_user) {
            return Err("the user of the plan has characters that are not allowed".into());
        }
        if !self.release_date.is_empty() && !is_date(&self.release_date) {
            return Err("the date of the plan is not a date as 2027-01-15".into());
        }
        for (path, text) in &self.identity_files {
            if !crate::edition::IDENTITY_PATHS.contains(&path.as_str()) {
                return Err(format!("{path} is not a file of identity the build writes"));
            }
            if text.len() > IDENTITY_MAX || text.contains('\0') {
                return Err(format!("the text of {path} is too long or has a character that is not allowed"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(edition: &str, version: &str, user: &str) -> Plan {
        Plan { edition: edition.into(), version: version.into(), desktop_user: user.into(), release_date: String::new(), identity_files: BTreeMap::new(), official: None }
    }

    #[test]
    fn a_plain_plan_is_accepted() {
        assert!(plan("boro", "2026.12", "soplos").check().is_ok());
        assert!(plan("boro", "", "").check().is_ok());
    }

    #[test]
    fn a_plan_with_odd_names_is_refused() {
        for odd in ["", "a b", "../x", "x;rm", "x\ny", "$(id)"] {
            assert!(plan(odd, "1", "u").check().is_err(), "edition {odd:?}");
            if !odd.is_empty() {
                assert!(plan("boro", odd, "u").check().is_err(), "version {odd:?}");
                assert!(plan("boro", "1", odd).check().is_err(), "user {odd:?}");
            }
        }
    }

    #[test]
    fn only_the_files_of_identity_are_accepted_from_the_window() {
        let mut p = plan("boro", "1", "u");
        p.identity_files.insert("/etc/issue".into(), "Mine\n".into());
        p.identity_files.insert("/usr/lib/os-release".into(), "NAME=x\n".into());
        assert!(p.check().is_ok());
        for path in ["/etc/passwd", "/etc/sudoers.d/x", "etc/issue", "/etc/issue/../passwd", ""] {
            let mut p = plan("boro", "1", "u");
            p.identity_files.insert(path.into(), "x".into());
            assert!(p.check().is_err(), "{path:?}");
        }
        let mut p = plan("boro", "1", "u");
        p.identity_files.insert("/etc/issue".into(), "a\0b".into());
        assert!(p.check().is_err());
        p.identity_files.insert("/etc/issue".into(), "x".repeat(70_000));
        assert!(p.check().is_err());
    }

    #[test]
    fn a_date_is_checked() {
        for good in ["2027-01-15", "2026-12-01"] {
            assert!(is_date(good), "{good}");
            let mut p = plan("boro", "1", "u");
            p.release_date = good.into();
            assert!(p.check().is_ok());
        }
        for bad in ["2027-1-15", "2027/01/15", "2027-13-01", "2027-00-10", "2027-01-32", "x027-01-15", "2027-01-15 ", "$(id)"] {
            assert!(!is_date(bad), "{bad:?}");
            let mut p = plan("boro", "1", "u");
            p.release_date = bad.into();
            assert!(p.check().is_err());
        }
    }

    #[test]
    fn the_window_sends_camel_case() {
        let p: Plan = serde_json::from_str(r#"{"edition":"tyron","desktopUser":"ana"}"#).unwrap();
        assert_eq!((p.edition.as_str(), p.version.as_str(), p.desktop_user.as_str()), ("tyron", "", "ana"));
    }
}
