//! Lili3D's adapter over `lili-interop`: the family contract, implemented once there, applied
//! once here. Owns Lili3D's product identity, the argv/exit-code surface, the `.lili` project
//! sidecar for `.sc` designs, the shared font catalog, the LiliKeys check and the Hub handoff.
//! Nothing here launches another app: files move between apps through the Hub only.

#![forbid(unsafe_code)]

pub mod args;
pub mod fonts;
pub mod handoff;
pub mod license;
pub mod project;
#[cfg(test)]
mod robustness;

pub use lili_interop::{Exit, Preset};

/// Lili3D's id in handoff envelopes and chain steps.
pub const APP_ID: &str = "lili.apps.3d";
/// The Hub's id, the other end of every handoff.
pub const HUB_ID: &str = "lili.apps.hub";
/// The LiliKeys product name (products.json key).
pub const PRODUCT: &str = "lili3d";
/// The LiliKeys key prefix (L3D1.xxx.yyy).
pub const KEY_PREFIX: &str = "L3D1";
/// The product's LiliKeys public key, pasted here when LiliKeys mints the keypair (the product
/// is `placeholder` until then). An empty constant verifies nothing, by interop's own test, so
/// a release built with it is read-only-licensed rather than unlicensed.
pub const PUBKEY_B64URL: &str = "";
