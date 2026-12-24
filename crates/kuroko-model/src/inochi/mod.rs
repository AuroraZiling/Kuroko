//! Models of [Inochi2D](https://inochi2d.com), as versions up to 0.8 save them.
//!
//! A puppet is a tree of nodes. Its parameters move, turn and bend them;
//! animations and what swings set the parameters. Some nodes are parts of
//! pictures, others bend what is under them, or put it together in a picture of
//! its own. What only lights up others (their emissive pictures and the maps of
//! their bumps) is not drawn.

mod bend;
mod file;
mod motion;
mod param;
mod place;
mod swing;

use std::{collections::HashMap, ops::Range, sync::Arc};

use crate::{
    About, Acting, Bounds, Drawing, Files, Group, Mask, Mesh, Mixing, Model, ModelError,
    MotionInfo, Opened, Paint, Parameter, Reader, Shape, Step, Texture, Vertex,
};
use bend::Net;
use file::{Puppet, Transform, World};
use motion::Motion;
use param::{Param, Target};
use place::Place;
use swing::{Map, State, Swing};

/// Reads the models of Inochi2D.
#[derive(Debug, Clone, Copy, Default)]
pub struct Inochi;

impl Reader for Inochi {
    fn name(&self) -> &'static str {
        "Inochi2D"
    }

    fn takes(&self, file: &str) -> bool {
        let file = file.to_lowercase();
        file.ends_with(".inp") || file.ends_with(".inx")
    }

    fn open(&self, file: &str, files: &Files) -> Result<Opened, ModelError> {
        let Some(bytes) = files.get(file) else {
            return Ok(Opened::Needs(vec![file.to_owned()]));
        };
        let (puppet, textures) = file::read(file, bytes)?;
        let puppet = Doll::new(puppet, textures);
        match puppet.body.about.bounds.width > 0.0 {
            true => Ok(Opened::Model(Box::new(puppet))),
            false => Err(ModelError::Broken(format!("`{file}` shows nothing"))),
        }
    }
}

/// What a node is, besides a place for others.
#[derive(Debug, Clone)]
enum Kind {
    Plain,
    /// It is drawn, or only a mask for others where it has no picture.
    Part(Option<usize>),
    /// What is in it is drawn together. The flag says whether what bends it
    /// bends what is in it, too.
    Composite(bool),
    /// It bends what is in it.
    Bender(Box<Bender>),
    /// It swings, and moves a parameter.
    Swing(Box<(Swing, usize)>),
}

#[derive(Debug, Clone)]
struct Bender {
    net: Net,
    /// Whether it bends what is already bent, rather than what is at rest.
    dynamic: bool,
    /// Whether it also moves nodes that have no mesh.
    moves: bool,
}

/// How a part or a composite is drawn.
#[derive(Debug, Clone)]
struct Look {
    mixing: Mixing,
    opacity: f32,
    tint: [f32; 3],
    screen: [f32; 3],
    threshold: f32,
    /// The parts that mask it, and whether each shows or hides.
    masks: Vec<(usize, bool)>,
}

#[derive(Debug, Clone)]
struct Node {
    kind: Kind,
    /// Those before it in the list are its parents' and older siblings.
    parent: Option<usize>,
    /// What bends it.
    bender: Option<usize>,
    shown: bool,
    depth: f32,
    transform: Transform,
    to_root: bool,
    look: Look,
    /// Its corners as they were made.
    corners: Vec<[f32; 2]>,
    /// What they turn around.
    origin: [f32; 2],
    /// Where they are among those of the drawing.
    first: usize,
    indices: Range<u32>,
}

/// What parameters have done to a node.
#[derive(Debug, Clone)]
struct Change {
    depth: f32,
    trans: [f32; 3],
    rot: [f32; 3],
    scale: [f32; 2],
    opacity: f32,
    tint: [f32; 3],
    screen: [f32; 3],
    threshold: f32,
    /// How far each corner is moved.
    bent: Vec<[f32; 2]>,
    gravity: f32,
    length: f32,
    frequency: f32,
    damping: [f32; 2],
    output: [f32; 2],
}

impl Change {
    fn none(corners: usize) -> Self {
        Self {
            depth: 0.0,
            trans: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0; 2],
            opacity: 1.0,
            tint: [1.0; 3],
            screen: [0.0; 3],
            threshold: 0.0,
            bent: vec![[0.0; 2]; corners],
            gravity: 1.0,
            length: 1.0,
            frequency: 1.0,
            damping: [1.0; 2],
            output: [1.0; 2],
        }
    }

    fn clear(&mut self) {
        let mut bent = std::mem::take(&mut self.bent);
        bent.fill([0.0; 2]);
        *self = Self {
            bent,
            ..Self::none(0)
        };
    }

    /// Takes what a parameter does to the node.
    fn take(&mut self, target: Target, by: f32) {
        match target {
            Target::Depth => self.depth += by,
            Target::Move(axis) => self.trans[axis] += by,
            Target::Turn(axis) => self.rot[axis] += by,
            Target::Stretch(axis) => self.scale[axis] *= by,
            Target::Bend => {}
            Target::Opacity => self.opacity *= by,
            Target::Tint(color) => self.tint[color] *= by,
            Target::Screen(color) => self.screen[color] += by,
            Target::Threshold => self.threshold += by,
            Target::Gravity => self.gravity *= by,
            Target::Length => self.length *= by,
            Target::Frequency => self.frequency *= by,
            Target::AngleDamping => self.damping[0] *= by,
            Target::LengthDamping => self.damping[1] *= by,
            Target::OutputScale(axis) => self.output[axis] *= by,
        }
    }
}

/// What of a puppet never changes.
#[derive(Debug)]
struct Body {
    about: About,
    nodes: Vec<Node>,
    params: Vec<Param>,
    /// The name of each axis of a parameter, and which it is.
    axes: HashMap<String, (usize, usize)>,
    motions: HashMap<String, Motion>,
    world: World,
    /// The nodes that swing.
    swings: Vec<usize>,
}

/// A puppet, and how it is now.
#[derive(Clone)]
struct Doll {
    body: Arc<Body>,
    textures: Vec<Texture>,
    states: Vec<State>,
    values: Vec<[f32; 2]>,
    changes: Vec<Change>,
    places: Vec<Place>,
    drawing: Drawing,
}

impl Doll {
    fn new(puppet: Puppet, textures: Vec<Texture>) -> Self {
        let mut ids = HashMap::new();
        number(&puppet.nodes, &mut ids);
        let places: HashMap<_, _> = puppet
            .param
            .iter()
            .enumerate()
            .map(|(at, param)| (param.uuid, at))
            .collect();
        let mut drawing = Drawing::default();
        let mut nodes = Vec::with_capacity(ids.len());
        let mut family = Family {
            ids: &ids,
            params: &places,
            pictures: textures.len(),
            drawing: &mut drawing,
            nodes: &mut nodes,
        };
        family.add(puppet.nodes, None, None, true);

        let params = puppet.param.into_iter();
        let params: Vec<_> = params.map(|param| Param::new(param, &ids)).collect();
        let animations = puppet.animations.into_iter();
        let motions: HashMap<_, _> = animations
            .map(|(name, animation)| (name, Motion::new(animation, &params)))
            .collect();
        let swings: Vec<_> = (0..nodes.len())
            .filter(|&at| matches!(nodes[at].kind, Kind::Swing(_)))
            .collect();

        let mut parameters = Vec::new();
        let mut axes = HashMap::new();
        for (at, param) in params.iter().enumerate() {
            let names = match param.two {
                true => vec![format!("{}.x", param.name), format!("{}.y", param.name)],
                false => vec![param.name.clone()],
            };
            for (axis, name) in names.into_iter().enumerate() {
                parameters.push(Parameter {
                    name: name.clone(),
                    least: param.least[axis],
                    usual: param.usual[axis],
                    most: param.most[axis],
                });
                axes.entry(name).or_insert((at, axis));
            }
            // Without an axis, it is the first.
            axes.entry(param.name.clone()).or_insert((at, 0));
        }
        let mut infos: Vec<_> = motions
            .iter()
            .map(|(name, motion)| MotionInfo {
                name: name.clone(),
                seconds: motion.seconds(),
            })
            .collect();
        infos.sort_by(|a, b| a.name.cmp(&b.name));

        let mut about = About {
            motions: infos,
            parameters,
            ..Default::default()
        };
        about.guess();
        let changes = nodes.iter().map(|node| Change::none(node.corners.len()));
        let mut doll = Self {
            textures,
            values: vec![[0.0; 2]; params.len()],
            changes: changes.collect(),
            places: vec![Place::HERE; nodes.len()],
            states: vec![State::default(); swings.len()],
            body: Arc::new(Body {
                about,
                nodes,
                params,
                axes,
                motions,
                world: puppet.physics,
                swings,
            }),
            drawing,
        };
        doll.act(&Acting::default());
        let bounds = doll.bounds();
        if let Some(body) = Arc::get_mut(&mut doll.body) {
            body.about.bounds = bounds;
        }
        doll
    }

    /// Where what is seen of it lies.
    fn bounds(&self) -> Bounds {
        let steps = self.drawing.groups.iter().flat_map(|group| &group.steps);
        let corners = steps.flat_map(|step| match step {
            Step::Mesh(mesh) if mesh.paint.opacity > 0.01 => {
                &self.drawing.indices[mesh.indices.start as usize..mesh.indices.end as usize]
            }
            _ => &[],
        });
        Bounds::around(corners.map(|&corner| self.drawing.vertices[corner as usize].at))
            .unwrap_or_default()
    }

    /// Does to the nodes what the parameter says.
    fn apply(&mut self, param: usize) {
        let value = self.values[param];
        let param = &self.body.params[param];
        let stand = param.stand(value);
        for binding in &param.bindings {
            let change = &mut self.changes[binding.node];
            match binding.target {
                Target::Bend => binding.bend(&stand, &mut change.bent),
                target => change.take(target, binding.by(&stand)),
            }
        }
    }

    /// Where a node is in its parent.
    fn local(&self, at: usize) -> Transform {
        let (rest, change) = (&self.body.nodes[at].transform, &self.changes[at]);
        let mut now = *rest;
        for axis in 0..3 {
            now.trans[axis] += change.trans[axis];
            now.rot[axis] += change.rot[axis];
        }
        for axis in 0..2 {
            now.scale[axis] *= change.scale[axis];
        }
        now
    }

    fn above(&self, at: usize) -> Place {
        let node = &self.body.nodes[at];
        let parent = if node.to_root {
            node.parent.map(|_| 0)
        } else {
            node.parent
        };
        parent.map_or(Place::HERE, |parent| self.places[parent])
    }

    /// Finds where all nodes are.
    fn put(&mut self) {
        for at in 0..self.body.nodes.len() {
            self.places[at] = self.above(at).then(&Place::new(&self.local(at)));
        }
    }

    /// The same, with what bends them.
    fn put_bent(&mut self) {
        for at in 0..self.body.nodes.len() {
            let above = self.above(at);
            let mut local = self.local(at);
            let bender = self.body.nodes[at].bender;
            if let Some(bender) = bender
                && self.body.nodes[at].corners.is_empty()
                && let [x, y, _] = local.trans
                && let Some([right, down]) = self.bent_by(bender, &above, [x, y])
            {
                local.trans[0] += right;
                local.trans[1] += down;
            }
            self.places[at] = above.then(&Place::new(&local));
            if let Some(bender) = bender
                && !self.body.nodes[at].corners.is_empty()
            {
                self.bend(at, bender);
            }
        }
    }

    /// How far a point that is in `place` is moved by what bends it, in there.
    fn bent_by(&self, bender: usize, place: &Place, point: [f32; 2]) -> Option<[f32; 2]> {
        let (there, back) = self.ways(bender, place)?;
        let Kind::Bender(mesh) = &self.body.nodes[bender].kind else {
            return None;
        };
        let now = self.corners_of(bender);
        let point = there.point(point);
        let moved = mesh.net.moved(&now, point)?;
        Some(back.way([moved[0] - point[0], moved[1] - point[1]]))
    }

    /// The way from a place to a node, and back.
    fn ways(&self, node: usize, place: &Place) -> Option<(Place, Place)> {
        let there = self.places[node].back()?.then(place);
        Some((there, there.back()?))
    }

    fn corners_of(&self, at: usize) -> Vec<[f32; 2]> {
        let corners = self.body.nodes[at].corners.iter();
        let bent = self.changes[at].bent.iter();
        corners
            .zip(bent)
            .map(|(corner, by)| [corner[0] + by[0], corner[1] + by[1]])
            .collect()
    }

    fn bend(&mut self, at: usize, bender: usize) {
        let Some((there, back)) = self.ways(bender, &self.places[at]) else {
            return;
        };
        let now = self.corners_of(bender);
        let Kind::Bender(mesh) = &self.body.nodes[bender].kind else {
            return;
        };
        let node = &self.body.nodes[at];
        for (corner, by) in node.corners.iter().zip(&mut self.changes[at].bent) {
            let [x, y] = [corner[0] - node.origin[0], corner[1] - node.origin[1]];
            let point = match mesh.dynamic {
                true => there.point([x + by[0], y + by[1]]),
                false => there.point([x, y]),
            };
            if let Some(moved) = mesh.net.moved(&now, point) {
                let way = back.way([moved[0] - point[0], moved[1] - point[1]]);
                by[0] += way[0];
                by[1] += way[1];
            }
        }
    }

    /// Lets what swings swing, and moves the parameters it says.
    fn swing(&mut self, passed: Option<f32>) {
        for nth in 0..self.body.swings.len() {
            let at = self.body.swings[nth];
            let Kind::Swing(swing) = &self.body.nodes[at].kind else {
                continue;
            };
            let (swing, param) = &**swing;
            let (param, change) = (*param, &self.changes[at]);
            let now = Swing {
                gravity: swing.gravity
                    * change.gravity
                    * self.body.world.gravity
                    * self.body.world.pixels_per_meter,
                length: swing.length * change.length,
                frequency: swing.frequency * change.frequency,
                angle_damping: swing.angle_damping * change.damping[0],
                length_damping: swing.length_damping * change.damping[1],
                output_scale: [0, 1].map(|axis| swing.output_scale[axis] * change.output[axis]),
                ..swing.clone()
            };
            let place = match now.local_only {
                true => Place::new(&self.local(at)),
                false => self.places[at],
            };
            self.values[param] = now.follow(&mut self.states[nth], &place, passed);
            // Where two move the same, the last one is right.
            let rest = &self.body.swings[nth + 1..];
            if rest.iter().any(|&at| self.swung(at) == Some(param)) {
                continue;
            }
            let more = !rest.is_empty();
            self.apply(param);
            // What hangs from something that swings swings with it.
            if more && self.body.params[param].places() {
                self.put();
            }
        }
    }

    /// The parameter that a node moves by swinging.
    fn swung(&self, at: usize) -> Option<usize> {
        match &self.body.nodes[at].kind {
            Kind::Swing(swing) => Some(swing.1),
            _ => None,
        }
    }

    /// Writes down what there is to draw.
    fn draw(&mut self) {
        for (at, node) in self.body.nodes.iter().enumerate() {
            if node.indices.is_empty() {
                continue;
            }
            let place = self.places[at];
            let vertices = &mut self.drawing.vertices[node.first..][..node.corners.len()];
            let bent = &self.changes[at].bent;
            for ((vertex, corner), by) in vertices.iter_mut().zip(&node.corners).zip(bent) {
                vertex.at = place.point([
                    corner[0] - node.origin[0] + by[0],
                    corner[1] - node.origin[1] + by[1],
                ]);
            }
        }
        // How deep each lies, together with all above it.
        let mut depths = vec![0.0; self.body.nodes.len()];
        for (at, node) in self.body.nodes.iter().enumerate() {
            let above = node.parent.map_or(0.0, |parent| depths[parent]);
            depths[at] = above + node.depth + self.changes[at].depth;
        }
        // Each composite has its own; the root has the last.
        let mut inside: Vec<Vec<usize>> = vec![Vec::new(); self.body.nodes.len()];
        let mut holder = vec![0; self.body.nodes.len()];
        for (at, node) in self.body.nodes.iter().enumerate() {
            if let Some(parent) = node.parent {
                holder[at] = match self.body.nodes[parent].kind {
                    Kind::Composite(_) => parent,
                    _ => holder[parent],
                };
            }
            let drawn = match node.kind {
                Kind::Part(picture) => picture.is_some() && !node.indices.is_empty(),
                Kind::Composite(_) => at > 0,
                _ => false,
            };
            if drawn && node.shown {
                inside[holder[at]].push(at);
            }
        }
        self.drawing.masks.clear();
        self.drawing.groups.clear();
        let mut groups = vec![0; self.body.nodes.len()];
        // What is in a composite comes after it in the list, so the last ones
        // are drawn first.
        for at in (0..self.body.nodes.len()).rev() {
            let holds = at == 0 || matches!(self.body.nodes[at].kind, Kind::Composite(_));
            if !holds {
                continue;
            }
            let mut parts = std::mem::take(&mut inside[at]);
            parts.sort_by(|&a, &b| depths[b].total_cmp(&depths[a]));
            let steps = parts.into_iter().filter_map(|part| {
                let paint = self.paint(part)?;
                Some(match self.body.nodes[part].kind {
                    Kind::Part(Some(texture)) => Step::Mesh(Mesh {
                        indices: self.body.nodes[part].indices.clone(),
                        texture,
                        paint,
                    }),
                    _ => Step::Group {
                        group: groups[part],
                        paint,
                    },
                })
            });
            let steps = steps.collect();
            groups[at] = self.drawing.groups.len();
            self.drawing.groups.push(Group { steps });
        }
    }

    /// How a node is drawn; not at all where nobody would see it.
    fn paint(&mut self, at: usize) -> Option<Paint> {
        let (look, change) = (&self.body.nodes[at].look, &self.changes[at]);
        let opacity = (look.opacity * change.opacity).clamp(0.0, 1.0);
        if opacity <= 0.001 {
            return None;
        }
        let mask = if look.masks.is_empty() {
            None
        } else {
            let threshold = (look.threshold + change.threshold).clamp(0.0, 1.0);
            let shapes = look.masks.iter().map(|&(source, shows)| Shape {
                indices: self.body.nodes[source].indices.clone(),
                texture: match self.body.nodes[source].kind {
                    Kind::Part(picture) => picture,
                    _ => None,
                },
                threshold: Some(threshold),
                shows,
            });
            let mask = Mask {
                open: look.masks.iter().all(|(_, shows)| !shows),
                shapes: shapes.collect(),
            };
            let masks = &mut self.drawing.masks;
            // Those side by side often have the same.
            let known = masks.iter().rposition(|known| *known == mask);
            Some(known.unwrap_or_else(|| {
                masks.push(mask);
                masks.len() - 1
            }))
        };
        Some(Paint {
            mixing: look.mixing,
            opacity,
            tint: [0, 1, 2].map(|color| (look.tint[color] * change.tint[color]).clamp(0.0, 1.0)),
            screen: [0, 1, 2]
                .map(|color| (look.screen[color] + change.screen[color]).clamp(0.0, 1.0)),
            mask,
        })
    }
}

impl Model for Doll {
    fn again(&self) -> Box<dyn Model> {
        let mut again = self.clone();
        again.textures.clear();
        again.states.fill(State::default());
        again.act(&Acting::default());
        Box::new(again)
    }

    fn about(&self) -> &About {
        &self.body.about
    }

    fn take_textures(&mut self) -> Vec<Texture> {
        std::mem::take(&mut self.textures)
    }

    fn act(&mut self, acting: &Acting<'_>) {
        for (value, param) in self.values.iter_mut().zip(&self.body.params) {
            *value = param.usual;
        }
        for playing in acting.motions {
            if let Some(motion) = self.body.motions.get(&playing.name) {
                let (seconds, looped) = (playing.seconds, playing.looped);
                motion.play(seconds, looped, playing.weight, &mut self.values);
            }
        }
        for setting in acting.settings {
            if let Some(&(param, axis)) = self.body.axes.get(&setting.parameter) {
                let value = &mut self.values[param][axis];
                *value += (setting.value - *value) * setting.weight;
            }
        }
        self.changes.iter_mut().for_each(Change::clear);
        for param in 0..self.body.params.len() {
            let swung = self
                .body
                .swings
                .iter()
                .any(|&at| self.swung(at) == Some(param));
            if !swung {
                self.apply(param);
            }
        }
        if !self.body.swings.is_empty() {
            self.put();
            self.swing(acting.passed);
        }
        self.put_bent();
        self.draw();
    }

    fn drawing(&self) -> &Drawing {
        &self.drawing
    }
}

/// Gives each node its place in the list, parents before their children.
fn number(node: &file::Node, ids: &mut HashMap<u64, usize>) {
    let mut open = vec![node];
    let mut at = 0;
    while let Some(node) = open.pop() {
        ids.entry(node.uuid).or_insert(at);
        at += 1;
        open.extend(node.children.iter().rev());
    }
}

/// What the nodes of a file are put into.
struct Family<'a> {
    ids: &'a HashMap<u64, usize>,
    params: &'a HashMap<u64, usize>,
    pictures: usize,
    drawing: &'a mut Drawing,
    nodes: &'a mut Vec<Node>,
}

impl Family<'_> {
    /// Adds a node with all in it. `shown` says whether what it is in is.
    fn add(
        &mut self,
        mut raw: file::Node,
        parent: Option<usize>,
        bender: Option<usize>,
        shown: bool,
    ) {
        let at = self.nodes.len();
        let shown = shown && raw.enabled;
        let children = std::mem::take(&mut raw.children);
        let picture = raw.picture().filter(|&picture| picture < self.pictures);
        let meshed = matches!(
            raw.kind.as_str(),
            "Part" | "Mask" | "MeshGroup" | "Drawable"
        );
        let corners: Vec<[f32; 2]> = match meshed {
            true => pairs(&raw.mesh.verts),
            false => Vec::new(),
        };
        let first = self.drawing.vertices.len();
        let mut indices = 0..0;
        if raw.kind == "Part" || raw.kind == "Mask" {
            let mut uvs = pairs(&raw.mesh.uvs).into_iter();
            self.drawing
                .vertices
                .extend(corners.iter().map(|&at| Vertex {
                    at,
                    uv: uvs.next().unwrap_or_default(),
                }));
            let start = self.drawing.indices.len() as u32;
            let triangles = raw.mesh.indices.as_chunks::<3>().0.iter();
            let sound =
                triangles.filter(|three| three.iter().all(|&at| (at as usize) < corners.len()));
            let moved = sound.flatten().map(|&at| at + first as u32);
            self.drawing.indices.extend(moved);
            indices = start..self.drawing.indices.len() as u32;
        }
        let kind = match raw.kind.as_str() {
            "Part" => Kind::Part(picture),
            "Mask" => Kind::Part(None),
            "Composite" => Kind::Composite(raw.propagate_meshgroup),
            "MeshGroup" => Kind::Bender(Box::new(Bender {
                net: Net::new(&corners, &raw.mesh.indices),
                dynamic: raw.dynamic_deformation,
                moves: raw.translate_children,
            })),
            "SimplePhysics" => match self.params.get(&raw.param) {
                Some(&param) => Kind::Swing(Box::new((swing(&raw), param))),
                None => Kind::Plain,
            },
            _ => Kind::Plain,
        };
        let hides = raw.mask_mode == "dodgemask";
        let by = raw.masked_by.iter().map(|&source| (source, !hides));
        let masks = raw.masks.iter();
        let masks = masks.map(|mask| (mask.source, mask.mode != "dodgemask"));
        let masks = masks.chain(by);
        let masks = masks.filter_map(|(source, shows)| Some((*self.ids.get(&source)?, shows)));
        // Those that only have a place are bent where it says so, and nothing
        // under them is.
        let moves = |nodes: &[Node], bender: usize| matches!(&nodes[bender].kind, Kind::Bender(mesh) if mesh.moves);
        let bent = bender.filter(|&bender| meshed || moves(self.nodes, bender));
        let below = match kind {
            Kind::Bender(_) => Some(at),
            Kind::Part(_) => bender,
            Kind::Composite(true) => bender,
            _ => None,
        };
        let node = Node {
            kind,
            parent,
            bender: bent,
            shown,
            depth: raw.zsort,
            transform: raw.transform,
            to_root: raw.lock_to_root,
            look: Look {
                mixing: mixing(&raw.blend_mode),
                opacity: raw.opacity,
                tint: raw.tint,
                screen: raw.screen_tint,
                threshold: raw.mask_threshold,
                masks: masks.collect(),
            },
            corners,
            origin: raw.mesh.origin,
            first,
            indices,
        };
        self.nodes.push(node);
        for child in children {
            self.add(child, Some(at), below, shown);
        }
    }
}

fn pairs(numbers: &[f32]) -> Vec<[f32; 2]> {
    numbers.as_chunks().0.to_vec()
}

fn swing(node: &file::Node) -> Swing {
    Swing {
        spring: node.model_type.contains("spring"),
        map: Map::named(&node.map_mode),
        gravity: node.gravity,
        length: node.length,
        frequency: node.frequency,
        angle_damping: node.angle_damping,
        length_damping: node.length_damping,
        output_scale: node.output_scale,
        local_only: node.local_only,
    }
}

fn mixing(name: &str) -> Mixing {
    match name {
        "multiply" => Mixing::Multiply,
        "screen" => Mixing::Screen,
        "lighten" => Mixing::Lighten,
        "colordodge" => Mixing::Dodge,
        "lineardodge" => Mixing::LinearDodge,
        "addglow" | "add (glow)" => Mixing::Add,
        "subtract" => Mixing::Subtract,
        "exclusion" => Mixing::Exclusion,
        "inverse" => Mixing::Inverse,
        "destinationin" => Mixing::Keep,
        "cliptolower" => Mixing::Clip,
        "slicefromlower" => Mixing::Cut,
        _ => Mixing::Normal,
    }
}
