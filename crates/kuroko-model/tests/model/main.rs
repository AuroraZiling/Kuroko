//! Models as programs use them: opened from a file, told what to do, and
//! looked at.

use std::sync::Arc;

use kuroko_model::{
    Acting, Files, Mixing, Model, ModelError, Opened, Playing, Readers, Setting, Step, Texture,
    sample,
};
use serde_json::{Value, json};

fn open(bytes: Vec<u8>) -> Result<Box<dyn Model>, ModelError> {
    Readers::default().read("rin.inp", |_| Ok(bytes.clone()))
}

fn doll() -> Box<dyn Model> {
    open(sample::doll()).unwrap()
}

fn small(nodes: Value, param: Value) -> Box<dyn Model> {
    let puppet = json!({ "nodes": nodes, "param": param });
    let picture = sample::tga(1, 1, &[255; 4]);
    open(sample::pack(&puppet, &[(1, picture)])).unwrap()
}

/// A square of 10 pixels from its own middle on.
fn square(uuid: u32, more: Value) -> Value {
    let mut part = json!({
        "uuid": uuid, "type": "Part", "textures": [0],
        "mesh": { "verts": [0, 0, 10, 0, 10, 10, 0, 10], "uvs": [0, 0, 1, 0, 1, 1, 0, 1],
            "indices": [0, 1, 2, 0, 2, 3] },
    });
    part.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    part
}

fn set(parameter: &str, value: f32) -> Setting {
    Setting {
        parameter: parameter.to_owned(),
        value,
        weight: 1.0,
    }
}

/// Where the first corner of each mesh that is drawn is.
fn corners(model: &dyn Model) -> Vec<[f32; 2]> {
    let drawing = model.drawing();
    let steps = drawing.groups.iter().flat_map(|group| &group.steps);
    let meshes = steps.filter_map(|step| match step {
        Step::Mesh(mesh) => Some(mesh.indices.start as usize),
        Step::Group { .. } => None,
    });
    meshes
        .map(|at| drawing.vertices[drawing.indices[at] as usize].at)
        .collect()
}

#[test]
fn a_model_says_what_it_has() {
    let mut doll = doll();
    let about = doll.about();
    let motions: Vec<_> = about.motions.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(motions, ["idle", "wave"]);
    assert!((about.motion("idle").unwrap() - 4.0).abs() < 1e-4);
    let names: Vec<_> = about.parameters.iter().map(|one| &one.name[..]).collect();
    assert_eq!(
        names,
        [
            "Head.x",
            "Head.y",
            "Eyes Blink",
            "Mouth Open",
            "Blush",
            "Arm",
            "Hair",
            "Lean"
        ]
    );
    assert_eq!(
        (&about.mouth[..], &about.blink[..]),
        (
            &["Mouth Open".to_owned()][..],
            &["Eyes Blink".to_owned()][..]
        )
    );
    assert_eq!(about.parameter("Mouth Open").unwrap().far_end(), 1.0);
    let bounds = about.bounds;
    assert!(bounds.width > 200.0 && bounds.height > 400.0, "{bounds:?}");
    let textures = doll.take_textures();
    assert!(matches!(textures[..], [Texture::Pixels { width: 512, .. }]));
}

#[test]
fn a_model_does_what_it_is_told() {
    let mut doll = doll();
    let rest = doll.drawing().clone();
    doll.act(&Acting {
        settings: &[set("Head.x", 1.0)],
        ..Default::default()
    });
    let turned = doll.drawing().clone();
    assert_ne!(rest.vertices, turned.vertices);
    assert_eq!(rest.indices, turned.indices);
    // A motion that is over stays at its end, here as it began.
    let wave = |seconds, weight| Playing {
        name: "wave".to_owned(),
        seconds,
        looped: false,
        weight,
    };
    let mut after = |seconds, weight| {
        doll.act(&Acting {
            motions: &[wave(seconds, weight)],
            ..Default::default()
        });
        doll.drawing().vertices.clone()
    };
    assert_ne!(after(0.4, 1.0), rest.vertices);
    assert_eq!(after(0.4, 0.0), rest.vertices);
    assert_eq!(after(9.0, 1.0), rest.vertices);
}

#[test]
fn hair_swings_when_time_passes() {
    let mut doll = doll();
    let mut lean = |value, passed| {
        doll.act(&Acting {
            settings: &[set("Lean", value)],
            passed,
            ..Default::default()
        });
        doll.drawing().vertices.clone()
    };
    let still = lean(1.0, None);
    lean(0.0, None);
    let first = lean(1.0, Some(0.016));
    assert_ne!(first, still, "it takes time to come to rest");
    for _ in 0..600 {
        lean(1.0, Some(0.016));
    }
    let last = lean(1.0, Some(0.016));
    let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let most = last.iter().zip(&still).map(|(a, b)| far(a.at, b.at));
    assert!(most.fold(0.0, f32::max) < 0.5);
}

#[test]
fn nodes_lie_in_each_other_and_over_each_other() {
    let inner = square(
        3,
        json!({ "zsort": 1, "transform": { "trans": [5, 0, 0] } }),
    );
    let outer = json!({
        "transform": { "trans": [100, 50, 0], "scale": [2, 2] }, "zsort": 1, "children": [inner],
    });
    let near = square(4, json!({ "zsort": 0.5, "lockToRoot": true }));
    let hidden = square(
        5,
        json!({ "enabled": false, "children": [square(6, json!({}))] }),
    );
    let root = json!({ "uuid": 1, "type": "Node", "children": [near, square(2, outer), hidden] });
    let mut model = small(root, json!([]));
    // The farthest first: deep in what is itself deep.
    assert_eq!(corners(&*model), [[110.0, 50.0], [100.0, 50.0], [0.0, 0.0]]);
    model.act(&Acting::default());
    assert_eq!(model.drawing().groups.len(), 1);
}

#[test]
fn a_group_bends_what_is_in_it() {
    let inside = square(3, json!({ "transform": { "trans": [10, 10, 0] } }));
    let place = json!({ "uuid": 4, "type": "Node", "transform": { "trans": [40, 10, 0] },
        "children": [square(5, json!({}))] });
    let group = |moves: bool| {
        json!({ "uuid": 2, "type": "MeshGroup", "translate_children": moves,
            "mesh": { "verts": [0, 0, 50, 0, 50, 50, 0, 50], "indices": [0, 1, 2, 0, 2, 3] },
            "children": [inside, place] })
    };
    let param = json!([{
        "uuid": 9, "name": "Bend", "axis_points": [[0, 1], [0]],
        "bindings": [{ "node": 2, "param_name": "deform", "interpolate_mode": "Linear",
            "values": [[[[0, 0], [0, 0], [0, 0], [0, 0]]], [[[0, 0], [50, 0], [50, 0], [0, 0]]]] }],
    }]);
    for moves in [false, true] {
        let root = json!({ "uuid": 1, "type": "Node", "children": [group(moves)] });
        let mut model = small(root, param.clone());
        let rest = corners(&*model);
        assert!((rest[0][0] - 10.0).abs() < 1e-3 && (rest[1][0] - 40.0).abs() < 1e-3);
        let bend = [set("Bend", 1.0)];
        model.act(&Acting {
            settings: &bend,
            ..Default::default()
        });
        // The group is twice as wide.
        let [first, second] = corners(&*model)[..] else {
            panic!("both are drawn")
        };
        assert!((first[0] - 20.0).abs() < 1e-3 && (first[1] - 10.0).abs() < 1e-3);
        let expected = if moves { 80.0 } else { 40.0 };
        assert!((second[0] - expected).abs() < 1e-3, "{second:?}");
    }
}

#[test]
fn composites_and_masks_are_told_apart() {
    let masked = square(
        4,
        json!({ "blend_mode": "Multiply", "masks": [{ "source": 3, "mode": "Mask" }] }),
    );
    let old = square(5, json!({ "masked_by": [3], "mask_mode": "DodgeMask" }));
    let composite = json!({ "uuid": 2, "type": "Composite", "opacity": 0.5,
        "children": [square(3, json!({ "zsort": 2 })), masked, old] });
    let root = json!({ "uuid": 1, "type": "Node",
        "children": [composite, square(6, json!({ "zsort": -1 }))] });
    let model = small(root, json!([]));
    let drawing = model.drawing();
    let [inner, whole] = &drawing.groups[..] else {
        panic!("one for the composite, one for all")
    };
    assert_eq!((inner.steps.len(), whole.steps.len()), (3, 2));
    assert!(matches!(&whole.steps[0], Step::Group { group: 0, paint } if paint.opacity == 0.5));
    let Step::Mesh(multiplied) = &inner.steps[1] else {
        panic!("a part")
    };
    assert_eq!(multiplied.paint.mixing, Mixing::Multiply);
    let masks = &drawing.masks;
    assert_eq!(masks.len(), 2);
    assert!(!masks[0].open && masks[0].shapes[0].shows);
    assert!(masks[1].open && !masks[1].shapes[0].shows);
}

#[test]
fn what_is_no_model_says_so() {
    let told = |bytes: &[u8]| open(bytes.to_vec()).err().unwrap().to_string();
    assert!(told(b"PNG").contains("no model of Inochi2D"));
    assert!(told(b"INP2\0\0\0\0").contains("second format"));
    let whole = sample::doll();
    assert!(told(&whole[..2000]).contains("ends too early"));
    assert!(told(&whole[..whole.len() - 9]).contains("ends too early"));
    let puppet = sample::puppet();
    let packed = sample::pack(&puppet, &[(2, vec![0; 16])]);
    assert!(told(&packed).contains("one kind of graphics card"));
    let nothing = sample::pack(&json!({ "nodes": { "uuid": 1 } }), &[]);
    assert!(told(&nothing).contains("shows nothing"));

    let readers = Readers::default();
    assert!(readers.takes("assets/models/Rin.INP") && !readers.takes("assets/models/rin.moc3"));
    assert_eq!(
        readers.read("rin.moc3", |_| Ok(Vec::new())).err(),
        Some(ModelError::NoReader("rin.moc3".to_owned()))
    );
    let missing = readers.read("rin.inp", |_| Err("no such file".to_owned()));
    assert!(matches!(missing.err(), Some(ModelError::Missing { .. })));
}

#[test]
fn a_reader_asks_for_the_files_it_needs() {
    struct Two;
    impl kuroko_model::Reader for Two {
        fn name(&self) -> &'static str {
            "Two"
        }
        fn takes(&self, file: &str) -> bool {
            file.ends_with(".two")
        }
        fn open(&self, file: &str, files: &Files) -> Result<Opened, ModelError> {
            if !files.contains_key(&format!("{file}/second")) {
                return Ok(Opened::Needs(vec![format!("{file}/second")]));
            }
            Err(ModelError::Runtime("both are there".to_owned()))
        }
    }
    let readers = Readers::default().with(Arc::new(Two));
    assert_eq!(readers.names().collect::<Vec<_>>(), ["Inochi2D", "Two"]);
    let mut read = Vec::new();
    let error = readers.read("a.two", |file| {
        read.push(file.to_owned());
        Ok(Vec::new())
    });
    assert_eq!(read, ["a.two", "a.two/second"]);
    assert!(matches!(error.err(), Some(ModelError::Runtime(_))));
}
