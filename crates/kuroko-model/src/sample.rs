//! A small model of Inochi2D for tests, drawn here: somebody with a face that
//! blinks, talks and smiles, hair that swings, and an arm that waves.

use serde_json::{Value, json};

/// The size of the picture that all its parts are cut out of.
const SHEET: u32 = 512;
/// What stands where there is no picture.
const NONE: u32 = u32::MAX;

/// The model as a file.
pub fn doll() -> Vec<u8> {
    pack(&puppet(), &[(1, tga(SHEET, SHEET, &sheet()))])
}

/// Writes a file of Inochi2D: a puppet, and its pictures with the number of
/// their format, 0 for PNG and 1 for TGA.
pub fn pack(puppet: &Value, pictures: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let puppet = puppet.to_string();
    let mut file = b"TRNSRTS\0".to_vec();
    let number = |file: &mut Vec<u8>, number: usize| {
        file.extend_from_slice(&(number as u32).to_be_bytes());
    };
    number(&mut file, puppet.len());
    file.extend_from_slice(puppet.as_bytes());
    file.extend_from_slice(b"TEX_SECT");
    number(&mut file, pictures.len());
    for (format, picture) in pictures {
        number(&mut file, picture.len());
        file.push(*format);
        file.extend_from_slice(picture);
    }
    file
}

/// Writes a picture of four bytes a pixel as a TGA file.
pub fn tga(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut file = vec![0; 18];
    file[2] = 2;
    file[12..14].copy_from_slice(&(width as u16).to_le_bytes());
    file[14..16].copy_from_slice(&(height as u16).to_le_bytes());
    file[16] = 32;
    file[17] = 0x20;
    for pixel in rgba.as_chunks::<4>().0 {
        let [red, green, blue, alpha] = *pixel;
        file.extend_from_slice(&[blue, green, red, alpha]);
    }
    file
}

/// Where a part is in the picture: its left top, and its size.
type Cut = [f32; 4];

const HEAD: Cut = [0.0, 0.0, 200.0, 220.0];
const HAIR: Cut = [200.0, 0.0, 220.0, 260.0];
const EYE: Cut = [430.0, 0.0, 40.0, 40.0];
const PUPIL: Cut = [430.0, 50.0, 24.0, 24.0];
const MOUTH: Cut = [430.0, 80.0, 50.0, 26.0];
const BLUSH: Cut = [430.0, 110.0, 44.0, 24.0];
const BODY: Cut = [0.0, 262.0, 190.0, 250.0];
const ARM: Cut = [200.0, 262.0, 44.0, 200.0];
const LOCK: Cut = [250.0, 262.0, 40.0, 160.0];

/// The picture that the parts are cut out of.
fn sheet() -> Vec<u8> {
    let round = |[left, top, width, height]: Cut, x: f32, y: f32| {
        let (across, down) = (
            (x - left) / width * 2.0 - 1.0,
            (y - top) / height * 2.0 - 1.0,
        );
        // Straighter than an ellipse, so that it fills its place.
        let far = (across.abs().powf(2.6) + down.abs().powf(2.6)).powf(1.0 / 2.6);
        let edge = 2.0 / width.min(height) * 1.5;
        ((1.0 - far) / edge).clamp(0.0, 1.0)
    };
    let parts: [(Cut, [f32; 3]); 9] = [
        (HEAD, [0.98, 0.87, 0.8]),
        (HAIR, [0.36, 0.3, 0.5]),
        (EYE, [1.0, 1.0, 1.0]),
        (PUPIL, [0.2, 0.35, 0.6]),
        (MOUTH, [0.72, 0.25, 0.3]),
        (BLUSH, [0.98, 0.5, 0.5]),
        (BODY, [0.25, 0.42, 0.62]),
        (ARM, [0.3, 0.5, 0.72]),
        (LOCK, [0.44, 0.37, 0.6]),
    ];
    let mut rgba = vec![0; (SHEET * SHEET * 4) as usize];
    for (at, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let at = at as u32;
        let (x, y) = ((at % SHEET) as f32 + 0.5, (at / SHEET) as f32 + 0.5);
        for (cut, color) in &parts {
            let [left, top, width, height] = *cut;
            let there = x >= left && x < left + width && y >= top && y < top + height;
            if there {
                for (value, color) in pixel.iter_mut().zip(color) {
                    *value = (color * 255.0) as u8;
                }
                pixel[3] = (round(*cut, x, y) * 255.0) as u8;
            }
        }
    }
    rgba
}

/// A mesh of `wide` × `high` boxes that shows a part of the picture around
/// `middle`.
fn mesh([left, top, width, height]: Cut, wide: u32, high: u32, middle: [f32; 2]) -> Value {
    let (mut verts, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let side = SHEET as f32;
    for row in 0..=high {
        for column in 0..=wide {
            let (x, y) = (
                column as f32 / wide as f32 * width,
                row as f32 / high as f32 * height,
            );
            verts.extend([x - middle[0], y - middle[1]]);
            uvs.extend([(left + x) / side, (top + y) / side]);
        }
    }
    for row in 0..high {
        for column in 0..wide {
            let one = row * (wide + 1) + column;
            let below = one + wide + 1;
            indices.extend([one, one + 1, below, below, one + 1, below + 1]);
        }
    }
    json!({ "verts": verts, "uvs": uvs, "indices": indices, "origin": [0, 0] })
}

fn place(x: f32, y: f32) -> Value {
    json!({ "trans": [x, y, 0], "rot": [0, 0, 0], "scale": [1, 1] })
}

struct Part {
    uuid: u32,
    name: &'static str,
    cut: Cut,
    at: [f32; 2],
    depth: f32,
}

impl Part {
    fn node(&self, more: Value) -> Value {
        let [_, _, width, height] = self.cut;
        self.around([width / 2.0, height / 2.0], more)
    }

    /// The part with the point in it that it turns around.
    fn around(&self, middle: [f32; 2], more: Value) -> Value {
        let mut node = json!({
            "uuid": self.uuid, "name": self.name, "type": "Part", "enabled": true,
            "zsort": self.depth, "transform": place(self.at[0], self.at[1]), "lockToRoot": false,
            "mesh": mesh(self.cut, 2, 4, middle), "textures": [0, NONE, NONE],
            "blend_mode": "Normal", "tint": [1, 1, 1], "screenTint": [0, 0, 0],
            "emissionStrength": 1, "mask_threshold": 0.5, "opacity": 1, "children": [],
        });
        if let (Value::Object(node), Value::Object(more)) = (&mut node, more) {
            node.extend(more);
        }
        node
    }
}

/// Moves a node with a parameter that has two points.
fn bind(node: u32, what: &str, from: f32, to: f32) -> Value {
    json!({
        "node": node, "param_name": what, "values": [[from], [to]],
        "isSet": [[true], [true]], "interpolate_mode": "Linear",
    })
}

fn param(uuid: u32, name: &str, [least, usual, most]: [f32; 3], bindings: Vec<Value>) -> Value {
    json!({
        "uuid": uuid, "name": name, "is_vec2": false, "min": [least, 0], "max": [most, 1],
        "defaults": [usual, 0], "axis_points": [[0, 1], [0]], "merge_mode": "Additive",
        "bindings": bindings,
    })
}

/// The puppet: what it is made of, and what moves it.
pub fn puppet() -> Value {
    let part = |uuid, name, cut, at, depth| Part {
        uuid,
        name,
        cut,
        at,
        depth,
    };
    let eye = |uuid: u32, x: f32| {
        let pupil = part(uuid + 1, "Pupil", PUPIL, [0.0, 2.0], -0.1);
        let pupil = pupil.node(json!({ "masks": [{ "source": uuid, "mode": "Mask" }] }));
        part(uuid, "Eye", EYE, [x, -10.0], -1.0).node(json!({ "children": [pupil] }))
    };
    let blush = |uuid, x| {
        let blush = part(uuid, "Blush", BLUSH, [x, 26.0], -0.9);
        blush.node(json!({ "blend_mode": "Multiply", "opacity": 0.0 }))
    };
    let lock = part(30, "Lock", LOCK, [-88.0, -40.0], -2.0);
    let swings = json!({
        "uuid": 31, "name": "Swinging", "type": "SimplePhysics", "enabled": true, "zsort": 0,
        "transform": place(-88.0, -40.0), "lockToRoot": false, "param": 105,
        "model_type": "Pendulum", "map_mode": "AngleLength", "gravity": 1, "length": 140,
        "frequency": 1, "angle_damping": 0.2, "length_damping": 0.5, "output_scale": [1, 1],
        "children": [],
    });
    let head = part(20, "Head", HEAD, [0.0, 0.0], 0.0);
    let face = json!({
        "uuid": 11, "name": "Face", "type": "MeshGroup", "enabled": true, "zsort": 0,
        "transform": place(0.0, -110.0), "lockToRoot": false, "dynamic_deformation": false,
        "translate_children": true, "mesh": mesh([0.0, 0.0, 280.0, 300.0], 2, 2, [140.0, 150.0]),
        "children": [
            part(12, "Back hair", HAIR, [0.0, 6.0], 1.0).node(json!({})),
            head.node(json!({ "children": [
                eye(21, -44.0), eye(23, 44.0), blush(25, -62.0), blush(26, 62.0),
                part(27, "Mouth", MOUTH, [0.0, 58.0], -1.0).node(json!({})),
            ] })),
            lock.around([20.0, 10.0], json!({})),
        ],
    });
    let neck = json!({
        "uuid": 10, "name": "Neck", "type": "Node", "enabled": true, "zsort": -3,
        "transform": place(0.0, -110.0), "lockToRoot": false, "children": [face, swings],
    });
    let body = json!({
        "uuid": 40, "name": "Clothes", "type": "Composite", "enabled": true, "zsort": 0,
        "transform": place(0.0, 0.0), "lockToRoot": false, "blend_mode": "Normal",
        "tint": [1, 1, 1], "screenTint": [0, 0, 0], "opacity": 1, "mask_threshold": 0.5,
        "children": [
            part(41, "Body", BODY, [0.0, 20.0], 0.0).node(json!({})),
            part(42, "Shade", BLUSH, [0.0, -90.0], -1.0).node(json!({
                "blend_mode": "ClipToLower", "tint": [0.2, 0.3, 0.5], "opacity": 0.6,
            })),
        ],
    });
    let arm = part(43, "Arm", ARM, [90.0, -60.0], 1.0).around([22.0, 14.0], json!({}));

    // The head turns by moving the middle of what bends it.
    let bent = |right: f32, down: f32| {
        let mut corners = [[0.0; 2]; 9];
        corners[4] = [right, down];
        corners[1] = [right * 0.6, down * 0.4];
        corners[7] = [right * 0.5, down * 0.4];
        json!(corners)
    };
    let turn = json!({
        "uuid": 100, "name": "Head", "is_vec2": true, "min": [-1, -1], "max": [1, 1],
        "defaults": [0, 0], "axis_points": [[0, 0.5, 1], [0, 0.5, 1]], "merge_mode": "Additive",
        "bindings": [{
            "node": 11, "param_name": "deform", "interpolate_mode": "Linear",
            "isSet": [[true, true, true], [true, true, true], [true, true, true]],
            "values": [
                [bent(-24.0, -20.0), bent(-24.0, 0.0), bent(-24.0, 20.0)],
                [bent(0.0, -20.0), bent(0.0, 0.0), bent(0.0, 20.0)],
                [bent(24.0, -20.0), bent(24.0, 0.0), bent(24.0, 20.0)],
            ],
        }],
    });
    let lids = vec![
        bind(21, "transform.s.y", 1.0, 0.08),
        bind(23, "transform.s.y", 1.0, 0.08),
    ];
    let mouth = vec![
        bind(27, "transform.s.y", 0.2, 1.3),
        bind(27, "transform.s.x", 1.0, 0.8),
    ];
    let shy = vec![bind(25, "opacity", 0.0, 1.0), bind(26, "opacity", 0.0, 1.0)];
    // A blush is there with the opacity it has, times this one.
    let shown = |mut node: Value| {
        node["opacity"] = json!(0.8);
        node
    };
    let mut root = json!({
        "uuid": 1, "name": "Root", "type": "Node", "enabled": true, "zsort": 0,
        "transform": place(0.0, 0.0), "lockToRoot": false, "children": [neck, body, arm],
    });
    let face = &mut root["children"][0]["children"][0]["children"][1]["children"];
    for at in [2, 3] {
        face[at] = shown(face[at].take());
    }
    let frames = |uuid: u32, axis: u32, frames: &[(u32, f32)]| {
        let frames = frames.iter();
        let frames: Vec<_> = frames
            .map(|(frame, value)| json!({ "frame": frame, "value": value, "tension": 0.5 }))
            .collect();
        json!({
            "interpolation": "Cubic", "uuid": uuid, "target": axis, "keyframes": frames,
            "merge_mode": "Forced",
        })
    };
    let animation = |length: u32, lanes: Vec<Value>| {
        json!({
            "timestep": 0.05, "additive": false, "animationWeight": 1, "length": length,
            "leadIn": -1, "leadOut": -1, "lanes": lanes,
        })
    };
    json!({
        "meta": { "name": "Doll", "version": "1.0-alpha" },
        "physics": { "pixelsPerMeter": 1000, "gravity": 9.8 },
        "nodes": root,
        "param": [
            turn,
            param(101, "Eyes Blink", [0.0, 0.0, 1.0], lids),
            param(102, "Mouth Open", [0.0, 0.0, 1.0], mouth),
            param(103, "Blush", [0.0, 0.0, 1.0], shy),
            param(104, "Arm", [0.0, 0.0, 1.0], vec![bind(43, "transform.r.z", 0.0, -2.4)]),
            param(105, "Hair", [-0.5, 0.0, 0.5], vec![bind(30, "transform.r.z", -1.5, 1.5)]),
            param(106, "Lean", [-1.0, 0.0, 1.0], vec![bind(10, "transform.r.z", -0.2, 0.2)]),
        ],
        "animations": {
            "idle": animation(81, vec![
                frames(100, 0, &[(0, 0.0), (20, 0.5), (60, -0.5), (80, 0.0)]),
                frames(106, 0, &[(0, 0.0), (30, 0.35), (60, -0.35), (80, 0.0)]),
            ]),
            "wave": animation(31, vec![
                frames(104, 0, &[(0, 0.0), (8, 1.0), (13, 0.8), (18, 1.0), (30, 0.0)]),
            ]),
        },
    })
}
