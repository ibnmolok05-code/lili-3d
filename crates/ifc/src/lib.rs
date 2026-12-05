//! IFC export (ISO 16739 as an ISO 10303-21 STEP file): the bridge from Lili3D to Lili BIM.
//!
//! A [`Model`] of named [`Element`]s, each a closed polygon mesh, becomes an IFC2X3 or IFC4 file:
//! one project, site, building and building storeys, every element a product with a body
//! representation (IFC2X3 `IfcFacetedBrep`, IFC4 `IfcTriangulatedFaceSet`) contained in its
//! storey. Element classes map onto real IFC classes where the caller knows them
//! ([`IfcClass`]), otherwise `IfcBuildingElementProxy`. Colours go in surface styles, so viewers
//! shade the model the way Lili3D showed it.
//!
//! The writer is self-contained on purpose: the heavy geometry stack adapts its bodies into
//! [`Mesh`]es, so this crate checks and tests in seconds.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The IFC schema to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schema {
    /// IFC2X3 TC1: `IfcFacetedBrep` bodies, an owner history on every rooted entity.
    Ifc2x3,
    /// IFC4 ADD2 TC1: `IfcTriangulatedFaceSet` bodies, no owner history.
    Ifc4,
}

impl Schema {
    fn name(self) -> &'static str {
        match self {
            Schema::Ifc2x3 => "IFC2X3",
            Schema::Ifc4 => "IFC4",
        }
    }
}

/// The IFC class an element is written as. `Proxy` is always safe; the others carry the
/// predefined type IFC expects, or `.NOTDEFINED.` where the caller does not say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IfcClass {
    Proxy,
    Wall,
    Slab,
    Column,
    Beam,
    Roof,
    Stair,
    Plate,
    Member,
    Door,
    Window,
    Furnishing,
}

impl IfcClass {
    fn entity(self) -> &'static str {
        match self {
            IfcClass::Proxy => "IFCBUILDINGELEMENTPROXY",
            IfcClass::Wall => "IFCWALL",
            IfcClass::Slab => "IFCSLAB",
            IfcClass::Column => "IFCCOLUMN",
            IfcClass::Beam => "IFCBEAM",
            IfcClass::Roof => "IFCROOF",
            IfcClass::Stair => "IFCSTAIR",
            IfcClass::Plate => "IFCPLATE",
            IfcClass::Member => "IFCMEMBER",
            IfcClass::Door => "IFCDOOR",
            IfcClass::Window => "IFCWINDOW",
            IfcClass::Furnishing => "IFCFURNISHINGELEMENT",
        }
    }

    /// The trailing enumeration written. IFC2X3's `IfcBuildingElementProxy` has a composition
    /// type where IFC4 has a predefined type (IFC4 swapped them); everything else takes a
    /// predefined type, `.NOTDEFINED.` here. Doors and windows in IFC2X3 are only valid filling
    /// an opening, which this writer does not yet express, so both are written as proxies there.
    fn predefined(self, schema: Schema) -> Option<&'static str> {
        match (self, schema) {
            (IfcClass::Proxy, Schema::Ifc2x3) => Some(".ELEMENT."),
            _ => Some(".NOTDEFINED."),
        }
    }

    /// The class actually written: doors and windows fall back to `Proxy` in IFC2X3.
    fn written(self, schema: Schema) -> IfcClass {
        match (self, schema) {
            (IfcClass::Door | IfcClass::Window, Schema::Ifc2x3) => IfcClass::Proxy,
            (c, _) => c,
        }
    }
}

/// A closed polygon mesh: shared points and faces as loops of point indices. Faces should be
/// planar and consistently oriented (outward); the writer does not repair geometry.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub points: Vec<[f64; 3]>,
    pub faces: Vec<Vec<usize>>,
}

impl Mesh {
    /// A box from `min` to `max`, faces outward. Handy for tests and smoke exports.
    pub fn cuboid(min: [f64; 3], max: [f64; 3]) -> Mesh {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        let points = vec![
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ];
        let faces = vec![
            vec![0, 3, 2, 1], // bottom (-Z)
            vec![4, 5, 6, 7], // top (+Z)
            vec![0, 1, 5, 4], // -Y
            vec![1, 2, 6, 5], // +X
            vec![2, 3, 7, 6], // +Y
            vec![3, 0, 4, 7], // -X
        ];
        Mesh { points, faces }
    }
}

/// A rigid placement of an element relative to its storey: an origin and, where the element is
/// turned, the Z and X axes of its frame (both unit, perpendicular). `None` writes an identity
/// placement.
#[derive(Clone, Copy, Debug, Default)]
pub struct Placement {
    pub origin: [f64; 3],
    pub z_axis: Option<[f64; 3]>,
    pub x_axis: Option<[f64; 3]>,
}

/// One exported element.
#[derive(Clone, Debug)]
pub struct Element {
    pub name: String,
    pub class: IfcClass,
    pub mesh: Mesh,
    /// Storey index into [`Model::storeys`]; elements with none go to the first storey.
    pub storey: Option<usize>,
    pub placement: Option<Placement>,
    /// Display colour, written as a surface style.
    pub color: Option<[u8; 3]>,
    /// Material name, written as an `IfcMaterial` association.
    pub material: Option<String>,
}

/// A building storey: a name and its elevation in the file's length unit.
#[derive(Clone, Debug)]
pub struct Storey {
    pub name: String,
    pub elevation: f64,
}

/// What an export is of.
#[derive(Clone, Debug)]
pub struct Model {
    pub name: String,
    pub author: String,
    pub organization: String,
    pub elements: Vec<Element>,
    pub storeys: Vec<Storey>,
    /// Seconds since 1970-01-01 for FILE_NAME and the owner history; `None` stamps now. Tests
    /// pass a fixed value so two exports of the same model compare equal byte for byte.
    pub timestamp: Option<u64>,
    /// The unit the mesh coordinates are in, written as the file's length unit.
    pub length_unit: LengthUnit,
}

/// The file's length unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthUnit {
    Millimetre,
    Metre,
}

impl Default for Model {
    fn default() -> Self {
        Model {
            name: "Lili3D model".into(),
            author: String::new(),
            organization: String::new(),
            elements: Vec::new(),
            storeys: Vec::new(),
            timestamp: None,
            length_unit: LengthUnit::Millimetre,
        }
    }
}

/// Writes `model` as an IFC STEP file of `schema`.
pub fn write(model: &Model, schema: Schema) -> String {
    Writer::new(model, schema).finish()
}

/// A STEP real: a dot always, exponents as `1.E-05`.
fn real(v: f64) -> String {
    if !v.is_finite() {
        return "0.".to_string();
    }
    // Rust's Display never uses exponents, so a plain format is enough; STEP wants a dot.
    let s = format!("{v}");
    if s.contains('.') { s } else { format!("{s}.") }
}

/// A STEP string: quotes doubled, non-ASCII as `\X2\` code points `\X0\`.
fn s(text: &str) -> String {
    if text.is_empty() {
        return "$".to_string();
    }
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    let mut hex = String::new();
    for c in text.chars() {
        if c == '\'' {
            out.push_str("''");
        } else if c.is_ascii() && !matches!(c, '\\') {
            if !hex.is_empty() {
                out.push_str("\\X2\\");
                out.push_str(&hex);
                out.push_str("\\X0\\");
                hex.clear();
            }
            out.push(c);
        } else {
            write!(hex, "{:04X}", c as u32).unwrap();
        }
    }
    if !hex.is_empty() {
        out.push_str("\\X2\\");
        out.push_str(&hex);
        out.push_str("\\X0\\");
    }
    out.push('\'');
    out
}

/// `#1,#2` reference lists.
fn refs(ids: &[u64]) -> String {
    ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",")
}

const DIGITS: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// 128 bits as an IFC GlobalId: 22 base-64 digits, the first carrying the top 2 bits, as
/// IfcOpenShell's `guid.compress` writes a UUID.
fn compress(v: u128) -> String {
    let digit = |shift: u32| char::from(DIGITS[((v >> shift) & 63) as usize]);
    std::iter::once(digit(126)).chain((0..21).rev().map(|i| digit(6 * i))).collect()
}

/// SplitMix64: a well-mixed 64 bits of `v`.
fn mix(mut v: u64) -> u64 {
    v = v.wrapping_add(0x9E37_79B9_7F4A_7C15);
    v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^ (v >> 31)
}

/// A 22-character GlobalId, deterministic for the same model name, role and id, so two exports
/// of an unchanged element keep its identity.
fn guid(seed: u64, role: u64, id: u64) -> String {
    let hi = mix(seed ^ mix(role.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ id));
    let lo = mix(hi ^ id.rotate_left(17) ^ role);
    compress((u128::from(hi) << 64) | u128::from(lo))
}

// GlobalId roles, so each kind of entity keeps a stable identity across exports.
const PROJECT: u64 = 1;
const SITE: u64 = 2;
const BUILDING: u64 = 3;
const STOREY: u64 = 4;
const ELEMENT: u64 = 5;
const CONTAINS: u64 = 6;
const AGGREGATES: u64 = 7;
const MATERIALS: u64 = 8;
const STYLE: u64 = 9;

struct Writer<'m> {
    m: &'m Model,
    schema: Schema,
    seed: u64,
    lines: Vec<String>,
    owner: u64,
    context: u64,
    body: u64,
    z: u64,
    world: u64,
    materials: BTreeMap<String, u64>,
    styles: BTreeMap<[u8; 3], u64>,
}

impl<'m> Writer<'m> {
    fn new(m: &'m Model, schema: Schema) -> Writer<'m> {
        let seed = m.name.bytes().fold(0xCBF2_9CE4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3));
        Writer { m, schema, seed, lines: Vec::new(), owner: 0, context: 0, body: 0, z: 0, world: 0, materials: BTreeMap::new(), styles: BTreeMap::new() }
    }

    fn add(&mut self, line: String) -> u64 {
        let id = self.lines.len() as u64 + 1;
        self.lines.push(format!("#{id}={line};"));
        id
    }

    fn guid(&self, role: u64, id: u64) -> String {
        guid(self.seed, role, id)
    }

    /// Owner history and unit/context scaffolding, then the spatial tree and the elements.
    fn finish(mut self) -> String {
        let m = self.m;
        let now = m.timestamp.unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
        });
        if self.schema == Schema::Ifc2x3 {
            let author = if m.author.trim().is_empty() { "Unknown" } else { m.author.trim() };
            let org = if m.organization.trim().is_empty() { "Unknown" } else { m.organization.trim() };
            let person = self.add(format!("IFCPERSON($,{},$,$,$,$,$,$)", s(author)));
            let organization = self.add(format!("IFCORGANIZATION($,{},$,$,$)", s(org)));
            let by = self.add(format!("IFCPERSONANDORGANIZATION(#{person},#{organization},$)"));
            let maker = self.add("IFCORGANIZATION($,'Lili3D',$,$,$)".to_string());
            let app = self.add(format!("IFCAPPLICATION(#{maker},'{}','Lili3D','Lili3D')", env!("CARGO_PKG_VERSION")));
            self.owner = self.add(format!("IFCOWNERHISTORY(#{by},#{app},$,.NOCHANGE.,$,$,$,{now})"));
        }
        let origin = self.add("IFCCARTESIANPOINT((0.,0.,0.))".to_string());
        self.z = self.add("IFCDIRECTION((0.,0.,1.))".to_string());
        self.world = self.add(format!("IFCAXIS2PLACEMENT3D(#{origin},$,$)"));
        let ctx = self.add(format!("IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#{},$)", self.world));
        self.context = ctx;
        self.body = self.add(format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#{ctx},$,.MODEL_VIEW.,$)"));
        let length = match m.length_unit {
            LengthUnit::Millimetre => "IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.)",
            LengthUnit::Metre => "IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)",
        };
        let units = [length, "IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)", "IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.)", "IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.)"]
            .map(|u| self.add(u.to_string()));
        let units = self.add(format!("IFCUNITASSIGNMENT(({}))", refs(&units)));
        let owner = self.owner_ref();
        let project = self.add(format!(
            "IFCPROJECT({},{owner},{},$,$,$,$,(#{ctx}),#{units})",
            self.guid(PROJECT, 1),
            s(&m.name)
        ));
        let site_at = self.place(None, [0.0; 3], None, None);
        let site = self.add(format!(
            "IFCSITE({},{owner},{},$,$,#{site_at},$,$,.ELEMENT.,$,$,$,$,$)",
            self.guid(SITE, 1),
            s("Site")
        ));
        let building_at = self.place(Some(site_at), [0.0; 3], None, None);
        let building = self.add(format!(
            "IFCBUILDING({},{owner},{},$,$,#{building_at},$,$,.ELEMENT.,$,$,$)",
            self.guid(BUILDING, 1),
            s("Building")
        ));
        self.add(format!(
            "IFCRELAGGREGATES({},{},$,$,$,#{project},(#{site}))",
            self.guid(AGGREGATES, 1),
            owner
        ));
        self.add(format!(
            "IFCRELAGGREGATES({},{},$,$,$,#{site},(#{building}))",
            self.guid(AGGREGATES, 2),
            owner
        ));
        let storeys: Vec<&Storey> = if m.storeys.is_empty() { vec![] } else { m.storeys.iter().collect() };
        let default_storey;
        let storeys: Vec<&Storey> = if storeys.is_empty() {
            default_storey = Storey { name: "Level 1".into(), elevation: 0.0 };
            vec![&default_storey]
        } else {
            storeys
        };
        let mut storey_ids = Vec::new();
        let mut storey_ats = Vec::new();
        for (i, storey) in storeys.iter().enumerate() {
            let at = self.place(Some(building_at), [0.0, 0.0, storey.elevation], None, None);
            let id = self.add(format!(
                "IFCBUILDINGSTOREY({},{},{},$,$,#{at},$,$,.ELEMENT.,{})",
                self.guid(STOREY, i as u64 + 1),
                owner,
                s(&storey.name),
                real(storey.elevation)
            ));
            storey_ids.push(id);
            storey_ats.push(at);
        }
        self.add(format!(
            "IFCRELAGGREGATES({},{},$,$,$,#{building},({}))",
            self.guid(AGGREGATES, 3),
            owner,
            refs(&storey_ids)
        ));
        // Elements, grouped per containing storey.
        let mut contained: BTreeMap<usize, Vec<u64>> = BTreeMap::new();
        for (i, element) in m.elements.iter().enumerate() {
            let storey = element.storey.unwrap_or(0).min(storey_ids.len() - 1);
            let id = self.element_in(element, i as u64 + 1, storey_ats[storey]);
            contained.entry(storey).or_default().push(id);
        }
        for (storey, ids) in contained {
            self.add(format!(
                "IFCRELCONTAINEDINSPATIALSTRUCTURE({},{},$,$,$,({}),#{})",
                self.guid(CONTAINS, storey as u64 + 1),
                owner,
                refs(&ids),
                storey_ids[storey]
            ));
        }
        let header = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');\n\
             FILE_NAME('{}','{}',('{}'),('{}'),'Lili3D','Lili3D','');\nFILE_SCHEMA(('{}'));\nENDSEC;\nDATA;\n",
            m.name.replace('\'', "''"),
            iso_time(now),
            m.author.replace('\'', "''"),
            m.organization.replace('\'', "''"),
            self.schema.name()
        );
        // One entity per line, and ENDSEC on a line of its own: a reader that splits the DATA
        // section on newlines is common, and a section marker glued to the last entity is the kind
        // of thing that works in one reader and fails in the next.
        let body = self.lines.join("\n");
        let gap = if body.is_empty() { "" } else { "\n" };
        format!("{header}{body}{gap}ENDSEC;\nEND-ISO-10303-21;\n")
    }

    /// `#owner` where the schema has one, `$` where it does not (IFC4 leaves it optional; Lili
    /// BIM does the same and readers accept it).
    fn owner_ref(&self) -> String {
        if self.schema == Schema::Ifc2x3 { format!("#{}", self.owner) } else { "$".to_string() }
    }

    /// An `IfcAxis2Placement3D` at `origin`; `z`/`x` the frame where given.
    fn axis(&mut self, origin: [f64; 3], z: Option<[f64; 3]>, x: Option<[f64; 3]>) -> u64 {
        let o = self.add(format!("IFCCARTESIANPOINT(({},{},{}))", real(origin[0]), real(origin[1]), real(origin[2])));
        match (z, x) {
            (None, None) => self.add(format!("IFCAXIS2PLACEMENT3D(#{o},$,$)")),
            _ => {
                let z = z.map(|d| self.add(format!("IFCDIRECTION(({},{},{}))", real(d[0]), real(d[1]), real(d[2])))).map_or("$".into(), |i| format!("#{i}"));
                let x = x.map(|d| self.add(format!("IFCDIRECTION(({},{},{}))", real(d[0]), real(d[1]), real(d[2])))).map_or("$".into(), |i| format!("#{i}"));
                self.add(format!("IFCAXIS2PLACEMENT3D(#{o},{z},{x})"))
            }
        }
    }

    /// An `IfcLocalPlacement` relative to `to` (`None`: the world), at `origin` in the parent's
    /// frame.
    fn place(&mut self, to: Option<u64>, origin: [f64; 3], z: Option<[f64; 3]>, x: Option<[f64; 3]>) -> u64 {
        let a = self.axis(origin, z, x);
        let to = to.map_or("$".into(), |i| format!("#{i}"));
        self.add(format!("IFCLOCALPLACEMENT({to},#{a})"))
    }

    /// A colour as a surface style, written once per colour.
    fn surface_style(&mut self, key: u64, name: &str, rgb: [u8; 3]) -> u64 {
        if let Some(&done) = self.styles.get(&rgb) {
            return done;
        }
        let [r, g, b] = rgb.map(|c| real(f64::from(c) / 255.0));
        let colour = self.add(format!("IFCCOLOURRGB($,{r},{g},{b})"));
        let shading = self.add(format!("IFCSURFACESTYLESHADING(#{colour},$)"));
        let style = self.add(format!("IFCSURFACESTYLE({},.BOTH.,(#{shading}))", s(name)));
        let _ = key;
        self.styles.insert(rgb, style);
        style
    }

    /// A material by name, written once.
    fn material(&mut self, name: &str) -> u64 {
        if let Some(&done) = self.materials.get(name) {
            return done;
        }
        let id = self.add(format!("IFCMATERIAL({},$,$)", s(name)));
        self.materials.insert(name.to_string(), id);
        id
    }

    /// The mesh as a solid item: IFC2X3 a faceted B-rep, IFC4 a triangulated face set.
    fn solid(&mut self, mesh: &Mesh) -> Option<u64> {
        if mesh.points.is_empty() || mesh.faces.is_empty() {
            return None;
        }
        if self.schema == Schema::Ifc2x3 {
            let points: Vec<u64> = mesh
                .points
                .iter()
                .map(|p| self.add(format!("IFCCARTESIANPOINT(({},{},{}))", real(p[0]), real(p[1]), real(p[2]))))
                .collect();
            let mut faces = Vec::new();
            for face in &mesh.faces {
                if face.len() < 3 || face.iter().any(|&i| i >= points.len()) {
                    continue;
                }
                let corners: Vec<u64> = face.iter().map(|&i| points[i]).collect();
                let lp = self.add(format!("IFCPOLYLOOP(({}))", refs(&corners)));
                let bound = self.add(format!("IFCFACEOUTERBOUND(#{lp},.T.)"));
                faces.push(self.add(format!("IFCFACE((#{bound}))")));
            }
            if faces.is_empty() {
                return None;
            }
            let shell = self.add(format!("IFCCLOSEDSHELL(({}))", refs(&faces)));
            return Some(self.add(format!("IFCFACETEDBREP(#{shell})")));
        }
        // IFC4: one triangulated face set; polygon faces fan-triangulate.
        let mut tris: Vec<[usize; 3]> = Vec::new();
        for face in &mesh.faces {
            if face.len() < 3 || face.iter().any(|&i| i >= mesh.points.len()) {
                continue;
            }
            for k in 1..face.len() - 1 {
                tris.push([face[0], face[k], face[k + 1]]);
            }
        }
        if tris.is_empty() {
            return None;
        }
        let coords: Vec<String> = mesh.points.iter().map(|p| format!("({},{},{})", real(p[0]), real(p[1]), real(p[2]))).collect();
        let list = self.add(format!("IFCCARTESIANPOINTLIST3D(({}),$)", coords.join(",")));
        let faces: Vec<String> = tris.iter().map(|[a, b, c]| format!("({},{},{})", a + 1, b + 1, c + 1)).collect();
        Some(self.add(format!("IFCTRIANGULATEDFACESET(#{list},$,.T.,({}),$)", faces.join(","))))
    }

    /// What a body representation of this schema is called.
    fn body_kind(&self) -> &'static str {
        if self.schema == Schema::Ifc2x3 { "'Brep'" } else { "'Tessellation'" }
    }

    /// One element under storey placement `storey_at`: its local placement, body, product,
    /// colour style and material.
    fn element_in(&mut self, e: &Element, key: u64, storey_at: u64) -> u64 {
        let at = match &e.placement {
            Some(p) => self.place(Some(storey_at), p.origin, p.z_axis, p.x_axis),
            None => self.place(Some(storey_at), [0.0; 3], None, None),
        };
        let rep = self.solid(&e.mesh).map(|item| {
            if let Some(rgb) = e.color {
                let style = self.surface_style(key, &e.name, rgb);
                let psa = self.add(format!("IFCPRESENTATIONSTYLEASSIGNMENT((#{style}))"));
                self.add(format!("IFCSTYLEDITEM(#{item},(#{psa}),$)"));
            }
            let rep = self.add(format!("IFCSHAPEREPRESENTATION(#{},'Body',{},(#{}))", self.body, self.body_kind(), item));
            self.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
        });
        let rep = rep.map_or("$".to_string(), |r| format!("#{r}"));
        let class = e.class.written(self.schema);
        let predefined = class.predefined(self.schema).map_or(String::new(), |p| format!(",{p}"));
        let id = self.add(format!(
            "{}({},{},{},$,$,#{at},{rep},${predefined})",
            class.entity(),
            self.guid(ELEMENT, key),
            self.owner_ref(),
            s(&e.name)
        ));
        if let Some(material) = &e.material {
            let material = self.material(material);
            self.add(format!(
                "IFCRELASSOCIATESMATERIAL({},{},$,$,(#{id}),#{material})",
                self.guid(MATERIALS, key),
                self.owner_ref()
            ));
        }
        let _ = self.guid(STYLE, key); // role reserved for per-face styles
        id
    }
}

/// `YYYY-MM-DDTHH:MM:SS` of seconds since 1970-01-01 (UTC), for FILE_NAME.
fn iso_time(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let secs_of_day = secs % 86_400;
    let (h, m, s) = (secs_of_day / 3600, secs_of_day % 3600 / 60, secs_of_day % 60);
    // Howard Hinnant's civil-from-days algorithm.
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
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}")
}

#[cfg(test)]
mod tests;

/// A body as a storey mapping sees it: its name and its vertical extent in the file's unit.
#[derive(Clone, Copy, Debug)]
pub struct BodyExtent<'a> {
    pub name: &'a str,
    pub min_z: f64,
    pub max_z: f64,
}

/// Infer storeys from where bodies sit: bodies whose bottom lands within `tolerance` of each
/// other share a level, levels are numbered from the lowest, and each is named "Level 1" (its
/// elevation the band's lowest bottom). Returns the storeys and, for each body, its storey index.
///
/// This is the floor a modeler without levels gets: SketchUp-style drawings have no storeys, so
/// the export derives them from the geometry. A document with real levels assigns bodies to them
/// instead (see [`Element::storey`]).
pub fn infer_storeys(bodies: &[BodyExtent<'_>], tolerance: f64) -> (Vec<Storey>, Vec<usize>) {
    let mut bottoms: Vec<f64> = bodies.iter().map(|b| b.min_z).collect();
    bottoms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut bands: Vec<f64> = Vec::new();
    for z in bottoms {
        if bands.last().is_none_or(|&last| (z - last).abs() > tolerance) {
            bands.push(z);
        }
    }
    let storeys: Vec<Storey> = bands
        .iter()
        .enumerate()
        .map(|(i, &elevation)| Storey { name: format!("Level {}", i + 1), elevation })
        .collect();
    let index = bodies
        .iter()
        .map(|b| {
            // The band the body's bottom sits in, or the nearest one below it.
            let mut at = 0;
            for (i, &band) in bands.iter().enumerate() {
                if b.min_z + tolerance >= band {
                    at = i;
                }
            }
            at
        })
        .collect();
    (storeys, index)
}

#[cfg(test)]
mod storey_tests {
    use super::*;

    #[test]
    fn bodies_on_the_same_floor_share_a_level() {
        let bodies = [
            BodyExtent { name: "wall", min_z: 0.0, max_z: 2800.0 },
            BodyExtent { name: "slab", min_z: 0.0, max_z: 200.0 },
            BodyExtent { name: "upper wall", min_z: 3000.0, max_z: 5800.0 },
            BodyExtent { name: "roof", min_z: 3000.0, max_z: 3200.0 },
        ];
        let (storeys, index) = infer_storeys(&bodies, 50.0);
        assert_eq!(storeys.len(), 2, "two floors");
        assert_eq!(storeys[0].name, "Level 1");
        assert_eq!(storeys[0].elevation, 0.0);
        assert_eq!(storeys[1].elevation, 3000.0);
        assert_eq!(index, [0, 0, 1, 1]);
    }

    #[test]
    fn a_body_whose_bottom_is_between_floors_gets_its_own_level() {
        // The rule is deterministic clustering of bottoms: a stair starting mid-floor is a level
        // of its own. A document with real levels assigns bodies instead (Element::storey).
        let bodies = [
            BodyExtent { name: "floor", min_z: 0.0, max_z: 200.0 },
            BodyExtent { name: "stair", min_z: 1500.0, max_z: 3000.0 },
            BodyExtent { name: "upper", min_z: 3000.0, max_z: 3200.0 },
        ];
        let (storeys, index) = infer_storeys(&bodies, 50.0);
        assert_eq!(storeys.len(), 3);
        assert_eq!(index, [0, 1, 2]);
    }

    #[test]
    fn one_floor_is_still_a_storey() {
        let bodies = [BodyExtent { name: "box", min_z: 0.0, max_z: 600.0 }];
        let (storeys, index) = infer_storeys(&bodies, 50.0);
        assert_eq!(storeys.len(), 1);
        assert_eq!(index, [0]);
    }
}
