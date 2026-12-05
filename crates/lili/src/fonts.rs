//! The family's shared font catalog: the Hub owns `fonts.index.json` and points every app at it
//! with `LILIFONTS_INDEX` (see `lili_interop::fonts` for the folders). Lili3D's text and
//! dimension tools offer these families first — with their weights and variable axes, so the
//! pickers can mark variable fonts (VF) and set their axes — then the bundled and system fonts.

use lili_interop::fonts::{EmbedTarget, FontFamily, FontIndex};
use lili_interop::presets::Preset;

/// The catalog the Hub advertised, when the app runs under it.
pub fn catalog() -> Option<FontIndex> {
    FontIndex::from_env()
}

/// Every family name in the catalog, for the family picker.
pub fn family_names(index: &FontIndex) -> Vec<String> {
    index.families.iter().map(|f| f.family.clone()).collect()
}

/// The weights a family ships (empty for a family the index does not know).
pub fn weights_of<'a>(index: &'a FontIndex, family: &str) -> &'a [u16] {
    index.find(family).map(|f| f.weights.as_slice()).unwrap_or(&[])
}

/// A family's variable axes (`wght` → [300, 900] and the like); empty for static fonts.
pub fn axes_of<'a>(index: &'a FontIndex, family: &str) -> Option<&'a std::collections::BTreeMap<String, serde_json::Value>> {
    index.find(family).map(|f| &f.axes)
}

/// Whether a family is a variable font: the pickers mark it "VF" and show its axes.
pub fn is_variable(index: &FontIndex, family: &str) -> bool {
    index.find(family).is_some_and(|f| !f.axes.is_empty())
}

/// May `families` be embedded in `preset` output? The family rule: unknown families are
/// allowed; only a family the index explicitly restricts is refused, and it is named.
pub fn check_embed(index: &FontIndex, families: &[String], preset: Preset) -> Result<(), String> {
    index.check_new_embeds(families, preset).map_err(|e| e.to_string())
}

/// The catalog entry of a family, for the details panel (path, license, embedding rights).
pub fn entry<'a>(index: &'a FontIndex, family: &str) -> Option<&'a FontFamily> {
    index.find(family)
}

/// Embedding targets an export of ours uses: 3D text printed into a document is `Print`; the
/// web build's own UI never embeds catalog fonts.
pub fn target_for_print() -> EmbedTarget {
    EmbedTarget::Print
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> FontIndex {
        FontIndex::from_json(
            r#"{"version":1,"families":[
                {"family":"Hassan","path":"hassan/Hassan[wght].ttf","weights":[300,400,700],
                 "axes":{"wght":[300,900]},"embedding":["print","app"],"license":"OFL"},
                {"family":"Locked","path":"locked.ttf","weights":[400],"embedding":[]}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn families_weights_and_axes_come_from_the_index() {
        let i = index();
        assert_eq!(family_names(&i), ["Hassan", "Locked"]);
        assert_eq!(weights_of(&i, "hassan"), &[300, 400, 700]);
        assert!(is_variable(&i, "Hassan"));
        assert!(!is_variable(&i, "Locked"));
        assert!(!is_variable(&i, "Unknown Family"));
    }

    #[test]
    fn embedding_rules_follow_the_index() {
        let i = index();
        assert!(check_embed(&i, &["Hassan".into()], Preset::Print).is_ok(), "OFL grants print");
        assert!(check_embed(&i, &["Never Heard Of It".into()], Preset::Print).is_ok(), "unknown is allowed");
        assert!(check_embed(&i, &["Locked".into()], Preset::Print).is_err(), "explicitly restricted is refused");
    }
}
