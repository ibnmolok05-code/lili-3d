//! `.lilim`: the shared Lili model file, as Lili3D opens it.
//!
//! The container is `lili-doc`'s. What this app adds is its own half: every DXF item goes through
//! `sketch.insert_dxf`, the command Insert Drawing runs, so it arrives as a sketch on the XY plane
//! that can be measured and edited like any other. A STEP solid is carried and reported as kept, not
//! shown until the STEP adapter reads it (section 5.1 of the specification).

use lili_doc::{LilimDoc, Status};
use serde_json::{Value, json};
use sketcraft_engine::Session;

/// Whether a file name is a `.lilim`, whatever the case of its extension.
pub fn is_lilim(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("lilim"))
}

/// A session holding what a `.lilim` carries, and the report of what it dropped or kept.
///
/// The report goes to stderr as text, and the open report with each item's own reading as one JSON
/// line, so a script reads the same rows the dialog shows (section 5.2).
pub fn open(path: &str) -> Result<Session, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let (doc, mut report) = LilimDoc::from_bytes(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let mut s = Session::default();
    let mut rows: Vec<Value> = Vec::new();
    for item in doc.items() {
        match item.geometry.as_deref() {
            Some(geometry) if geometry.ends_with(".dxf") => {
                let Some(entry) = doc.entry(geometry) else {
                    report.mark(&item.id, Status::Skipped, Some("missing_entry"));
                    continue;
                };
                let text = String::from_utf8_lossy(entry).to_string();
                // `sketch.insert_dxf` with no sketch open makes one on the plane given.
                match s.execute("sketch.insert_dxf", &json!({ "text": text, "plane": "XY" })) {
                    // What the sketch holds, read back from the model, so a caller measures the
                    // sketch this app made and not the bytes the file carried.
                    Ok(inserted) => match s.execute("sketch.inspect", &json!({})) {
                        Ok(inspect) => rows.push(json!({
                            "id": item.id, "name": item.name, "class": item.class, "layer": item.layer,
                            "inserted": inserted, "inspect": inspect,
                        })),
                        Err(_) => {
                            report.mark(&item.id, Status::Skipped, Some("sketch_not_readable"));
                        }
                    },
                    Err(_) => {
                        report.mark(&item.id, Status::Skipped, Some("dxf_not_readable"));
                    }
                }
            }
            Some(_) => {
                report.mark(&item.id, Status::KeptNotShown, Some("not_a_sketch"));
            }
            None => {
                report.mark(&item.id, Status::Lowered, Some("no_geometry"));
            }
        }
    }
    eprint!("{}", report.to_text());
    eprintln!("lilim: {}", serde_json::to_string(&json!({ "app": "3d", "items": rows, "report": report })).unwrap_or_default());
    Ok(s)
}
