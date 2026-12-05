//! The LiliKeys check, one call shape for the whole app: `check_key_for` with Lili3D's product
//! and public key filled in. The key itself comes from `LILI3D_KEY` or the family's key file
//! (`%APPDATA%\LiliApps\lili3d.key`, `~/.local/share/liliapps/lili3d.key`,
//! `~/Library/Application Support/LiliApps/lili3d.key`), written there by the Hub or the
//! activation dialog; it is never baked into the build.

use crate::{KEY_PREFIX, PRODUCT, PUBKEY_B64URL};
use lili_interop::license::{check_key_for, Entitlement, LicenseError};
use std::path::PathBuf;

/// Where the license check landed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// A genuine key for Lili3D: the tier it grants.
    Licensed(String),
    /// The key expired less than the 7-day grace ago; the app still runs.
    Grace(i64),
    /// No key, or one that does not verify. The app runs read-only.
    Unlicensed(String),
}

/// The family's key file for Lili3D.
pub fn key_file() -> Option<PathBuf> {
    let folder = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_vendor = "apple") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    }?;
    Some(folder.join("LiliApps").join("lili3d.key"))
}

/// The configured key, if any: the environment first, then the key file.
pub fn configured_key() -> Option<String> {
    if let Ok(key) = std::env::var("LILI3D_KEY") {
        let key = key.trim().to_string();
        if !key.is_empty() {
            return Some(key);
        }
    }
    let path = key_file()?;
    let key = std::fs::read_to_string(path).ok()?.trim().to_string();
    if key.is_empty() { None } else { Some(key) }
}

/// Whether this build carries Lili3D's public key at all. Until LiliKeys mints the keypair the
/// constant is empty, and a check that can never accept a key is not a check: the status below says
/// so in as many words rather than blaming the user's key.
pub fn verification_configured() -> bool {
    !PUBKEY_B64URL.trim().is_empty()
}

/// Check the configured key for Lili3D at `app_version` on `today` (`YYYY-MM-DD`), `machine` the
/// machine code where one is bound. Fails closed: with the public key still unconfigured (the
/// product is a LiliKeys placeholder), every key is unlicensed, and no key is.
pub fn status(app_version: &str, today: &str, machine: Option<&str>) -> Status {
    status_with_key(configured_key().as_deref(), app_version, today, machine)
}

/// [`status`] of a key already at hand (tests, or a key just typed into the activation dialog).
pub fn status_with_key(key: Option<&str>, app_version: &str, today: &str, machine: Option<&str>) -> Status {
    let Some(key) = key else {
        return Status::Unlicensed("no key configured".into());
    };
    // A key for another product is wrong whatever this build can verify, so that is said first.
    if !key.starts_with(&format!("{KEY_PREFIX}.")) {
        return Status::Unlicensed(format!("not a {PRODUCT} key"));
    }
    if !verification_configured() {
        // Fail closed and say the real reason. A good key and a bad one are indistinguishable in a
        // build with no public key, so reporting a signature failure here would be a lie that
        // looks like a verdict.
        return Status::Unlicensed(
            "this build carries no Lili3D public key yet, so no key can be verified; the app runs read-only".into(),
        );
    }
    match check_key_for(key, PUBKEY_B64URL, PRODUCT, app_version, today, machine) {
        Ok(ent) => return Status::Licensed(ent.tier.clone()),
        Err(err) => {
            if let Some(ent) = grace_entitlement(&key, &err) {
                if let Some(days) = ent.days_since_expiry(today) {
                    if ent.in_grace(today) {
                        return Status::Grace(days);
                    }
                }
            }
            Status::Unlicensed(err.to_string())
        }
    }
}

/// The entitlement of an expired key, so its grace can run: the signature still verifies; the
/// expiry is the only thing wrong with it.
fn grace_entitlement(key: &str, err: &LicenseError) -> Option<Entitlement> {
    if !matches!(err, LicenseError::Expired(_)) {
        return None;
    }
    lili_interop::license::verify_key(key, PUBKEY_B64URL).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_is_unlicensed() {
        match status_with_key(None, "0.1.0", "2026-12-05", None) {
            Status::Unlicensed(_) => {}
            other => panic!("expected Unlicensed, got {other:?}"),
        }
    }

    #[test]
    fn a_wrong_prefix_is_unlicensed() {
        let got = status_with_key(Some("LILI1.eyJ0aWVyIjoic3R1ZGlvIn0.c2ln"), "0.1.0", "2026-12-05", None);
        assert!(matches!(got, Status::Unlicensed(_)));
    }

    #[test]
    fn an_unconfigured_build_says_so_instead_of_blaming_the_key() {
        assert!(!verification_configured(), "the shipped constant should still be empty");
        match status_with_key(Some("L3D1.eyJ0aWVyIjoic3R1ZGlvIn0.c2ln"), "0.1.0", "2026-12-05", None) {
            Status::Unlicensed(reason) => assert!(
                reason.contains("no Lili3D public key"),
                "the reason should name the missing key, got: {reason}"
            ),
            other => panic!("expected Unlicensed, got {other:?}"),
        }
    }

    #[test]
    fn the_placeholder_pubkey_accepts_nothing() {
        // Mirrors interop's own empty-pubkey test: until LiliKeys mints L3D1's keypair, no key
        // verifies, and nothing in this crate can accidentally pass one.
        let got = status_with_key(Some("L3D1.eyJ0aWVyIjoic3R1ZGlvIn0.c2ln"), "0.1.0", "2026-12-05", None);
        assert!(matches!(got, Status::Unlicensed(_)));
    }
}
