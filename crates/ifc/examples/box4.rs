//! Writes a one-box IFC4 file to stdout: `cargo run -p sketcraft-ifc --example box4 > box.ifc`.
fn main() {
    let model = sketcraft_ifc::Model {
        name: "Box".into(),
        author: "Lili3D".into(),
        organization: "Lili".into(),
        elements: vec![sketcraft_ifc::Element {
            name: "Box 1".into(),
            class: sketcraft_ifc::IfcClass::Proxy,
            mesh: sketcraft_ifc::Mesh::cuboid([0.0, 0.0, 0.0], [1000.0, 800.0, 600.0]),
            storey: None,
            placement: None,
            color: Some([180, 120, 60]),
            material: None,
        }],
        timestamp: Some(1_750_000_000),
        ..Default::default()
    };
    print!("{}", sketcraft_ifc::write(&model, sketcraft_ifc::Schema::Ifc4));
}
