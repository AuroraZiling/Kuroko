//! Draws a moment of the stage.
//!
//! First the characters who have layers are put together, each into a picture
//! of its own. Then come the backdrop, the characters, what bends the picture,
//! the weather and what colors it. A stage without effects is drawn straight
//! into the view.

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use kuroko_model::Readers;
use kuroko_project::{AssetKind, ModelKind, ModelState, Offset, Particles, PieceShape, Project};
use kuroko_vm::{Backdrop, Blend, CharacterSnapshot, StageSnapshot};
use nsh_core::{
    geometry::{Percentage, Points, Size},
    shader,
};
use nsh_gpu::{GpuWaker, wgpu};

use crate::{
    card::{Card, FIGURE_ASPECT, THING_ASPECT},
    figure::{Figure, MARGIN, Meshes},
    gpu::{BackdropParams, Draw, FilmParams, Gpu, ParticleParams, Program, Sources, SpriteParams},
    play::Look,
    scene::{Face, Passage, SPRITE_HEIGHT, Shot, SpriteShot, StageState},
    shelf::{Art, Shelf, Texture},
    strength::amount,
};

/// An effect this weak is not seen.
const FAINT: f32 = 0.004;
/// The largest side of a card: a figure seen through a long lens is not
/// written anew for every step.
const LARGEST_CARD: f32 = 2400.0;

/// What a game brings to its stage itself, by name.
#[derive(Debug, Clone, Default)]
pub struct StageExtras {
    /// The programs of its effects.
    pub effects: BTreeMap<String, String>,
    /// The programs of its transitions.
    pub transitions: BTreeMap<String, String>,
    /// What falls and floats, with the files of the pictures.
    pub particles: BTreeMap<String, Particles>,
}

impl StageExtras {
    /// What `project` brings, with the files as it names them.
    pub fn of(project: &Project) -> Self {
        Self {
            effects: project.effect_programs(),
            transitions: project.transitions().clone(),
            particles: project.particles(),
        }
    }
}

/// One moment of what moves by itself.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Moment {
    pub(crate) time: Duration,
    /// The view's pixels for a point.
    pub(crate) scale: f32,
}

/// Where the view shows what, in pixels.
#[derive(Debug, Clone, Copy)]
struct Lens {
    view: (f32, f32),
    /// The stage at rest.
    stage: (f32, f32),
    zoom: f32,
    pan: (f32, f32),
    shake: (f32, f32),
    /// How far the picture is turned, in radians, clockwise.
    roll: f32,
}

impl Lens {
    fn new(view: (u32, u32), shot: &Shot<'_>) -> Self {
        let stage = stage_size(view, shot.snapshot);
        let view = (view.0 as f32, view.1 as f32);
        // The camera leans to one side, and what it sees to the other.
        let roll = -shot.roll.to_radians();
        Self {
            view,
            stage,
            zoom: near_enough(shot.zoom.max(0.05), shot.pan, roll, view, stage),
            pan: shot.pan,
            shake: shot.shake,
            roll,
        }
    }

    /// The point the picture is turned about, as a part of the view.
    fn middle(&self) -> [f32; 2] {
        let shake = (self.shake.0 * self.stage.1, self.shake.1 * self.stage.1);
        [0.5 + shake.0 / self.view.0, 0.5 + shake.1 / self.view.1]
    }

    /// The cosine and the sine of what is turned by `angle` on the stage.
    fn turn(&self, angle: f32) -> [f32; 2] {
        let (sin, cos) = (self.roll + angle).sin_cos();
        [cos, sin]
    }

    /// Where a point of the view is once the camera has turned the picture.
    fn rolled(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let ([cos, sin], [mx, my]) = (self.turn(0.0), self.middle());
        let away = ((x - mx) * self.view.0, (y - my) * self.view.1);
        [
            mx + (away.0 * cos - away.1 * sin) / self.view.0,
            my + (away.0 * sin + away.1 * cos) / self.view.1,
        ]
    }

    /// A box given in pixels of the stage at rest, as a part of the view.
    fn place(&self, x: f32, y: f32, width: f32, height: f32) -> [f32; 4] {
        let (stage, view) = (self.stage, self.view);
        let left = (x - stage.0 / 2.0 - self.pan.0 * stage.0) * self.zoom;
        let top = (y - stage.1 / 2.0 - self.pan.1 * stage.1) * self.zoom;
        let shake = (self.shake.0 * stage.1, self.shake.1 * stage.1);
        [
            0.5 + (left + shake.0) / view.0,
            0.5 + (top + shake.1) / view.1,
            width * self.zoom / view.0,
            height * self.zoom / view.1,
        ]
    }
}

/// A program of the game's own, and where its parameters are.
type Own = (shader::Shader, [u32; 2]);

/// What a picture goes through on its way to the screen.
#[derive(Default)]
struct Way {
    /// Bends it, colors it.
    bend: Option<u32>,
    /// What is drawn over it in between.
    over: Vec<Draw>,
    grade: Option<u32>,
    own: Vec<Own>,
}

impl Way {
    fn is_none(&self) -> bool {
        self.bend.is_none() && self.grade.is_none() && self.own.is_empty()
    }
}

/// A picture that is still to be drawn.
enum Pending {
    Draws(Vec<Draw>),
    Effect(Own, Sources),
}

/// Someone who is under an effect of their own.
struct Alone {
    id: String,
    draw: Draw,
    way: Way,
}

pub(crate) struct Painter {
    gpu: Gpu,
    shelf: Shelf,
    models: Readers,
    /// What draws models, once there is one.
    meshes: Option<Meshes>,
    /// Those on stage who are models, by their ids.
    figures: HashMap<String, Figure>,
    /// What effects are drawn from, as large as the view, and what a transition
    /// of the game leaves, comes to and makes of it.
    rooms: [Option<Arc<Texture>>; 5],
    /// Those who are under effects of their own, as large as the view.
    alone: HashMap<String, Arc<Texture>>,
    /// The effects and the transitions the game brings itself, by name.
    effects: HashMap<String, shader::Shader>,
    transitions: HashMap<String, shader::Shader>,
    /// A browser has not said yet whether it takes all of them.
    unsure: bool,
    particles: BTreeMap<String, Particles>,
    /// When someone will look different, on the clock of the stage, and how
    /// long a file that moves shows the picture it does.
    until: Option<f64>,
    next: Option<f64>,
    /// What cards of backgrounds are headed with.
    pub(crate) background: String,
    pub(crate) ground: wgpu::Color,
    /// How large cards are drawn: the view's size last time.
    view: (u32, u32),
}

impl Painter {
    pub(crate) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        root: Option<PathBuf>,
        waker: GpuWaker,
        models: Readers,
    ) -> Self {
        let largest = device.limits().max_texture_dimension_2d;
        Self {
            gpu: Gpu::new(
                device,
                queue,
                #[cfg(target_arch = "wasm32")]
                waker.clone(),
            ),
            shelf: Shelf::new(root, largest, waker, models.clone()),
            models,
            meshes: None,
            figures: HashMap::new(),
            rooms: Default::default(),
            alone: HashMap::new(),
            effects: HashMap::new(),
            transitions: HashMap::new(),
            unsure: false,
            particles: BTreeMap::new(),
            until: None,
            next: None,
            background: "Background".to_owned(),
            ground: wgpu::Color::TRANSPARENT,
            view: (0, 0),
        }
    }

    /// Takes what the game brings itself. Without a program that works the
    /// stage is shown as it is.
    pub(crate) fn set_extras(&mut self, extras: &StageExtras) {
        let compiled = |programs: &BTreeMap<String, String>| {
            let programs = programs.iter().filter_map(|(name, program)| {
                let shader = shader::Shader::compile(program);
                let shader = shader.map_err(|error| log::error!("the shader `{name}`: {error}"));
                Some((name.clone(), shader.ok()?))
            });
            programs.collect()
        };
        self.effects = compiled(&extras.effects);
        self.transitions = compiled(&extras.transitions);
        self.particles.clone_from(&extras.particles);
    }

    /// The particles called `name`: those of the game, or those every game has.
    fn particles(&self, name: &str) -> Option<Particles> {
        let own = self.particles.get(name).cloned();
        own.or_else(|| Particles::preset(name))
    }

    /// Whether something in it moves by itself all the time.
    pub(crate) fn lives(&self, shot: &Shot<'_>) -> bool {
        let sprites = shot.sprites.iter().flat_map(|sprite| &sprite.effects);
        let mut effects = shot.effects.iter().chain(sprites);
        effects.any(|(name, _)| {
            let own = self.effects.get(*name);
            *name == "glitch"
                || own.is_some_and(|effect| effect.animated())
                || self.particles.contains_key(*name)
                || Particles::PRESETS.contains(name)
        })
    }

    /// When someone will look different, though nothing else happens.
    pub(crate) fn until(&self) -> Option<f64> {
        self.until
    }

    /// Gets ready for a picture of this size.
    pub(crate) fn begin(&mut self, view: (u32, u32), format: wgpu::TextureFormat) {
        self.gpu.warm_up(format);
        let Self {
            gpu,
            effects,
            transitions,
            ..
        } = self;
        self.unsure = false;
        for programs in [effects, transitions] {
            programs.retain(|_, program| {
                let taken = gpu.takes(program, format);
                self.unsure |= taken.is_none();
                taken != Some(false)
            });
        }
        self.view = view;
        self.shelf.turn();
        let Self { shelf, gpu, .. } = self;
        shelf.receive(|pixels| gpu.upload(pixels));
    }

    /// Asks for files the story will need.
    pub(crate) fn fetch(&mut self, files: &[String]) {
        for file in files {
            if !self.is_foreign(file) {
                let art = self.art(file);
                self.shelf.get(&art, (0, 0));
            }
        }
    }

    /// Whether a file is there, or never will be.
    pub(crate) fn settled(&self, file: &str) -> bool {
        self.is_foreign(file) || self.shelf.settled(&self.art(file))
    }

    /// Whether it is a model that nothing here opens.
    fn is_foreign(&self, file: &str) -> bool {
        !self.models.takes(file) && ModelKind::of(file).is_some()
    }

    fn art(&self, file: &str) -> Art {
        match self.models.takes(file) {
            true => Art::Model(file.to_owned()),
            false => Art::File(file.to_owned()),
        }
    }

    /// The width over the height of a model that is there.
    pub(crate) fn shape(&self, file: &str) -> Option<f32> {
        self.shelf.shape(&self.art(file))
    }

    /// The model of a character, where this can show it. The first call asks for
    /// its file.
    fn model<'a>(&mut self, character: &'a CharacterSnapshot) -> Option<&'a ModelState> {
        let model = character.model.as_ref()?;
        if !self.models.takes(&model.file) {
            return None;
        }
        let art = Art::Model(model.file.clone());
        self.shelf.get(&art, (0, 0));
        // One that cannot be read gives way to the pictures.
        let lost = self.shelf.settled(&art) && !self.shelf.has_model(&art);
        (!lost).then_some(model)
    }

    /// Asks for everything `state` shows, and says whether it is there.
    pub(crate) fn ready(&mut self, state: &StageState) -> bool {
        let mut arts = Vec::new();
        let snapshot = &state.snapshot;
        let stage = stage_size(self.view, snapshot);
        let backdrop = snapshot.backdrop.as_ref();
        arts.extend(backdrop.map(|backdrop| (self.backdrop_art(backdrop), self.view)));
        arts.extend(self.video_art(snapshot).map(|art| (art, self.view)));
        let mask = state.mask().map(|mask| Art::File(mask.to_owned()));
        arts.extend(mask.map(|art| (art, (0, 0))));
        for character in snapshot.sprites() {
            if let Some(model) = self.model(character) {
                arts.push((Art::Model(model.file.clone()), (0, 0)));
                continue;
            }
            let size = card_size(stage, character, snapshot.camera.zoom);
            if character.layers.is_empty() {
                arts.push((card(character), size));
            }
            let frames = character.frames.iter().flat_map(|frames| &frames.files);
            let steps = character.mouth.iter().chain(&character.blink);
            let files = character.layers.iter().chain(frames).chain(steps);
            arts.extend(files.map(|file| (Art::File(file.clone()), size)));
        }
        let effects = snapshot.effects.iter();
        let particles = effects.filter_map(|effect| self.particles.get(&effect.name));
        let pictures = particles.flat_map(|particles| &particles.pictures);
        arts.extend(pictures.map(|file| (Art::File(file.clone()), (0, 0))));
        for (art, size) in &arts {
            self.shelf.get(art, *size);
        }
        !self.unsure && arts.iter().all(|(art, _)| self.shelf.settled(art))
    }

    /// Waits for everything that was asked for.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn wait(&mut self, patience: Duration) {
        let Self { shelf, gpu, .. } = self;
        shelf.wait(patience, |pixels| gpu.upload(pixels));
    }

    /// Whether a model is on stage: it is never quite still.
    pub(crate) fn acting(&self) -> bool {
        !self.figures.is_empty()
    }

    /// Clears the view.
    pub(crate) fn clear(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: (&wgpu::TextureView, wgpu::TextureFormat),
    ) {
        self.gpu.pass(encoder, target, Some(self.ground), &[]);
    }

    /// Draws `shot` with what moves by itself as it is at `moment`.
    pub(crate) fn draw(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (target, format): (&wgpu::TextureView, wgpu::TextureFormat),
        shot: &Shot<'_>,
        moment: Moment,
    ) {
        let lens = Lens::new(self.view, shot);
        self.until = shot.until;
        self.next = None;
        self.cast(encoder, shot, &lens);
        // Putting layers together is work of its own, to be done before the
        // first parameters of this picture are noted.
        for sprite in &shot.sprites {
            if self.model(sprite.character).is_some() {
                continue;
            }
            let size = card_size(lens.stage, sprite.character, shot.snapshot.camera.zoom);
            for face in sprite.before.iter().chain([&sprite.face]) {
                self.face(face, size);
            }
        }

        let whole = self.gpu.note(&[0.0_f32, 0.0, 1.0, 1.0]);
        let crossing = self.crossing(shot, &lens, moment);
        let mut draws = Vec::new();
        match &crossing {
            Some(_) => draws.push(Draw {
                program: Program::Layer,
                params: whole,
                pictures: [Some(self.room(MADE, format)), None, None],
                instances: 1,
            }),
            // It plays beneath the view, and what it follows gives way to it.
            None if plays(shot.snapshot) && shot.passage.is_none() => {}
            None => draws.push(self.backdrop(shot, &lens)),
        }
        draws.extend(self.video_card(shot, &lens));
        let mut alone = Vec::new();
        let everyone = shot.sprites.iter().map(|sprite| &sprite.character.id);
        let everyone: Vec<_> = everyone.collect();
        self.alone.retain(|id, _| everyone.contains(&id));
        for sprite in &shot.sprites {
            let Some(draw) = self.sprite(sprite, shot, &lens) else {
                continue;
            };
            let way = self.way(&sprite.effects, moment, true);
            if way.is_none() {
                self.alone.remove(&sprite.character.id);
                draws.push(draw);
                continue;
            }
            let id = sprite.character.id.clone();
            draws.push(self.apart(&id, sprite.character.blend, format));
            alone.push(Alone {
                id,
                draw: Draw {
                    program: Program::Sprite(Blend::Normal),
                    ..draw
                },
                way,
            });
        }
        let mut way = self.way(&shot.effects, moment, false);
        way.over = self.weather(shot, &lens, moment.time);
        let ground = Some(self.ground);
        self.gpu.hand_over();

        if let Some((own, from, to)) = crossing {
            let (leaves, comes) = (self.room(LEAVES, format), self.room(COMES, format));
            self.gpu
                .pass(encoder, (&leaves.view, format), ground, &[from]);
            self.gpu.pass(encoder, (&comes.view, format), ground, &[to]);
            let sources = Sources {
                content: None,
                from: Some(leaves),
                to: Some(comes),
            };
            let made = self.room(MADE, format);
            let onto = (&made.view, format);
            self.gpu.effect(encoder, onto, &own.0, own.1, &sources);
        } else {
            // They are as large as the view, and seldom needed.
            self.rooms[LEAVES..].fill(None);
        }
        let clear = Some(wgpu::Color::TRANSPARENT);
        for Alone { id, draw, way } in alone {
            let Some(picture) = self.alone.get(&id).cloned() else {
                continue;
            };
            let onto = (&picture.view, format);
            self.go(encoder, onto, vec![draw], way, clear);
        }
        self.go(encoder, (target, format), draws, way, ground);
        let next = self.next.map(|left| moment.time.as_secs_f64() + left);
        self.until = [self.until, next].into_iter().flatten().reduce(f64::min);
    }

    /// Draws into `target` what `way` makes of `draws`.
    fn go(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (target, format): (&wgpu::TextureView, wgpu::TextureFormat),
        draws: Vec<Draw>,
        way: Way,
        ground: Option<wgpu::Color>,
    ) {
        let mut pending = Pending::Draws(draws);
        // What is drawn reads the latest room alone, so two are enough.
        let mut next = 0;
        let mut develop = |painter: &mut Self, encoder: &mut _, pending: Pending| {
            let room = painter.room(next % 2, format);
            next += 1;
            painter.paint(encoder, (&room.view, format), pending, ground);
            room
        };
        let filmed = |program, params, room| {
            Pending::Draws(vec![Draw {
                program,
                params,
                pictures: [Some(room), None, None],
                instances: 1,
            }])
        };
        if let Some(params) = way.bend {
            let room = develop(self, encoder, pending);
            pending = filmed(Program::Bend, params, room);
        }
        if let Pending::Draws(draws) = &mut pending {
            draws.extend(way.over);
        }
        if let Some(params) = way.grade {
            let room = develop(self, encoder, pending);
            pending = filmed(Program::Grade, params, room);
        }
        for own in way.own {
            let sources = Sources {
                content: Some(develop(self, encoder, pending)),
                ..Default::default()
            };
            pending = Pending::Effect(own, sources);
        }
        self.paint(encoder, (target, format), pending, ground);
    }

    fn paint(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        onto: (&wgpu::TextureView, wgpu::TextureFormat),
        pending: Pending,
        ground: Option<wgpu::Color>,
    ) {
        match pending {
            Pending::Draws(draws) => self.gpu.pass(encoder, onto, ground, &draws),
            Pending::Effect((shader, params), sources) => {
                self.gpu.effect(encoder, onto, &shader, params, &sources);
            }
        }
    }

    /// What the effects on the stage do, or those on one who is `alone`.
    fn way(&mut self, effects: &[(&str, f32)], moment: Moment, alone: bool) -> Way {
        let film = |name: &str| amount(effects, name);
        let (blur, glitch) = (film("blur"), film("glitch"));
        let (sepia, flash) = (film("sepia"), film("flash"));
        let vignette = if alone { 0.0 } else { film("vignette") };
        let bends = blur.max(glitch) > FAINT;
        let colors = sepia.max(vignette).max(flash) > FAINT;
        let film = (bends || colors).then(|| {
            self.gpu.note(&FilmParams {
                sepia,
                blur,
                vignette,
                flash,
                glitch,
                time: moment.time.as_secs_f32(),
                size: [self.view.0 as f32, self.view.1 as f32],
                alone: if alone { 1.0 } else { 0.0 },
                rest: [0.0; 3],
            })
        });
        let mut own = Vec::new();
        for (name, amount) in effects {
            let seen = *amount > FAINT && !self.unsure;
            if let Some(effect) = self.effects.get(*name).filter(|_| seen) {
                let effect = effect.clone();
                own.push(self.own(effect, moment, 0.0, *amount));
            }
        }
        Way {
            bend: film.filter(|_| bends),
            over: Vec::new(),
            grade: film.filter(|_| colors),
            own,
        }
    }

    /// Notes the parameters of a program of the game's own.
    fn own(&mut self, shader: shader::Shader, moment: Moment, progress: f32, amount: f32) -> Own {
        let points = |pixels: u32| Points(pixels as f32 / moment.scale);
        let size = Size::new(points(self.view.0), points(self.view.1));
        let (time, scale) = (moment.time.as_secs_f32(), moment.scale);
        let nsh = shader::builtins(size, time, scale, Percentage(progress), Points(0.0));
        let params = [self.gpu.note(&nsh), self.gpu.note(&[amount, 0.0, 0.0, 0.0])];
        (shader, params)
    }

    /// A transition of the game's own that is on its way, with what it leaves
    /// and what it comes to.
    fn crossing(
        &mut self,
        shot: &Shot<'_>,
        lens: &Lens,
        moment: Moment,
    ) -> Option<(Own, Draw, Draw)> {
        let crossing = shot.passage.as_ref()?;
        let Passage::Own(name) = crossing.passage else {
            return None;
        };
        let program = self.transitions.get(name).filter(|_| !self.unsure)?.clone();
        let own = self.own(program, moment, crossing.progress, 1.0);
        let to = shot.snapshot.backdrop.as_ref();
        let to = to.filter(|_| !plays(shot.snapshot));
        let mut settled = |backdrop| {
            let picture = self.backdrop_picture(backdrop, shot.age);
            self.backdrop_draw(lens, [None, picture, None], 1.0, 0)
        };
        Some((own, settled(shot.before), settled(to)))
    }

    /// The picture of someone under effects of their own, as it lies on the
    /// stage.
    fn apart(&mut self, id: &str, blend: Blend, format: wgpu::TextureFormat) -> Draw {
        let (width, height) = self.view;
        let fits = |picture: &&Arc<Texture>| (picture.width, picture.height) == (width, height);
        let picture = match self.alone.get(id).filter(fits) {
            Some(picture) => Arc::clone(picture),
            None => {
                let picture = Arc::new(self.gpu.canvas(width, height, format));
                self.alone.insert(id.to_owned(), Arc::clone(&picture));
                picture
            }
        };
        let params = self.gpu.note(&SpriteParams {
            place: [0.0, 0.0, 1.0, 1.0],
            from_fit: [1.0, 1.0, 0.0, 0.0],
            to_fit: [1.0, 1.0, 0.0, 0.0],
            light: [1.0; 4],
            pivot: [0.5; 2],
            turn: [1.0, 0.0],
            view: [width as f32, height as f32],
            mix: 1.0,
            flip: 0.0,
        });
        Draw {
            program: Program::Sprite(blend),
            params,
            pictures: [None, Some(picture), None],
            instances: 1,
        }
    }

    fn room(&mut self, i: usize, format: wgpu::TextureFormat) -> Arc<Texture> {
        let (width, height) = self.view;
        let fits = |room: &&Arc<Texture>| (room.width, room.height) == (width, height);
        if let Some(room) = self.rooms[i].as_ref().filter(fits) {
            return Arc::clone(room);
        }
        let room = Arc::new(self.gpu.canvas(width, height, format));
        self.rooms[i] = Some(Arc::clone(&room));
        room
    }

    fn backdrop_art(&self, backdrop: &Backdrop) -> Art {
        match &backdrop.path {
            Some(path) => Art::File(path.clone()),
            None => Art::Card(Card::Place {
                kind: match backdrop.kind {
                    AssetKind::Cg => "CG".to_owned(),
                    _ => self.background.clone(),
                },
                key: backdrop.key.clone(),
                description: backdrop.description.clone(),
            }),
        }
    }

    /// The card of a video without a file. One with a file is drawn by the
    /// interface, which can play it.
    fn video_art(&self, snapshot: &StageSnapshot) -> Option<Art> {
        let video = snapshot.video.as_ref().filter(|v| v.path.is_none())?;
        Some(Art::Card(Card::Place {
            kind: self.background.clone(),
            key: video.key.clone(),
            description: None,
        }))
    }

    fn backdrop_picture(&mut self, backdrop: Option<&Backdrop>, age: f64) -> Option<Arc<Texture>> {
        let art = self.backdrop_art(backdrop?);
        self.shelf.get(&art, self.view)?;
        self.seen(&art, age).1
    }

    /// Which picture of a file is seen, and which one that is.
    fn seen(&mut self, art: &Art, age: f64) -> (usize, Option<Arc<Texture>>) {
        let (i, passed) = self.shelf.moment(art, age);
        if let Some(left) = passed.map(|end| end - age) {
            self.next = Some(self.next.map_or(left, |next| next.min(left)));
        }
        (i, self.shelf.picture(art, i))
    }

    /// The backdrop fills the view, also where the view is larger than the
    /// stage.
    fn backdrop(&mut self, shot: &Shot<'_>, lens: &Lens) -> Draw {
        let from = self.backdrop_picture(shot.before, shot.age);
        let to = shot.snapshot.backdrop.as_ref();
        let to = to.filter(|_| !plays(shot.snapshot));
        let to = self.backdrop_picture(to, shot.age);
        let crossing = shot.passage.as_ref();
        let mask = crossing.and_then(|crossing| crossing.mask);
        let mask = mask.and_then(|mask| self.shelf.get(&Art::File(mask.to_owned()), (0, 0)));
        let passage = match crossing.map(|crossing| crossing.passage) {
            Some(Passage::Rule) if mask.is_none() => &Passage::Dissolve,
            passage => passage.unwrap_or(&Passage::Dissolve),
        };
        let progress = crossing.map_or(1.0, |crossing| crossing.progress);
        self.backdrop_draw(lens, [from, to, mask], progress, passage.number())
    }

    fn backdrop_draw(
        &mut self,
        lens: &Lens,
        pictures: [Option<Arc<Texture>>; 3],
        progress: f32,
        passage: u32,
    ) -> Draw {
        let shape = lens.view.0 / lens.view.1;
        let fit = |picture: &Option<Arc<Texture>>| {
            covering(shape, picture.as_ref().map_or(shape, |p| p.aspect()))
        };
        let [from, to, mask] = &pictures;
        let params = self.gpu.note(&BackdropParams {
            place: whole_view(lens),
            from_fit: fit(from),
            to_fit: fit(to),
            mask_fit: fit(mask),
            progress,
            passage,
            view: lens.view.into(),
            pivot: lens.middle(),
            turn: lens.turn(0.0),
        });
        Draw {
            program: Program::Backdrop,
            params,
            pictures,
            instances: 1,
        }
    }

    fn video_card(&mut self, shot: &Shot<'_>, lens: &Lens) -> Option<Draw> {
        let art = self.video_art(shot.snapshot)?;
        let card = self.shelf.get(&art, self.view)?;
        let params = self.gpu.note(&SpriteParams {
            place: whole_view(lens),
            from_fit: [1.0, 1.0, 0.0, 0.0],
            to_fit: [1.0, 1.0, 0.0, 0.0],
            light: [1.0; 4],
            pivot: lens.middle(),
            turn: lens.turn(0.0),
            view: lens.view.into(),
            mix: 1.0,
            flip: 0.0,
        });
        Some(Draw {
            program: Program::Sprite(Blend::Normal),
            params,
            pictures: [None, Some(card), None],
            instances: 1,
        })
    }

    /// The picture of a face.
    fn face(&mut self, face: &Face<'_>, size: (u32, u32)) -> Option<Arc<Texture>> {
        let files = files(face.character, face.look);
        if files.is_empty() {
            return self.shelf.get(&card(face.character), size);
        }
        let (files, offsets): (Vec<_>, Vec<_>) = files.into_iter().unzip();
        let files: Vec<_> = files.into_iter().map(Art::File).collect();
        for file in &files {
            self.shelf.get(file, size);
        }
        // Half a face is worse than the last one for a moment longer, and a
        // mouth on its way is not worth a face.
        if !files.iter().all(|file| self.shelf.settled(file)) {
            let plain = Look::default();
            return (face.look != plain)
                .then(|| {
                    self.face(
                        &Face {
                            look: plain,
                            ..*face
                        },
                        size,
                    )
                })
                .flatten();
        }
        let seen: Vec<_> = files.iter().map(|file| self.seen(file, face.age)).collect();
        if let [(_, only)] = seen.as_slice() {
            return only.clone();
        }
        let named = files.into_iter().zip(&offsets).zip(&seen);
        let named = named.filter_map(|((file, offset), (i, _))| {
            let Art::File(file) = file else { return None };
            Some((file, *i, *offset))
        });
        let art = Art::Stack(named.collect());
        if let Some(known) = self.shelf.get(&art, size) {
            return Some(known);
        }
        let pictures: Vec<_> = seen
            .into_iter()
            .zip(offsets)
            .filter_map(|((_, picture), offset)| Some((picture?, offset)))
            .collect();
        let stack = self.gpu.stack(&pictures)?;
        Some(self.shelf.put(art, stack))
    }

    fn sprite(&mut self, sprite: &SpriteShot<'_>, shot: &Shot<'_>, lens: &Lens) -> Option<Draw> {
        if sprite.opacity <= 0.0 {
            return None;
        }
        let character = sprite.character;
        let size = card_size(lens.stage, character, shot.snapshot.camera.zoom);
        let figure = self.figures.get(&character.id);
        let aspect = figure.map(Figure::aspect);
        let acted = figure.and_then(Figure::picture);
        let (from, to, mix) = match acted {
            Some(picture) => (None, Some(picture), 1.0),
            // It is on its way: nobody stands in for it.
            None if self.model(character).is_some() => return None,
            None => {
                let to = self.face(&sprite.face, size);
                let from = sprite.before.as_ref();
                let from = from.and_then(|before| self.face(before, size));
                match (from, to) {
                    // What is on its way does not make them vanish.
                    (from, None) => (None, from, 1.0),
                    (None, to) => (None, to, 1.0),
                    (from, to) => (from, to, sprite.mix),
                }
            }
        };
        let to = to?;
        let height = lens.stage.1 * SPRITE_HEIGHT as f32 * sprite.scale;
        let wide = |picture: &Texture| height * aspect.unwrap_or(picture.aspect());
        let (from_width, to_width) = (from.as_deref().map_or(0.0, wide), wide(&to));
        let width = from_width.max(to_width);
        let anchor = (character.anchor_x as f32, character.anchor_y as f32);
        let x = sprite.x * lens.stage.0 + sprite.slide.0 * lens.stage.1;
        let y = sprite.y * lens.stage.1 + sprite.slide.1 * lens.stage.1;
        // A narrower face stands in the wider one's box by the same anchor.
        let fit = |own: f32| match own > 0.0 {
            true => [width / own, 1.0, -anchor.0 * (width - own) / own, 0.0],
            false => [1.0, 1.0, 0.0, 0.0],
        };
        let [red, green, blue] = sprite.light;
        // Turned about their feet, which the camera turns about the middle.
        let [left, top, ..] = lens.place(x, y, 0.0, 0.0);
        let pivot = lens.rolled([left, top]);
        // A model has room around it, to reach out of its place.
        let around = if aspect.is_some() {
            MARGIN * height
        } else {
            0.0
        };
        let mut place = lens.place(
            x - anchor.0 * width - around,
            y - anchor.1 * height - around,
            width + around * 2.0,
            height + around * 2.0,
        );
        place[0] += pivot[0] - left;
        place[1] += pivot[1] - top;
        let params = self.gpu.note(&SpriteParams {
            place,
            from_fit: fit(from_width),
            to_fit: fit(to_width),
            light: [red, green, blue, sprite.opacity],
            pivot,
            turn: lens.turn(sprite.rotate.to_radians()),
            view: lens.view.into(),
            mix,
            flip: if character.flip { 1.0 } else { 0.0 },
        });
        Some(Draw {
            program: Program::Sprite(character.blend),
            params,
            pictures: [from, Some(to), None],
            instances: 1,
        })
    }

    /// Draws the models among the characters into pictures of their own.
    fn cast(&mut self, encoder: &mut wgpu::CommandEncoder, shot: &Shot<'_>, lens: &Lens) {
        let mut last = std::mem::take(&mut self.figures);
        for sprite in &shot.sprites {
            let Some(state) = self.model(sprite.character) else {
                continue;
            };
            let id = &sprite.character.id;
            let known = last.remove(id).filter(|figure| figure.file() == state.file);
            let figure = known.or_else(|| {
                let model = self.shelf.model(&state.file)?;
                Some(Figure::new(&self.gpu, id, &state.file, model))
            });
            // It is on its way.
            let Some(mut figure) = figure else { continue };
            let gpu = &self.gpu;
            let meshes = self.meshes.get_or_insert_with(|| Meshes::new(&gpu.device));
            let height = lens.stage.1 * SPRITE_HEIGHT as f32 * sprite.scale * lens.zoom;
            if sprite.opacity > 0.0 {
                figure.draw(gpu, meshes, encoder, state, &sprite.acting, height);
            }
            self.figures.insert(id.clone(), figure);
        }
    }

    fn weather(&mut self, shot: &Shot<'_>, lens: &Lens, time: Duration) -> Vec<Draw> {
        let mut draws = Vec::new();
        for (name, amount) in &shot.effects {
            let amount = amount.clamp(0.0, 1.0);
            let Some(particles) = self.particles(name).filter(|_| amount > FAINT) else {
                continue;
            };
            let pictures = particles.pictures.iter().take(3);
            let pictures: Vec<_> = pictures
                .filter_map(|file| self.shelf.get(&Art::File(file.clone()), (0, 0)))
                .collect();
            if pictures.is_empty() && !particles.pictures.is_empty() {
                // They are on their way.
                continue;
            }
            if particles.shape == PieceShape::Streak && pictures.is_empty() {
                // Wet air is darker.
                let params = self.gpu.note(&[0.0_f32, 0.0, 0.0, 0.14 * amount]);
                draws.push(Draw {
                    program: Program::Veil,
                    params,
                    pictures: [None, None, None],
                    instances: 1,
                });
            }
            let (view, stage) = (lens.view, lens.stage);
            let pieces = particles.amount as f32 * amount;
            let pair = |(a, b): (f64, f64)| [a as f32, b as f32];
            let color = |tint, opacity: f64| {
                let [red, green, blue] = crate::play::color(tint).map(|part| part as f32);
                [red, green, blue, opacity as f32]
            };
            let flag = |on: bool| if on { 1.0 } else { 0.0 };
            let shape = |i: usize| pictures.get(i).map_or(1.0, |picture| picture.aspect());
            let (farthest, beside) = particles.opacity;
            let params = self.gpu.note(&ParticleParams {
                zoom: lens.zoom,
                time: time.as_secs_f32(),
                pan: lens.pan.into(),
                stage: [stage.0 / view.0, stage.1 / view.1],
                shake: [
                    lens.shake.0 * stage.1 / view.0,
                    lens.shake.1 * stage.1 / view.1,
                ],
                aspect: stage.0 / stage.1,
                pieces,
                sway: particles.sway as f32,
                sway_rate: std::f32::consts::TAU * 1000.0 / particles.sway_ms.max(1) as f32,
                drift: pair(particles.drift),
                speed: pair(particles.speed),
                size: pair(particles.size),
                depth: pair(particles.depth),
                one: color(particles.colors.0, beside),
                other: color(particles.colors.1, farthest),
                spin: (particles.spin as f32).to_radians(),
                tumble: flag(particles.tumble),
                glint: particles.glint as f32,
                glow: flag(particles.glow),
                shapes: [shape(0), shape(1), shape(2)],
                pictures: pictures.len() as u32,
                look: match particles.shape {
                    PieceShape::Streak => 0,
                    PieceShape::Flake => 1,
                    PieceShape::Petal => 2,
                    PieceShape::Mote => 3,
                },
                roll: lens.roll,
                rest: [0; 2],
            });
            let mut pictures = pictures.into_iter();
            draws.push(Draw {
                program: Program::Particles,
                params,
                pictures: [pictures.next(), pictures.next(), pictures.next()],
                instances: pieces.ceil() as u32,
            });
        }
        draws
    }
}

/// The number of the room for what a transition of the game leaves, for what
/// it comes to, and for what it makes of both.
const LEAVES: usize = 2;
const COMES: usize = 3;
const MADE: usize = 4;

/// Whether a video plays beneath the view: then there is no backdrop.
fn plays(snapshot: &StageSnapshot) -> bool {
    let video = snapshot.video.as_ref();
    video.is_some_and(|video| video.path.is_some())
}

/// The files a character is drawn from, from the bottom up, and where each lies
/// on the lowest; none for one who has no picture.
fn files(character: &CharacterSnapshot, look: Look) -> Vec<(String, Offset)> {
    let offsets = character.offsets.iter().copied();
    let offsets = offsets.chain(std::iter::repeat(None));
    let mut files: Vec<_> = character.layers.iter().cloned().zip(offsets).collect();
    let frames = character.frames.as_ref();
    if let Some(frame) = frames.and_then(|frames| frames.files.get(look.frame))
        && let Some((base, _)) = files.first_mut()
    {
        base.clone_from(frame);
    }
    if !files.is_empty() {
        let blink = look.blink.and_then(|i| character.blink.get(i));
        let mouth = look.mouth.and_then(|i| character.mouth.get(i));
        files.extend(
            blink
                .into_iter()
                .chain(mouth)
                .map(|file| (file.clone(), None)),
        );
    }
    files
}

/// What stands in for one who has no picture.
fn card(character: &CharacterSnapshot) -> Art {
    Art::Card(match character.prop {
        true => Card::Thing {
            key: character.name.clone(),
            note: character.placeholder.clone(),
        },
        false => Card::Figure {
            name: character.name.clone(),
            color: character.color.clone(),
            expression: character.look(),
            note: character.placeholder.clone(),
        },
    })
}

/// The largest box of the stage's shape in the view, in pixels.
fn stage_size(view: (u32, u32), snapshot: &StageSnapshot) -> (f32, f32) {
    let shape = snapshot.width.max(1) as f32 / snapshot.height.max(1) as f32;
    let width = (view.0 as f32).min(view.1 as f32 * shape);
    (width.max(1.0), (width / shape).max(1.0))
}

/// How large the card of a character or a prop is drawn, so that its words are sharp once it
/// stands still.
fn card_size(stage: (f32, f32), character: &CharacterSnapshot, zoom: f64) -> (u32, u32) {
    let height = stage.1 * (SPRITE_HEIGHT * character.scale * zoom) as f32;
    let height = height.clamp(1.0, LARGEST_CARD);
    let aspect = match character.prop {
        true => THING_ASPECT,
        false => FIGURE_ASPECT,
    };
    let width = height * aspect;
    (width.round().max(1.0) as u32, height.round() as u32)
}

/// How near a camera goes that is turned by `roll`: `zoom`, or as near as it
/// takes for the backdrop to fill the corners of the view. What it sees was
/// never outside of what it would see upright.
/// `packages/kuroko-player-ui/src/stage/lens.ts` has the same for views.
fn near_enough(zoom: f32, pan: (f32, f32), roll: f32, view: (f32, f32), stage: (f32, f32)) -> f32 {
    let (sin, cos) = (roll.sin().abs(), roll.cos().abs());
    // How much wider and higher than the view a box is that holds it turned.
    let wide = cos + sin * view.1 / view.0;
    let high = cos + sin * view.0 / view.1;
    // How much of the backdrop is left around the place the camera looks at.
    let left = |pan: f32, stage: f32, view: f32| (1.0 - 2.0 * pan.abs() * stage / view).max(1e-3);
    let filled = (wide / left(pan.0, stage.0, view.0)).max(high / left(pan.1, stage.1, view.1));
    zoom.max(filled.min(zoom * wide.max(high)))
}

fn whole_view(lens: &Lens) -> [f32; 4] {
    let ((width, height), stage) = (lens.view, lens.stage);
    let (left, top) = ((stage.0 - width) / 2.0, (stage.1 - height) / 2.0);
    lens.place(left, top, width, height)
}

/// How a picture of `shape` covers a box of the shape `over`: scale and offset
/// from the box's uv to the picture's.
fn covering(over: f32, shape: f32) -> [f32; 4] {
    let (x, y) = ((over / shape).min(1.0), (shape / over).min(1.0));
    [x, y, (1.0 - x) / 2.0, (1.0 - y) / 2.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_cover_and_keep_their_shape() {
        assert_eq!(covering(2.0, 2.0), [1.0, 1.0, 0.0, 0.0]);
        // A square over a wide box loses above and below.
        assert_eq!(covering(2.0, 1.0), [1.0, 0.5, 0.0, 0.25]);
        assert_eq!(covering(1.0, 2.0), [0.5, 1.0, 0.25, 0.0]);
    }

    #[test]
    fn the_lens_holds_the_middle() {
        let lens = Lens {
            view: (1600.0, 900.0),
            stage: (1600.0, 900.0),
            zoom: 2.0,
            pan: (0.25, 0.0),
            shake: (0.0, 0.0),
            roll: 0.0,
        };
        // The place the camera looks at is in the middle of the view.
        let place = lens.place(1200.0, 450.0, 160.0, 90.0);
        assert_eq!(place, [0.5, 0.5, 0.2, 0.2]);
    }

    #[test]
    fn a_turned_camera_goes_as_near_as_it_must() {
        let size = (1600.0, 900.0);
        let near =
            |zoom, pan, degrees: f32| near_enough(zoom, pan, degrees.to_radians(), size, size);
        assert_eq!(near(1.0, (0.0, 0.0), 0.0), 1.0);
        // An upright one that sees an edge is how the story wants it.
        assert_eq!(near(1.1, (0.2, 0.0), 0.0), 1.1);
        let ten = near(1.0, (0.0, 0.0), 10.0);
        assert!((ten - 1.2935).abs() < 1e-3, "{ten}");
        // One that is near enough stays where it is, and one that looks to the
        // side needs more.
        assert_eq!(near(1.5, (0.0, 0.0), -10.0), 1.5);
        assert!(near(1.5, (0.2, 0.0), 10.0) > 1.5);
        assert!((near(1.0, (0.0, 0.0), 90.0) - 16.0 / 9.0).abs() < 1e-4);
        assert!((near(1.0, (0.0, 0.0), 180.0) - 1.0).abs() < 1e-4);
    }
}
