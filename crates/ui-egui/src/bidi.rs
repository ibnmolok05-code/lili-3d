//! Right-to-left interface text, from the family crate `lili-ui-text`.
//!
//! This module used to carry its own implementation; it is now a thin re-export so the app and
//! every other Lili app share one bidirectional layout (and one set of tests). The contract is
//! the crate's: [`visual`] returns the string in **display order**, with the letters of
//! right-to-left runs left in reading order for the shaper to reverse, so a widget must draw it
//! as it comes and **never reorder it again**. See `lili_ui_text`'s docs for the full rule.

pub use lili_ui_text::{has_rtl, screen_order, visual, visual_template};

#[cfg(test)]
mod tests {
    use super::*;

    /// The app's behaviour, pinned here as well as in the crate: a Latin-only string is untouched,
    /// and an Arabic sentence comes back with its words in display order.
    #[test]
    fn the_family_crate_serves_the_interface() {
        assert_eq!(visual("Extrude"), "Extrude");
        assert_eq!(visual("غرفة كبيرة"), "كبيرة غرفة");
        assert!(has_rtl("غرفة"));
        assert!(!has_rtl("Extrude"));
    }
}
