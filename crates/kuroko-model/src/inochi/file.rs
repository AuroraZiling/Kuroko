//! The files of Inochi2D: a header, a puppet as JSON, and its pictures.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;

use crate::{ModelError, Texture, tga};

const MAGIC: &[u8] = b"TRNSRTS\0";
const PICTURES: &[u8] = b"TEX_SECT";
/// How files of Inochi2D 0.9 and later begin.
const LATER: &[u8] = b"INP2";

/// What stands where a part has no picture.
const NO_PICTURE: i64 = 0xffff_ffff;

fn broken(what: impl Into<String>) -> ModelError {
    ModelError::Broken(what.into())
}

/// Reads a file into its puppet and its pictures.
pub(super) fn read(file: &str, bytes: &[u8]) -> Result<(Puppet, Vec<Texture>), ModelError> {
    if bytes.starts_with(LATER) {
        let message = format!(
            "`{file}` is in the second format of Inochi2D; save it for version 0.8, whose files \
             this program reads"
        );
        return Err(ModelError::Version(message));
    }
    let short = || broken(format!("`{file}` ends too early"));
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| broken(format!("`{file}` is no model of Inochi2D")))?;
    let (json, rest) = counted(rest).ok_or_else(short)?;
    let puppet = serde_json::from_slice(json)
        .map_err(|error| broken(format!("the puppet in `{file}` cannot be read: {error}")))?;

    let mut textures = Vec::new();
    let Some(rest) = rest.strip_prefix(PICTURES) else {
        return Err(broken(format!("`{file}` has no pictures")));
    };
    let (count, mut rest) = number(rest).ok_or_else(short)?;
    for at in 1..=count {
        let (length, tail) = number(rest).ok_or_else(short)?;
        let (&format, tail) = tail.split_first().ok_or_else(short)?;
        let (picture, tail) = tail.split_at_checked(length).ok_or_else(short)?;
        rest = tail;
        textures.push(match format {
            0 => Texture::File {
                bytes: picture.to_vec(),
                premultiplied: false,
            },
            1 => {
                let Some((width, height, rgba)) = tga::read(picture) else {
                    return Err(broken(format!("picture {at} of `{file}` cannot be read")));
                };
                Texture::Pixels {
                    width,
                    height,
                    rgba,
                }
            }
            _ => {
                let message = format!(
                    "picture {at} of `{file}` is packed for one kind of graphics card; export the \
                     model with PNG or TGA pictures"
                );
                return Err(broken(message));
            }
        });
    }
    // What follows is what editors keep for themselves.
    Ok((puppet, textures))
}

fn number(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let (number, rest) = bytes.split_first_chunk()?;
    Some((u32::from_be_bytes(*number) as usize, rest))
}

fn counted(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = number(bytes)?;
    rest.split_at_checked(length)
}

#[derive(Debug, Deserialize)]
pub(super) struct Puppet {
    #[serde(default, deserialize_with = "or_default")]
    pub(super) physics: World,
    pub(super) nodes: Node,
    #[serde(default, deserialize_with = "or_default")]
    pub(super) param: Vec<Param>,
    #[serde(default, deserialize_with = "or_default")]
    pub(super) animations: BTreeMap<String, Animation>,
}

/// How things fall.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub(super) struct World {
    #[serde(rename = "pixelsPerMeter")]
    pub(super) pixels_per_meter: f32,
    pub(super) gravity: f32,
}

impl Default for World {
    fn default() -> Self {
        Self {
            pixels_per_meter: 1000.0,
            gravity: 9.8,
        }
    }
}

/// Any node; which of the fields count depends on its `type`.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub(super) struct Node {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) uuid: u64,
    pub(super) enabled: bool,
    pub(super) zsort: f32,
    #[serde(deserialize_with = "or_default")]
    pub(super) transform: Transform,
    #[serde(rename = "lockToRoot")]
    pub(super) lock_to_root: bool,
    #[serde(deserialize_with = "or_default")]
    pub(super) children: Vec<Node>,

    // What has a mesh.
    #[serde(deserialize_with = "or_default")]
    pub(super) mesh: MeshData,

    // Parts and composites.
    #[serde(deserialize_with = "or_default")]
    pub(super) textures: Vec<i64>,
    #[serde(deserialize_with = "word")]
    pub(super) blend_mode: String,
    pub(super) tint: [f32; 3],
    #[serde(rename = "screenTint")]
    pub(super) screen_tint: [f32; 3],
    pub(super) mask_threshold: f32,
    pub(super) opacity: f32,
    #[serde(deserialize_with = "or_default")]
    pub(super) masks: Vec<MaskOf>,
    /// How masks were written before there was more than one way.
    #[serde(deserialize_with = "or_default")]
    pub(super) masked_by: Vec<u64>,
    #[serde(deserialize_with = "word")]
    pub(super) mask_mode: String,
    pub(super) propagate_meshgroup: bool,

    // Groups that bend what is in them.
    pub(super) dynamic_deformation: bool,
    pub(super) translate_children: bool,

    // What swings.
    pub(super) param: u64,
    #[serde(deserialize_with = "word")]
    pub(super) model_type: String,
    #[serde(deserialize_with = "word")]
    pub(super) map_mode: String,
    pub(super) gravity: f32,
    pub(super) length: f32,
    pub(super) frequency: f32,
    pub(super) angle_damping: f32,
    pub(super) length_damping: f32,
    pub(super) output_scale: [f32; 2],
    pub(super) local_only: bool,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            kind: String::new(),
            uuid: 0,
            enabled: true,
            zsort: 0.0,
            transform: Transform::default(),
            lock_to_root: false,
            children: Vec::new(),
            mesh: MeshData::default(),
            textures: Vec::new(),
            blend_mode: String::new(),
            tint: [1.0; 3],
            screen_tint: [0.0; 3],
            mask_threshold: 0.5,
            opacity: 1.0,
            masks: Vec::new(),
            masked_by: Vec::new(),
            mask_mode: String::new(),
            propagate_meshgroup: false,
            dynamic_deformation: false,
            translate_children: false,
            param: 0,
            model_type: String::new(),
            map_mode: String::new(),
            gravity: 1.0,
            length: 100.0,
            frequency: 1.0,
            angle_damping: 0.5,
            length_damping: 0.5,
            output_scale: [1.0; 2],
            local_only: false,
        }
    }
}

impl Node {
    /// The picture of its colors.
    pub(super) fn picture(&self) -> Option<usize> {
        let first = self.textures.first().copied();
        let first = first.filter(|&picture| picture != NO_PICTURE)?;
        usize::try_from(first).ok()
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub(super) struct Transform {
    pub(super) trans: [f32; 3],
    pub(super) rot: [f32; 3],
    pub(super) scale: [f32; 2],
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            trans: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0; 2],
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct MeshData {
    /// `x` and `y` by turns.
    pub(super) verts: Vec<f32>,
    /// `u` and `v` by turns.
    #[serde(deserialize_with = "or_default")]
    pub(super) uvs: Vec<f32>,
    pub(super) indices: Vec<u32>,
    /// What the corners turn around.
    #[serde(deserialize_with = "or_default")]
    pub(super) origin: [f32; 2],
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct MaskOf {
    pub(super) source: u64,
    #[serde(deserialize_with = "word")]
    pub(super) mode: String,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub(super) struct Param {
    pub(super) uuid: u64,
    pub(super) name: String,
    pub(super) is_vec2: bool,
    pub(super) min: [f32; 2],
    pub(super) max: [f32; 2],
    pub(super) defaults: [f32; 2],
    #[serde(deserialize_with = "or_default")]
    pub(super) axis_points: Vec<Vec<f32>>,
    #[serde(deserialize_with = "or_default")]
    pub(super) bindings: Vec<Binding>,
}

impl Default for Param {
    fn default() -> Self {
        Self {
            uuid: 0,
            name: String::new(),
            is_vec2: false,
            min: [0.0; 2],
            max: [1.0; 2],
            defaults: [0.0; 2],
            axis_points: Vec::new(),
            bindings: Vec::new(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Binding {
    pub(super) node: u64,
    pub(super) param_name: String,
    /// By the points of the first axis, then by those of the second: a number,
    /// or how far each corner is moved.
    pub(super) values: Value,
    #[serde(deserialize_with = "word")]
    pub(super) interpolate_mode: String,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub(super) struct Animation {
    /// Seconds for each frame.
    pub(super) timestep: f32,
    pub(super) additive: bool,
    #[serde(rename = "animationWeight")]
    pub(super) weight: f32,
    pub(super) length: i32,
    #[serde(rename = "leadIn")]
    pub(super) lead_in: i32,
    #[serde(rename = "leadOut")]
    pub(super) lead_out: i32,
    #[serde(deserialize_with = "or_default")]
    pub(super) lanes: Vec<Lane>,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            timestep: 0.0166,
            additive: false,
            weight: 1.0,
            length: 0,
            lead_in: -1,
            lead_out: -1,
            lanes: Vec::new(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Lane {
    #[serde(deserialize_with = "word")]
    pub(super) interpolation: String,
    /// The parameter it moves.
    pub(super) uuid: u64,
    /// Which axis of it.
    pub(super) target: usize,
    pub(super) keyframes: Vec<Frame>,
    #[serde(deserialize_with = "word")]
    pub(super) merge_mode: String,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub(super) struct Frame {
    pub(super) frame: i32,
    pub(super) value: f32,
    pub(super) tension: f32,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            frame: 0,
            value: 0.0,
            tension: 0.5,
        }
    }
}

/// What a name says, without looking at its case: files have both.
fn word<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(text) => text.to_lowercase(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    })
}

/// Nothing is as good as what is not there.
fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + DeserializeOwned,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}
