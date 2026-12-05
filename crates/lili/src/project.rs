//! The `.lili` project sidecar of a `.sc` design: `house.sc` gets `house.lili` beside it. Any
//! family app may read it; Lili3D writes structural fields while it owns the design, and every
//! app (Lili3D included) appends `outputs` and `chain` as the file moves through the family.
//! Unknown fields survive, so a sidecar written by a newer app never loses data here.

use crate::{APP_ID, PRODUCT};
use lili_interop::project::{ChainStep, Kind, Output, Project, ProjectError};
use std::path::{Path, PathBuf};

/// The sidecar of a design path: the same name with `.lili` for its last extension.
pub fn sidecar_path(design: &Path) -> PathBuf {
    design.with_extension("lili")
}

/// The sidecar at `design`'s place, read where one exists, started fresh (kind `model`, owner
/// Lili3D) where none does.
pub fn open_or_init(design: &Path) -> Result<Project, ProjectError> {
    let path = sidecar_path(design);
    if path.exists() {
        Project::read(&path)
    } else {
        let title = design.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        Ok(Project {
            lili: 1,
            id: format!("{PRODUCT}-{}", std::process::id()),
            kind: Kind::Model,
            title,
            owner_product: PRODUCT.to_string(),
            created_by: APP_ID.to_string(),
            created_at: now_iso(),
            updated_at: String::new(),
            settings: Default::default(),
            assets: Vec::new(),
            outputs: Vec::new(),
            fonts: Vec::new(),
            chain: Vec::new(),
            extra: Default::default(),
        })
    }
}

/// Record an export (an IFC for Lili BIM, a DXF for Lili CAD, …) in the design's sidecar and
/// write it back atomically.
pub fn record_output(design: &Path, role: &str, produced: &Path) -> Result<(), ProjectError> {
    let sidecar = sidecar_path(design);
    let folder = sidecar.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut project = open_or_init(design)?;
    project.append_output(
        &folder,
        Output {
            role: role.to_string(),
            path: produced.to_string_lossy().to_string(),
            sha256: None,
            by: APP_ID.to_string(),
            at: now_iso(),
            extra: Default::default(),
        },
    )?;
    project.append_chain(
        &folder,
        ChainStep {
            step: 0,
            app: APP_ID.to_string(),
            action: role.to_string(),
            out: Some(produced.to_string_lossy().to_string()),
            at: now_iso(),
            extra: Default::default(),
        },
    );
    project.write_atomic(&sidecar)
}

/// `YYYY-MM-DD` (UTC), the date part the contract's timestamps start with.
fn now_iso() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sidecar_sits_beside_the_design() {
        assert_eq!(sidecar_path(Path::new("/tmp/work/house.sc")), PathBuf::from("/tmp/work/house.lili"));
        assert_eq!(sidecar_path(Path::new("house.sketcraft")), PathBuf::from("house.lili"));
    }

    #[test]
    fn a_sidecar_round_trips_with_outputs_and_chain() {
        let dir = std::env::temp_dir().join(format!("lili3d-project-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let design = dir.join("house.sc");
        std::fs::write(&design, b"placeholder").unwrap();
        let ifc = dir.join("house.ifc");
        std::fs::write(&ifc, b"ISO-10303-21;").unwrap();
        record_output(&design, "export.ifc", &ifc).unwrap();
        let project = Project::read(&sidecar_path(&design)).unwrap();
        assert_eq!(project.kind, Kind::Model);
        assert!(project.outputs.iter().any(|o| o.role == "export.ifc"));
        assert!(project.chain.iter().any(|c| c.app == APP_ID));
        std::fs::remove_dir_all(&dir).ok();
    }
}
