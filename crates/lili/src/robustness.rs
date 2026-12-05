//! Files this adapter is handed rather than files it wrote: a sidecar from a newer app, one a text
//! editor half-saved, one whose name has no extension. A sidecar sits next to a design in a folder
//! the user can open, so it will eventually be edited, truncated or copied from an older release.
//! None of that may panic, and none of it may quietly throw away what another app wrote.

#[cfg(test)]
mod tests {
    use crate::project::{open_or_init, record_output, sidecar_path};
    use lili_interop::project::Project;
    use std::path::{Path, PathBuf};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lili3d-robust-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_design_name_that_is_not_the_usual_one_still_gets_a_sidecar() {
        assert_eq!(sidecar_path(Path::new("house.sc")), PathBuf::from("house.lili"));
        // Two dots: only the last extension is replaced, so the name survives.
        assert_eq!(sidecar_path(Path::new("house.v2.sc")), PathBuf::from("house.v2.lili"));
        // No extension at all still lands on a sidecar name rather than the same path.
        assert_eq!(sidecar_path(Path::new("house")), PathBuf::from("house.lili"));
        // A dotfile has no stem to speak of; it must not come back as ".lili" in the same folder
        // by accident of with_extension, and it must not panic.
        let hidden = sidecar_path(Path::new(".house"));
        assert!(hidden.to_string_lossy().ends_with(".lili"), "{hidden:?}");
    }

    #[test]
    fn a_half_saved_sidecar_is_an_error_and_is_left_alone() {
        let dir = scratch("corrupt");
        let design = dir.join("house.sc");
        std::fs::write(&design, b"placeholder").unwrap();
        let sidecar = sidecar_path(&design);
        // What a text editor leaves behind when it is interrupted mid-save.
        let broken = br#"{"lili":1,"id":"x","kind":"mod"#;
        std::fs::write(&sidecar, broken).unwrap();
        assert!(open_or_init(&design).is_err(), "a truncated sidecar should be reported, not guessed at");
        assert_eq!(std::fs::read(&sidecar).unwrap(), broken, "the file was rewritten instead of left alone");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn what_a_newer_app_wrote_survives_this_one_writing() {
        let dir = scratch("future");
        let design = dir.join("house.sc");
        std::fs::write(&design, b"placeholder").unwrap();
        let sidecar = sidecar_path(&design);
        // A sidecar from a later release: one field this build knows, one it does not.
        let text = r#"{"lili":1,"id":"p-1","kind":"model","title":"House","owner_product":"lili3d",
            "created_by":"lili.apps.3d","created_at":"2026-12-05","updated_at":"2026-12-05",
            "settings":{},"assets":[],"outputs":[],"fonts":[],"chain":[],"future_field":{"kept":true}}"#;
        std::fs::write(&sidecar, text).unwrap();
        let project = Project::read(&sidecar).expect("a sidecar with an unknown field still reads");
        assert!(project.extra.contains_key("future_field"), "the unknown field was dropped on read");
        project.write_atomic(&sidecar).unwrap();
        let after = std::fs::read_to_string(&sidecar).unwrap();
        assert!(after.contains("future_field"), "the unknown field was lost on write: {after}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn two_exports_in_a_row_are_both_recorded() {
        let dir = scratch("outputs");
        let design = dir.join("house.sc");
        std::fs::write(&design, b"placeholder").unwrap();
        for (role, name) in [("export.ifc", "house.ifc"), ("export.dxf", "house.dxf")] {
            let produced = dir.join(name);
            std::fs::write(&produced, b"x").unwrap();
            record_output(&design, role, &produced).unwrap();
        }
        let project = Project::read(&sidecar_path(&design)).unwrap();
        assert_eq!(project.outputs.len(), 2, "{:?}", project.outputs);
        assert_eq!(project.chain.len(), 2, "{:?}", project.chain);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_sidecar_with_an_empty_object_does_not_panic() {
        let dir = scratch("empty");
        let design = dir.join("house.sc");
        std::fs::write(&design, b"placeholder").unwrap();
        std::fs::write(sidecar_path(&design), b"{}").unwrap();
        // Missing required fields: an error is the right answer, a panic is not.
        assert!(open_or_init(&design).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
