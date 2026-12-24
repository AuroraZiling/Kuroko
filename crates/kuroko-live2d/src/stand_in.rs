//! Tests with a library that stands in for Live2D's: a model of its own making
//! in the shape that the reference describes.
#![allow(unsafe_code, clippy::undocumented_unsafe_blocks)]

use std::ffi::{c_char, c_void};

use kuroko_model::Setting;

use super::*;
use crate::{Live2d, core::Functions};

type Pair = [f32; 2];

/// The parameters: the mouth, both eyes, the head and the hair.
static NAMES: Names<4> = Names([
    c"ParamMouthOpenY".as_ptr(),
    c"ParamEyeLOpen".as_ptr(),
    c"ParamAngleX".as_ptr(),
    c"ParamHair".as_ptr(),
]);
static PARTS: Names<2> = Names([c"PartArmA".as_ptr(), c"PartArmB".as_ptr()]);
struct Names<const N: usize>([*const c_char; N]);
// SAFETY: they are texts of the program.
unsafe impl<const N: usize> Sync for Names<N> {}

/// The body, an arm in either part, and a glow that only the body shows.
const MESHES: usize = 4;
const UVS: [Pair; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
const TRIANGLES: [u16; 6] = [0, 1, 2, 0, 2, 3];
const MASKS: [i32; 2] = [0, -1];

#[repr(C, align(16))]
struct Made {
    values: [f32; 4],
    parts: [f32; 2],
    corners: [[Pair; 4]; MESHES],
    positions: [*const Pair; MESHES],
    uvs: [*const Pair; MESHES],
    indices: [*const u16; MESHES],
    masks: [*const i32; MESHES],
    opacities: [f32; MESHES],
    flags: [u8; MESHES],
}

fn made<'a>(body: *const c_void) -> &'a Made {
    unsafe { &*body.cast() }
}

macro_rules! given {
    ($name:ident -> $out:ty, |$made:ident| $value:expr) => {
        unsafe extern "system" fn $name(body: *const c_void) -> $out {
            let $made = made(body);
            let _ = $made;
            $value
        }
    };
}

given!(four -> i32, |_made| 4);
given!(two -> i32, |_made| 2);
given!(names -> *const *const c_char, |_made| NAMES.0.as_ptr());
given!(parts -> *const *const c_char, |_made| PARTS.0.as_ptr());
given!(least -> *const f32, |_made| const { &[0.0, 0.0, -30.0, -1.0] }.as_ptr());
given!(usual -> *const f32, |_made| const { &[0.0, 1.0, 0.0, 0.0] }.as_ptr());
given!(most -> *const f32, |_made| const { &[1.0, 1.0, 30.0, 1.0] }.as_ptr());
given!(constant_flags -> *const u8, |_made| const { &[0, 0, DOUBLE_SIDED, ADDS] }.as_ptr());
given!(dynamic_flags -> *const u8, |made| made.flags.as_ptr());
given!(textures -> *const i32, |_made| const { &[0, 0, 0, 1] }.as_ptr());
given!(opacities -> *const f32, |made| made.opacities.as_ptr());
given!(mask_counts -> *const i32, |_made| const { &[0, 0, 0, 2] }.as_ptr());
given!(masks -> *const *const i32, |made| made.masks.as_ptr());
given!(vertex_counts -> *const i32, |_made| const { &[4; MESHES] }.as_ptr());
given!(positions -> *const *const Pair, |made| made.positions.as_ptr());
given!(uvs -> *const *const Pair, |made| made.uvs.as_ptr());
given!(index_counts -> *const i32, |_made| const { &[6; MESHES] }.as_ptr());
given!(indices -> *const *const u16, |made| made.indices.as_ptr());
given!(orders -> *const i32, |_made| const { &[2, 1, 0, 3] }.as_ptr());

unsafe extern "system" fn version() -> u32 {
    0x0500_0001
}

unsafe extern "system" fn consistent(moc: *mut c_void, size: u32) -> i32 {
    let aligned = moc.addr().is_multiple_of(64);
    let content = unsafe { std::slice::from_raw_parts(moc.cast::<u8>(), size as usize) };
    i32::from(aligned && content.starts_with(b"MOC3"))
}

unsafe extern "system" fn revive(moc: *mut c_void, _size: u32) -> *mut c_void {
    moc
}

unsafe extern "system" fn size_of_model(_moc: *const c_void) -> u32 {
    size_of::<Made>() as u32
}

unsafe extern "system" fn initialize(
    _moc: *const c_void,
    memory: *mut c_void,
    _size: u32,
) -> *mut c_void {
    assert!(memory.addr().is_multiple_of(16));
    let body = memory.cast::<Made>();
    unsafe {
        body.write(Made {
            values: [0.0, 1.0, 0.0, 0.0],
            parts: [1.0, 1.0],
            corners: [[[0.0; 2]; 4]; MESHES],
            positions: std::array::from_fn(|mesh| (&raw const (*body).corners[mesh]).cast()),
            uvs: [UVS.as_ptr(); MESHES],
            indices: [const { &TRIANGLES }.as_ptr(); MESHES],
            masks: [const { &MASKS }.as_ptr(); MESHES],
            opacities: [1.0; MESHES],
            flags: [1; MESHES],
        });
        update(memory);
    }
    memory
}

unsafe extern "system" fn update(body: *mut c_void) {
    let made = unsafe { &mut *body.cast::<Made>() };
    let [mouth, eye, head, hair] = made.values;
    let square = |[left, foot, right, top]: [f32; 4]| {
        [[left, foot], [right, foot], [right, top], [left, top]]
    };
    let side = head / 30.0;
    made.corners = [
        square([-1.0, -2.0, 1.0, 1.0 + mouth]),
        // It turns its back to who looks where the hair is below 0.
        square([1.0, 0.0, if hair < 0.0 { 0.5 } else { 1.5 }, 0.5]),
        square([1.0, 0.0, 2.0, 0.5]),
        square([side, 0.0, side + 0.5, eye]),
    ];
    made.opacities = [1.0, made.parts[0], made.parts[1], 0.5];
}

unsafe extern "system" fn canvas(
    _body: *const c_void,
    size: *mut Pair,
    origin: *mut Pair,
    unit: *mut f32,
) {
    unsafe {
        size.write([400.0, 600.0]);
        origin.write([200.0, 300.0]);
        unit.write(100.0);
    }
}

unsafe extern "system" fn values(body: *mut c_void) -> *mut f32 {
    unsafe { (&raw mut (*body.cast::<Made>()).values).cast() }
}

unsafe extern "system" fn part_opacities(body: *mut c_void) -> *mut f32 {
    unsafe { (&raw mut (*body.cast::<Made>()).parts).cast() }
}

// A part that is drawn by itself first: the second arm, half as opaque.
given!(one -> i32, |_made| 1);
given!(owners -> *const i32, |_made| const { &[1] }.as_ptr());
given!(faint -> *const f32, |_made| const { &[0.5] }.as_ptr());
given!(all_orders -> *const i32, |_made| const { &[2, 1, 0, 3, 4] }.as_ptr());
given!(parents -> *const i32, |_made| const { &[-1, 0, 1, -1] }.as_ptr());
given!(part_parents -> *const i32, |_made| const { &[-1, -1] }.as_ptr());

fn functions() -> Functions {
    Functions {
        version,
        revive,
        size_of_model,
        initialize,
        update,
        canvas,
        parameter_count: four,
        parameter_ids: names,
        parameter_least: least,
        parameter_most: most,
        parameter_usual: usual,
        parameter_values: values,
        part_count: two,
        part_ids: parts,
        part_opacities,
        count: four,
        constant_flags,
        dynamic_flags,
        textures,
        opacities,
        mask_counts,
        masks,
        vertex_counts,
        positions,
        uvs,
        index_counts,
        indices,
        consistent: Some(consistent),
        drawable_orders: Some(orders),
        orders: None,
        tints: None,
        screens: None,
        part_parents: None,
        parents: None,
        offscreen_count: None,
        offscreen_owners: None,
        offscreen_opacities: None,
        offscreen_tints: None,
        offscreen_screens: None,
        offscreen_mask_counts: None,
        offscreen_masks: None,
        offscreen_flags: None,
    }
}

fn library() -> Live2d {
    Live2d {
        core: Arc::new(Core::of(functions())),
    }
}

const FILE: &str = "assets/models/rin/rin.model3.json";

fn files(moc: &[u8]) -> impl Fn(&str) -> Result<Vec<u8>, String> {
    let texts = [
        (
            "rin.model3.json",
            r#"{ "Version": 3, "FileReferences": {
                "Moc": "rin.moc3", "Textures": ["rin.2048/texture_00.png", "rin.2048/texture_01.png"],
                "Pose": "rin.pose3.json",
                "Expressions": [{ "Name": "happy", "File": "faces/happy.exp3.json" }],
                "Motions": { "Idle": [{ "File": "motions/nod.motion3.json" }] }
            }, "Groups": [
                { "Target": "Parameter", "Name": "EyeBlink", "Ids": ["ParamEyeLOpen"] },
                { "Target": "Parameter", "Name": "LipSync", "Ids": [] }
            ] }"#,
        ),
        (
            "rin.pose3.json",
            r#"{ "Type": "Live2D Pose", "FadeInTime": 0.5,
                "Groups": [[{ "Id": "PartArmA", "Link": [] }, { "Id": "PartArmB" }]] }"#,
        ),
        (
            "faces/happy.exp3.json",
            r#"{ "Type": "Live2D Expression", "Parameters": [
                { "Id": "ParamAngleX", "Value": 6, "Blend": "Add" },
                { "Id": "ParamEyeLOpen", "Value": 0.5, "Blend": "Multiply" }
            ] }"#,
        ),
        (
            "motions/nod.motion3.json",
            r#"{ "Version": 3, "Meta": { "Duration": 2, "Fps": 30, "Loop": true }, "Curves": [
                { "Target": "Parameter", "Id": "ParamAngleX", "Segments": [0, 0, 0, 1, 30, 0, 2, 0] },
                { "Target": "PartOpacity", "Id": "PartArmB", "Segments": [0, 1, 0, 2, 1] }
            ] }"#,
        ),
    ];
    let moc = moc.to_vec();
    move |file: &str| {
        let name = file
            .strip_prefix("assets/models/rin/")
            .ok_or("not its folder")?;
        let text = texts.iter().find(|(known, _)| *known == name);
        match (text, name) {
            (Some((_, text)), _) => Ok(text.as_bytes().to_vec()),
            (None, "rin.moc3") => Ok(moc.clone()),
            (None, name) if name.ends_with(".png") => Ok(name.as_bytes().to_vec()),
            _ => Err(format!("no {name}")),
        }
    }
}

fn model() -> Box<dyn Model> {
    let readers = kuroko_model::Readers::default().with(Arc::new(library()));
    readers
        .read(FILE, files(b"MOC3 and so on"))
        .expect("a model")
}

fn told(model: &mut dyn Model, motions: &[Playing], settings: &[Setting], passed: Option<f32>) {
    model.act(&Acting {
        motions,
        settings,
        skin: None,
        passed,
    });
}

fn playing(name: &str, seconds: f32) -> Vec<Playing> {
    vec![Playing {
        name: name.to_owned(),
        seconds,
        looped: true,
        weight: 1.0,
    }]
}

/// The meshes in the order they are drawn in, by how opaque they are.
fn shown(model: &dyn Model) -> Vec<(f32, usize)> {
    let drawing = model.drawing();
    let steps = drawing.groups.last().expect("a group").steps.iter();
    let steps = steps.map(|step| match step {
        Step::Mesh(mesh) => (mesh.paint.opacity, mesh.indices.len()),
        Step::Group { .. } => panic!("there are no groups"),
    });
    steps.collect()
}

#[test]
fn a_model_is_what_the_library_says() {
    let mut model = model();
    assert_eq!(library().version(), "5.0.1");
    let about = model.about();
    let bounds = Bounds {
        left: 100.0,
        top: 200.0,
        width: 250.0,
        height: 300.0,
    };
    assert_eq!(about.bounds, bounds);
    assert_eq!(
        (about.mouth.len(), &about.mouth[0][..]),
        (1, "ParamMouthOpenY")
    );
    assert_eq!(
        (about.blink.len(), &about.blink[0][..]),
        (1, "ParamEyeLOpen")
    );
    assert_eq!(
        (about.expressions.clone(), about.motion("nod")),
        (vec!["happy".to_owned()], Some(2.0))
    );
    assert_eq!(model.take_textures().len(), 2);

    // The arm of the second part waits its turn, and the glow is cut by the
    // body.
    assert_eq!(shown(model.as_ref()), [(1.0, 6), (1.0, 6), (0.5, 6)]);
    let drawing = model.drawing();
    assert_eq!(drawing.masks.len(), 1);
    let mask = &drawing.masks[0];
    assert!(!mask.open && mask.shapes.len() == 1 && mask.shapes[0].shows);
    assert_eq!(mask.shapes[0].indices, 0..6);
    let Some(Step::Mesh(glow)) = drawing.groups[0].steps.last() else {
        panic!("a mesh");
    };
    assert_eq!(
        (glow.paint.mixing, glow.paint.mask, glow.texture),
        (Mixing::Add, Some(0), 1)
    );
    // Pictures begin at the left top, other than Live2D's.
    assert_eq!(drawing.vertices[0].uv, [0.0, 1.0]);
}

#[test]
fn it_moves_talks_and_blinks() {
    let mut model = model();
    let head = |model: &dyn Model| (model.drawing().vertices[12].at[0] - 200.0) / 100.0 * 30.0;
    told(model.as_mut(), &playing("nod", 0.5), &[], Some(0.1));
    assert!((head(model.as_ref()) - 15.0).abs() < 1e-3);
    // The second arm comes as the first goes.
    let arms = shown(model.as_ref());
    assert!((arms[0].0 - 0.2).abs() < 1e-3, "{arms:?}");
    told(model.as_mut(), &playing("nod", 2.5), &[], None);
    assert!((head(model.as_ref()) - 15.0).abs() < 1e-3);
    assert_eq!(shown(model.as_ref()), [(1.0, 6), (1.0, 6), (0.5, 6)]);

    let set = |parameter: &str, value: f32, weight: f32| Setting {
        parameter: parameter.to_owned(),
        value,
        weight,
    };
    let settings = [
        set("ParamMouthOpenY", 1.0, 0.5),
        set("ParamHair", -9.0, 1.0),
    ];
    told(model.as_mut(), &playing("happy", 9.0), &settings, None);
    assert!((head(model.as_ref()) - 6.0).abs() < 1e-3);
    let drawing = model.drawing();
    // The mouth is half open, and the eye half closed.
    assert_eq!(drawing.vertices[2].at[1], 300.0 - 150.0);
    assert_eq!(drawing.vertices[14].at[1], 300.0 - 50.0);
    // An arm that shows its back is not drawn; both sides of another are.
    assert_eq!(shown(model.as_ref()), [(1.0, 6), (0.5, 6)]);

    // Another one of the same file does not move with it.
    assert_eq!(head(model.again().as_ref()), 0.0);
}

#[test]
fn a_part_that_is_drawn_first_is_put_on_the_others_as_a_whole() {
    let newer = Live2d {
        core: Arc::new(Core::of(Functions {
            orders: Some(all_orders),
            drawable_orders: None,
            parents: Some(parents),
            part_parents: Some(part_parents),
            offscreen_count: Some(one),
            offscreen_owners: Some(owners),
            offscreen_opacities: Some(faint),
            ..functions()
        })),
    };
    let readers = kuroko_model::Readers::default().with(Arc::new(newer));
    let mut model = readers.read(FILE, files(b"MOC3")).expect("a model");
    told(model.as_mut(), &playing("nod", 0.5), &[], None);
    let [inner, whole] = &model.drawing().groups[..] else {
        panic!("two groups");
    };
    assert!(matches!(&inner.steps[..], [Step::Mesh(arm)] if arm.paint.opacity == 1.0));
    assert_eq!(whole.steps.len(), 3);
    let last = whole.steps.last();
    assert!(matches!(last, Some(Step::Group { group: 0, paint }) if paint.opacity == 0.5));
}

#[test]
fn a_broken_file_is_reported() {
    let readers = kuroko_model::Readers::default().with(Arc::new(library()));
    let broken = readers.read(FILE, files(b"MOC9")).err().expect("an error");
    assert!(broken.to_string().contains(".moc3"), "{broken}");
    let read = files(b"MOC3");
    let lost = readers.read(FILE, |file| match file.ends_with(".exp3.json") {
        true => Err("it is not there".to_owned()),
        false => read(file),
    });
    let lost = lost.err().expect("an error").to_string();
    assert!(lost.contains("faces/happy.exp3.json"), "{lost}");
}

#[test]
fn without_the_library_it_says_what_to_do() {
    // The one computer that has it runs the other tests with it.
    if std::env::var_os(crate::PLACE).is_none() {
        let error = Live2d::find().err().expect("no library").to_string();
        assert!(error.contains(crate::LIBRARY) && error.contains(crate::PLACE));
    }
}
