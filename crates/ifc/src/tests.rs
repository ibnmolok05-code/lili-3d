use super::*;

fn sample_model() -> Model {
    Model {
        name: "Smoke house".into(),
        author: "Hassan".into(),
        organization: "Lili".into(),
        storeys: vec![
            Storey { name: "Ground".into(), elevation: 0.0 },
            Storey { name: "First".into(), elevation: 3000.0 },
        ],
        elements: vec![
            Element {
                name: "Block A".into(),
                class: IfcClass::Wall,
                mesh: Mesh::cuboid([0.0, 0.0, 0.0], [3000.0, 200.0, 2800.0]),
                storey: Some(0),
                placement: None,
                color: Some([200, 180, 160]),
                material: Some("Brick".into()),
            },
            Element {
                name: "Block B".into(),
                class: IfcClass::Proxy,
                mesh: Mesh::cuboid([0.0, 0.0, 0.0], [1000.0, 1000.0, 500.0]),
                storey: Some(1),
                placement: Some(Placement { origin: [500.0, 400.0, 0.0], z_axis: None, x_axis: None }),
                color: None,
                material: None,
            },
        ],
        timestamp: Some(1_750_000_000),
        length_unit: LengthUnit::Millimetre,
    }
}

/// Every `#n` reference resolves, and every record's parentheses balance.
fn check_step_integrity(file: &str) {
    // Part 21 puts one entity per line and the section markers on their own. A reader that splits
    // the DATA section on newlines is common enough that this is part of being readable, not style.
    for marker in ["ENDSEC;", "END-ISO-10303-21;", "DATA;", "HEADER;"] {
        assert!(
            file.lines().any(|line| line.trim() == marker),
            "{marker} is not on a line of its own"
        );
    }
    for line in file.lines().filter(|l| l.starts_with('#')) {
        assert!(line.ends_with(';'), "an entity line does not end with ';': {line}");
    }
    let data = file.split("DATA;\n").nth(1).expect("DATA section");
    let mut ids = std::collections::BTreeSet::new();
    for record in data.split(";\n").filter(|r| r.trim().starts_with('#')) {
        let record = record.trim();
        assert_eq!(record.matches('(').count(), record.matches(')').count(), "unbalanced: {record}");
        let eq = record.find('=').expect("record has =");
        let id: u64 = record[1..eq].parse().expect("numeric id");
        ids.insert(id);
    }
    for record in data.split(";\n") {
        let bytes = record.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'#' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len() && bytes[end].is_ascii_digit() {
                    end += 1;
                }
                let r: u64 = record[start..end].parse().unwrap();
                assert!(ids.contains(&r), "dangling reference #{r}");
                i = end;
            } else {
                i += 1;
            }
        }
    }
}

#[test]
fn ifc4_writes_a_valid_file() {
    let file = write(&sample_model(), Schema::Ifc4);
    assert!(file.starts_with("ISO-10303-21;\nHEADER;"));
    assert!(file.contains("FILE_SCHEMA(('IFC4'))"));
    assert!(file.contains("IFCTRIANGULATEDFACESET"), "IFC4 bodies are face sets");
    assert!(file.contains("IFCWALL("));
    assert!(file.contains("IFCBUILDINGELEMENTPROXY("));
    assert!(file.contains("IFCBUILDINGSTOREY("));
    assert!(file.contains("IFCRELCONTAINEDINSPATIALSTRUCTURE("));
    assert!(file.contains("IFCSURFACESTYLE("));
    assert!(file.contains("IFCMATERIAL('Brick'"));
    assert!(!file.contains("IFCOWNERHISTORY"), "IFC4 leaves the owner history optional");
    check_step_integrity(&file);
}

#[test]
fn ifc2x3_writes_a_valid_file() {
    let file = write(&sample_model(), Schema::Ifc2x3);
    assert!(file.contains("FILE_SCHEMA(('IFC2X3'))"));
    assert!(file.contains("IFCFACETEDBREP("), "IFC2X3 bodies are faceted B-reps");
    assert!(file.contains("IFCOWNERHISTORY("));
    assert!(file.contains("IFCPOLYLOOP("));
    // A door class falls back to a proxy in IFC2X3.
    let mut m = sample_model();
    m.elements[0].class = IfcClass::Door;
    let file = write(&m, Schema::Ifc2x3);
    assert!(!file.contains("IFCDOOR("));
    assert!(file.contains("IFCBUILDINGELEMENTPROXY("));
    check_step_integrity(&file);
}

#[test]
fn exports_are_deterministic() {
    let m = sample_model();
    assert_eq!(write(&m, Schema::Ifc4), write(&m, Schema::Ifc4));
    assert_eq!(write(&m, Schema::Ifc2x3), write(&m, Schema::Ifc2x3));
}

#[test]
fn guids_are_22_digits_and_stable() {
    let g = guid(42, ELEMENT, 7);
    assert_eq!(g.len(), 22);
    assert_eq!(g, guid(42, ELEMENT, 7));
    assert_ne!(g, guid(42, ELEMENT, 8));
    assert_ne!(g, guid(42, STOREY, 7));
}

#[test]
fn reals_have_dots() {
    assert_eq!(real(5.0), "5.");
    assert_eq!(real(0.5), "0.5");
    assert_eq!(real(-12.25), "-12.25");
    assert_eq!(real(1e-5), "0.00001");
    assert_eq!(real(f64::NAN), "0.");
}

#[test]
fn strings_escape() {
    assert_eq!(s(""), "$");
    assert_eq!(s("plain"), "'plain'");
    assert_eq!(s("it's"), "'it''s'");
    let arabic = s("حسن");
    assert!(arabic.starts_with("'\\X2\\") && arabic.ends_with("\\X0\\'"), "{arabic}");
}

#[test]
fn elements_without_storeys_land_on_a_default_level() {
    let mut m = sample_model();
    m.storeys.clear();
    let file = write(&m, Schema::Ifc4);
    assert!(file.contains("IFCBUILDINGSTOREY("));
    check_step_integrity(&file);
}

#[test]
fn empty_meshes_write_no_body() {
    let mut m = sample_model();
    m.elements[1].mesh = Mesh::default();
    let file = write(&m, Schema::Ifc4);
    check_step_integrity(&file);
}

#[test]
fn iso_time_is_civil() {
    assert_eq!(iso_time(0), "1970-01-01T00:00:00");
    assert_eq!(iso_time(1_750_000_000), "2025-06-15T15:06:40");
}

#[test]
fn a_mesh_with_a_bad_number_never_reaches_the_file() {
    // A broken import puts NaN in a vertex. STEP has no spelling for it, so writing it produces a
    // file that a reader either refuses or reads as garbage. Nothing non-finite may get out.
    let mut m = sample_model();
    m.elements[0].mesh.points[3] = [f64::NAN, 0.0, 0.0];
    let file = write(&m, Schema::Ifc4);
    let lower = file.to_lowercase();
    assert!(!lower.contains("nan"), "a NaN coordinate was written into the IFC");
    assert!(!lower.contains("inf"), "an infinity was written into the IFC");
    check_step_integrity(&file);
}

#[test]
fn a_face_naming_a_vertex_it_does_not_have_is_dropped() {
    let mut m = sample_model();
    let bad = m.elements[0].mesh.points.len() + 5;
    m.elements[0].mesh.faces[0][1] = bad;
    let file = write(&m, Schema::Ifc4);
    check_step_integrity(&file);
    let indices = file
        .lines()
        .find(|l| l.contains("IFCTRIANGULATEDFACESET"))
        .expect("a face set is still written");
    assert!(!indices.contains(&format!(",{bad},")) && !indices.contains(&format!("({bad},")), "an out-of-range index survived: {indices}");
}
