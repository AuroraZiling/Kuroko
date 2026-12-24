//! A Live2D model as Kuroko's stage knows models.

use std::{collections::HashMap, ops::Range, sync::Arc};

use kuroko_model::{
    About, Acting, Bounds, Drawing, Files, Group, Mask, Mesh, Mixing, Model, ModelError,
    MotionInfo, Opened, Paint, Parameter, Playing, Shape, Step, Texture, Vertex, beside,
};

use crate::{
    core::Core,
    files::{Blend, Curve, Expression, Motion, Physics, Pose, Settings, motion_names, parse},
    moc::{Body, Look, Moc},
    swing::{Hanging, Swing},
};

/// The flags of a mesh.
const ADDS: u8 = 1;
const MULTIPLIES: u8 = 1 << 1;
const DOUBLE_SIDED: u8 = 1 << 2;
const INVERTED: u8 = 1 << 3;
/// How long parts take to change places, where the file does not say.
const POSE: f32 = 0.5;

/// What a curve of a motion moves.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Moves {
    Parameter(usize),
    Part(usize),
    /// The whole model.
    Opacity,
}

/// What of a model never changes.
struct Sheet {
    about: About,
    /// The least, the usual and the most of each parameter.
    ranges: Vec<[f32; 3]>,
    motions: HashMap<String, Vec<(Moves, Curve)>>,
    expressions: HashMap<String, Vec<(usize, f32, Blend)>>,
    swings: Vec<Swing>,
    /// The parts that take turns, each with those that go with it, and how long
    /// it takes.
    turns: Vec<Vec<Vec<usize>>>,
    turning: f32,
    /// How opaque the parts are by themselves.
    parts: Vec<f32>,
    /// Which way round the triangles of a mesh go where it shows its front; 0
    /// for one that shows both sides.
    fronts: Vec<f32>,
    /// From units to pixels.
    origin: [f32; 2],
    unit: f32,
}

struct Live {
    sheet: Arc<Sheet>,
    body: Body,
    textures: Vec<Texture>,
    values: Vec<f32>,
    hanging: Vec<Hanging>,
    /// How opaque the parts that take turns are now.
    turned: Vec<Option<f32>>,
    opacity: f32,
    drawing: Drawing,
}

pub(crate) fn open(core: &Arc<Core>, file: &str, files: &Files) -> Result<Opened, ModelError> {
    let Some(content) = files.get(file) else {
        return Ok(Opened::Needs(vec![file.to_owned()]));
    };
    let settings: Settings = parse(file, content)?;
    let references = &settings.file_references;
    let named = motion_names(references);
    let expressions = references.expressions.iter().map(|one| &one.file);
    let others = [&references.physics, &references.pose];
    let all = [&references.moc].into_iter().chain(&references.textures);
    let all = all.chain(others.into_iter().flatten()).chain(expressions);
    let mut asked = Vec::new();
    for name in all.chain(named.iter().map(|(_, file)| file)) {
        let path = beside(file, name)?;
        if !files.contains_key(&path) && !asked.contains(&path) {
            asked.push(path);
        }
    }
    if !asked.is_empty() {
        return Ok(Opened::Needs(asked));
    }
    let read = |name: &String| {
        let path = beside(file, name)?;
        let content = files.get(&path).cloned();
        let content = content.ok_or_else(|| ModelError::Missing {
            file: path.clone(),
            reason: "nobody read it".to_owned(),
        })?;
        Ok::<_, ModelError>((path, content))
    };

    let moc = Moc::new(core, &read(&references.moc)?.1)?;
    let mut body = Body::new(&moc)?;
    let (names, ranges): (Vec<_>, Vec<_>) = body.parameters().into_iter().unzip();
    let place = |name: &str| names.iter().position(|one| one == name);
    let parts = body.parts();
    let part = |name: &str| parts.iter().position(|one| one == name);

    let mut about = About {
        parameters: names
            .iter()
            .zip(&ranges)
            .map(|(name, &[least, usual, most])| Parameter {
                name: name.clone(),
                least,
                usual,
                most,
            })
            .collect(),
        mouth: settings.group("LipSync"),
        blink: settings.group("EyeBlink"),
        ..About::default()
    };
    about.guess();
    let places =
        |names: &[String]| -> Vec<_> { names.iter().filter_map(|one| place(one)).collect() };
    let (mouth, blink) = (places(&about.mouth), places(&about.blink));

    let mut motions = HashMap::new();
    for (name, file) in &named {
        let (file, content) = read(file)?;
        let motion: Motion = parse(&file, &content)?;
        let mut moves = Vec::new();
        for curve in &motion.curves {
            let restricted = motion.meta.are_beziers_restricted;
            let broken = || ModelError::Broken(format!("{file}: the curve of {}", curve.id));
            let way = Curve::new(&curve.segments, restricted).ok_or_else(broken)?;
            let what: Vec<_> = match (&curve.target[..], &curve.id[..]) {
                ("Parameter", id) => place(id).map(Moves::Parameter).into_iter().collect(),
                ("PartOpacity", id) => part(id).map(Moves::Part).into_iter().collect(),
                ("Model", "Opacity") => vec![Moves::Opacity],
                ("Model", "EyeBlink") => blink.iter().copied().map(Moves::Parameter).collect(),
                ("Model", "LipSync") => mouth.iter().copied().map(Moves::Parameter).collect(),
                _ => Vec::new(),
            };
            // A parameter's own curve comes after that of all eyes.
            let first = curve.target == "Model";
            let what = what.into_iter().map(|what| (what, way.clone()));
            let at = if first { 0 } else { moves.len() };
            moves.splice(at..at, what);
        }
        about.motions.push(MotionInfo {
            name: name.clone(),
            seconds: motion.meta.duration,
        });
        motions.insert(name.clone(), moves);
    }
    let mut expressions = HashMap::new();
    for one in &references.expressions {
        let (file, content) = read(&one.file)?;
        let expression: Expression = parse(&file, &content)?;
        let changes = expression.parameters.iter();
        let changes = changes.filter_map(|one| Some((place(&one.id)?, one.value, one.blend)));
        about.expressions.push(one.name.clone());
        expressions.insert(one.name.clone(), changes.collect());
    }
    let mut swings = Vec::new();
    if let Some(physics) = &references.physics {
        let (file, content) = read(physics)?;
        swings = Swing::all(&parse::<Physics>(&file, &content)?, place);
    }
    let (mut turns, mut turning) = (Vec::new(), POSE);
    if let Some(pose) = &references.pose {
        let (file, content) = read(pose)?;
        let pose: Pose = parse(&file, &content)?;
        turning = pose.fade_in_time.unwrap_or(POSE).max(0.0);
        for group in &pose.groups {
            let group = group.iter().map(|one| {
                let linked = one.link.iter().filter_map(|name| part(name));
                part(&one.id).into_iter().chain(linked).collect::<Vec<_>>()
            });
            let group = group.filter(|parts| !parts.is_empty());
            turns.push(group.collect::<Vec<_>>());
        }
    }
    let mut textures = Vec::new();
    for name in &references.textures {
        textures.push(Texture::File {
            bytes: read(name)?.1.to_vec(),
            premultiplied: false,
        });
    }

    let opacities = body.part_opacities().to_vec();
    body.update();
    let (origin, unit) = body.canvas();
    let fronts = fronts(&body);
    let mut live = Live::new(
        Sheet {
            about,
            ranges,
            motions,
            expressions,
            swings,
            turns,
            turning,
            parts: opacities,
            fronts,
            origin,
            unit,
        },
        body,
        textures,
    );
    let bounds = live.bounds();
    if let Some(sheet) = Arc::get_mut(&mut live.sheet) {
        sheet.about.bounds = bounds;
    }
    Ok(Opened::Model(Box::new(live)))
}

/// Twice the area of a triangle: less than 0 where it goes the other way round.
fn area([a, b, c]: [[f32; 2]; 3]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn triangle(corners: &[[f32; 2]], indices: &[u16]) -> Option<[[f32; 2]; 3]> {
    let corner = |at: usize| corners.get(usize::from(*indices.get(at)?)).copied();
    Some([corner(0)?, corner(1)?, corner(2)?])
}

/// At rest everybody shows their front: what turns around later does not.
fn fronts(body: &Body) -> Vec<f32> {
    let looks = body.looks();
    let front = |(mesh, (look, ..)): (usize, &(Look<'_>, bool, i32))| {
        if look.flags & DOUBLE_SIDED != 0 {
            return 0.0;
        }
        let (corners, _) = body.corners(mesh);
        let triangles = body.indices(mesh).as_chunks::<3>().0.iter();
        let areas = triangles.filter_map(|indices| triangle(corners, indices));
        let whole: f32 = areas.map(area).sum();
        if whole == 0.0 { 0.0 } else { whole.signum() }
    };
    looks.iter().enumerate().map(front).collect()
}

/// `value` with as much of `to` as `weight` says.
fn toward(value: &mut f32, to: f32, weight: f32) {
    *value += (to - *value) * weight;
}

impl Live {
    fn new(sheet: Sheet, body: Body, textures: Vec<Texture>) -> Self {
        Self::of(Arc::new(sheet), body, textures)
    }

    fn of(sheet: Arc<Sheet>, body: Body, textures: Vec<Texture>) -> Self {
        let mut live = Self {
            values: Vec::new(),
            hanging: vec![Hanging::default(); sheet.swings.len()],
            turned: vec![None; sheet.parts.len()],
            opacity: 1.0,
            drawing: Drawing::default(),
            sheet,
            body,
            textures,
        };
        live.act(&Acting::default());
        live
    }

    /// Where what is to be seen lies.
    fn bounds(&self) -> Bounds {
        let looks = self.body.looks();
        let seen = looks.iter().enumerate();
        let seen = seen.filter(|(_, (look, seen, _))| *seen && look.opacity > 0.0);
        let corners = seen.flat_map(|(mesh, _)| self.body.corners(mesh).0);
        let corners = corners.map(|&corner| place(&self.sheet, corner));
        Bounds::around(corners).unwrap_or(Bounds {
            width: 1.0,
            height: 1.0,
            ..Bounds::default()
        })
    }

    /// Has the parameters and the parts be what it does and holds.
    fn play(&mut self, acting: &Acting<'_>) {
        let sheet = Arc::clone(&self.sheet);
        let values = &mut self.values;
        values.clear();
        values.extend(sheet.ranges.iter().map(|[_, usual, _]| *usual));
        let mut parts: Vec<Option<f32>> = vec![None; sheet.parts.len()];
        self.opacity = 1.0;
        for Playing {
            name,
            seconds,
            looped,
            weight,
        } in acting.motions
        {
            if let Some(moves) = sheet.motions.get(name) {
                let length = sheet.about.motion(name).unwrap_or_default();
                let time = match *looped && length > 0.0 {
                    true => seconds.rem_euclid(length),
                    false => seconds.min(length),
                };
                for (what, curve) in moves {
                    let value = curve.at(time);
                    match *what {
                        Moves::Parameter(at) => toward(&mut values[at], value, *weight),
                        Moves::Opacity => toward(&mut self.opacity, value, *weight),
                        Moves::Part(at) => {
                            let part = parts[at].get_or_insert(sheet.parts[at]);
                            toward(part, value, *weight);
                        }
                    }
                }
            } else if let Some(changes) = sheet.expressions.get(name) {
                for &(at, value, blend) in changes {
                    match blend {
                        Blend::Add => values[at] += value * weight,
                        Blend::Multiply => values[at] *= 1.0 + (value - 1.0) * weight,
                        Blend::Overwrite => toward(&mut values[at], value, *weight),
                    }
                }
            }
        }
        for setting in acting.settings {
            let mut parameters = sheet.about.parameters.iter();
            let at = parameters.position(|one| one.name == setting.parameter);
            if let Some(at) = at {
                toward(&mut values[at], setting.value, setting.weight);
            }
        }
        let within = |values: &mut [f32]| {
            for (value, [least, _, most]) in values.iter_mut().zip(&sheet.ranges) {
                *value = value.clamp(*least, most.max(*least));
            }
        };
        within(values);
        for (swing, hanging) in sheet.swings.iter().zip(&mut self.hanging) {
            swing.hang(hanging, values, &sheet.ranges, acting.passed);
        }
        self.take_turns(&mut parts, acting.passed);

        self.body.values().copy_from_slice(&self.values);
        for (at, part) in self.body.part_opacities().iter_mut().enumerate() {
            *part = parts[at].unwrap_or(sheet.parts[at]);
        }
        self.body.update();
    }

    /// Of the parts that take turns, shows the one a motion shows, or else the
    /// first.
    fn take_turns(&mut self, parts: &mut [Option<f32>], passed: Option<f32>) {
        let sheet = Arc::clone(&self.sheet);
        for turn in &sheet.turns {
            let shown = |one: &Vec<usize>| parts[one[0]].is_some_and(|opacity| opacity > 0.5);
            let shown = turn.iter().position(shown).unwrap_or_default();
            for (at, one) in turn.iter().enumerate() {
                let to = if at == shown { 1.0 } else { 0.0 };
                let step = passed.map(|passed| passed / sheet.turning.max(1e-3));
                let now = match (self.turned[one[0]], step) {
                    (Some(now), Some(step)) => now + (to - now).clamp(-step, step),
                    _ => to,
                };
                self.turned[one[0]] = Some(now);
                for &part in one {
                    parts[part] = Some(now);
                }
            }
        }
    }

    fn draw(&mut self) {
        let (body, sheet) = (&self.body, &self.sheet);
        let drawing = &mut self.drawing;
        drawing.vertices.clear();
        drawing.indices.clear();
        drawing.masks.clear();
        drawing.groups.clear();
        let looks = body.looks();

        let mut ranges = Vec::with_capacity(looks.len());
        for (mesh, &front) in sheet.fronts.iter().enumerate().take(looks.len()) {
            let (corners, uvs) = body.corners(mesh);
            let first = drawing.vertices.len() as u32;
            let vertices = corners.iter().zip(uvs).map(|(&corner, &[u, v])| Vertex {
                at: place(sheet, corner),
                uv: [u, 1.0 - v],
            });
            drawing.vertices.extend(vertices);
            let start = drawing.indices.len() as u32;
            for indices in body.indices(mesh).as_chunks::<3>().0 {
                let Some(corners) = triangle(corners, indices) else {
                    continue;
                };
                if front * area(corners) >= 0.0 {
                    let indices = indices.iter().map(|&index| first + u32::from(index));
                    drawing.indices.extend(indices);
                }
            }
            ranges.push(start..drawing.indices.len() as u32);
        }

        let mut paints = Paints {
            looks: &looks,
            ranges: &ranges,
            known: HashMap::new(),
            masks: &mut drawing.masks,
        };

        // What is drawn in which picture: `None` for the model's own.
        let offscreens = body.offscreens();
        let parents = body.part_parents();
        let holder = |part: i32| {
            let mut part = part;
            // As many steps as there are parts, should they go in a circle.
            for _ in 0..=parents.len() {
                let held = offscreens.iter().position(|one| one.parent == part);
                if part < 0 || held.is_some() {
                    return held.filter(|_| part >= 0);
                }
                let above = usize::try_from(part).ok().and_then(|at| parents.get(at));
                part = above.copied().unwrap_or(-1);
            }
            None
        };
        let above = |offscreen: usize| {
            let part = usize::try_from(offscreens[offscreen].parent).ok();
            let above = part.and_then(|part| parents.get(part));
            holder(above.copied().unwrap_or(-1))
        };
        let depth = |offscreen: usize| {
            let ways = std::iter::successors(Some(offscreen), |&at| above(at));
            ways.take(offscreens.len()).count()
        };
        let mut inner: Vec<_> = (0..offscreens.len()).collect();
        inner.sort_by_key(|&at| std::cmp::Reverse(depth(at)));
        let group = |held: Option<usize>| match held {
            Some(held) => inner.iter().position(|&at| at == held).unwrap_or_default(),
            None => inner.len(),
        };
        let mut steps: Vec<Vec<(i32, Step)>> = vec![Vec::new(); inner.len() + 1];
        for (mesh, (look, seen, texture)) in looks.iter().enumerate() {
            let texture = usize::try_from(*texture);
            let (Ok(texture), Some(range)) = (texture, ranges.get(mesh)) else {
                continue;
            };
            let held = holder(look.parent);
            // The whole is as opaque as a motion says, once.
            let opacity = if held.is_none() { self.opacity } else { 1.0 };
            if !seen || look.opacity * opacity <= 0.0 || range.is_empty() {
                continue;
            }
            let step = Step::Mesh(Mesh {
                indices: range.clone(),
                texture,
                paint: paints.of(look, opacity),
            });
            steps[group(held)].push((look.order, step));
        }
        for (at, look) in offscreens.iter().enumerate() {
            let held = above(at);
            let opacity = if held.is_none() { self.opacity } else { 1.0 };
            if look.opacity * opacity > 0.0 {
                let step = Step::Group {
                    group: group(Some(at)),
                    paint: paints.of(look, opacity),
                };
                steps[group(held)].push((look.order, step));
            }
        }
        for mut steps in steps {
            steps.sort_by_key(|(order, _)| *order);
            let steps = steps.into_iter().map(|(_, step)| step).collect();
            drawing.groups.push(Group { steps });
        }
    }
}

/// How the meshes are drawn, and the masks that takes.
struct Paints<'a> {
    looks: &'a [(Look<'a>, bool, i32)],
    ranges: &'a [Range<u32>],
    known: HashMap<(&'a [i32], bool), usize>,
    masks: &'a mut Vec<Mask>,
}

impl<'a> Paints<'a> {
    fn of(&mut self, look: &Look<'a>, opacity: f32) -> Paint {
        Paint {
            mixing: match look.flags {
                flags if flags & ADDS != 0 => Mixing::Add,
                flags if flags & MULTIPLIES != 0 => Mixing::Multiply,
                _ => Mixing::Normal,
            },
            opacity: look.opacity * opacity,
            tint: look.tint,
            screen: look.screen,
            mask: self.mask(look),
        }
    }

    fn mask(&mut self, look: &Look<'a>) -> Option<usize> {
        if look.masks.is_empty() {
            return None;
        }
        let inverted = look.flags & INVERTED != 0;
        if let Some(known) = self.known.get(&(look.masks, inverted)) {
            return Some(*known);
        }
        let shapes = look.masks.iter().filter_map(|&mesh| {
            let mesh = usize::try_from(mesh).ok()?;
            Some(Shape {
                indices: self.ranges.get(mesh)?.clone(),
                texture: usize::try_from(self.looks.get(mesh)?.2).ok(),
                threshold: None,
                shows: !inverted,
            })
        });
        let shapes = shapes.collect();
        self.masks.push(Mask {
            open: inverted,
            shapes,
        });
        self.known
            .insert((look.masks, inverted), self.masks.len() - 1);
        Some(self.masks.len() - 1)
    }
}

/// From the units of a model, which go up, to pixels, which go down.
fn place(sheet: &Sheet, [x, y]: [f32; 2]) -> [f32; 2] {
    let [left, top] = sheet.origin;
    [x * sheet.unit + left, top - y * sheet.unit]
}

impl Model for Live {
    fn about(&self) -> &About {
        &self.sheet.about
    }

    fn again(&self) -> Box<dyn Model> {
        let body = self.body.again();
        let body = body.expect("the library makes a second one as it made the first");
        Box::new(Self::of(Arc::clone(&self.sheet), body, Vec::new()))
    }

    fn take_textures(&mut self) -> Vec<Texture> {
        std::mem::take(&mut self.textures)
    }

    fn act(&mut self, acting: &Acting<'_>) {
        self.play(acting);
        self.draw();
    }

    fn drawing(&self) -> &Drawing {
        &self.drawing
    }
}

#[cfg(test)]
#[path = "stand_in.rs"]
mod stand_in;
