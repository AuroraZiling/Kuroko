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

use kuroko_project::AssetKind;
use kuroko_vm::{Backdrop, CharacterSnapshot, StageSnapshot};
use nsh_core::{
    geometry::{Percentage, Points, Size},
    shader,
};
use nsh_gpu::{GpuWaker, wgpu};

use crate::{
    actor::{ActorFrame, DynamicActorFactory, DynamicActorRenderer},
    card::{Card, FIGURE_ASPECT, THING_ASPECT},
    gpu::{BackdropParams, Draw, FilmParams, Gpu, Program, SpriteParams, WeatherParams},
    scene::{
        BLUR, EFFECTS, FLASH, GLITCH, Passage, RAIN, SEPIA, SPRITE_HEIGHT, Shot, SpriteShot,
        StageState, VIGNETTE,
    },
    shelf::{Art, Shelf, Texture},
};

/// An effect this weak is not seen.
const FAINT: f32 = 0.004;
/// The largest side of a card: a figure seen through a long lens is not
/// written anew for every step.
const LARGEST_CARD: f32 = 2400.0;

/// A model on stage, and the picture it is drawn into.
struct Actor {
    renderer: Box<dyn DynamicActorRenderer>,
    character: CharacterSnapshot,
    picture: Option<Arc<Texture>>,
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
}

impl Lens {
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

pub(crate) struct Painter {
    gpu: Gpu,
    shelf: Shelf,
    factory: Option<Box<dyn DynamicActorFactory>>,
    actors: HashMap<String, Actor>,
    /// What effects are drawn from, as large as the view.
    rooms: [Option<Arc<Texture>>; 2],
    /// The effects the game brings itself, by name.
    effects: HashMap<String, shader::Shader>,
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
    ) -> Self {
        let largest = device.limits().max_texture_dimension_2d;
        Self {
            shelf: Shelf::new(root, largest, waker),
            gpu: Gpu::new(device, queue),
            factory: None,
            actors: HashMap::new(),
            rooms: [None, None],
            effects: HashMap::new(),
            background: "Background".to_owned(),
            ground: wgpu::Color::TRANSPARENT,
            view: (0, 0),
        }
    }

    pub(crate) fn set_factory(&mut self, factory: Box<dyn DynamicActorFactory>) {
        self.factory = Some(factory);
        self.actors.clear();
    }

    /// Takes the effects the game brings itself. Without a program that works
    /// the stage is shown as it is.
    pub(crate) fn set_effects(&mut self, programs: &BTreeMap<String, String>) {
        let programs = programs.iter().filter_map(|(name, program)| {
            let shader = shader::Shader::compile(program);
            let shader = shader.map_err(|error| log::error!("the effect `{name}`: {error}"));
            Some((name.clone(), shader.ok()?))
        });
        self.effects = programs.collect();
    }

    /// Whether an effect that is on moves by itself.
    pub(crate) fn lives(&self, shot: &Shot<'_>) -> bool {
        let own = |(name, _): &(&str, f32)| self.effects.get(*name).is_some_and(|e| e.animated());
        shot.own_effects.iter().any(own)
    }

    /// Gets ready for a picture of this size.
    pub(crate) fn begin(&mut self, view: (u32, u32), format: wgpu::TextureFormat) {
        self.gpu.warm_up(format);
        let Self { gpu, effects, .. } = self;
        effects.retain(|_, effect| gpu.effect_ready(effect, format));
        self.view = view;
        self.shelf.turn();
        let Self { shelf, gpu, .. } = self;
        shelf.receive(|pixels| gpu.upload(pixels));
    }

    /// Asks for files the story will need.
    pub(crate) fn fetch(&mut self, files: &[String]) {
        for file in files {
            self.shelf.get(&Art::File(file.clone()), (0, 0));
        }
    }

    /// Whether a file is there, or never will be.
    pub(crate) fn settled(&self, file: &str) -> bool {
        self.shelf.settled(&Art::File(file.to_owned()))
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
            if self.actors.contains_key(&character.id) {
                continue;
            }
            let size = card_size(stage, character, snapshot.camera.zoom);
            match face(character) {
                Art::Stack(layers) => {
                    arts.extend(layers.into_iter().map(|layer| (Art::File(layer), size)));
                }
                art => arts.push((art, size)),
            }
        }
        for (art, size) in &arts {
            self.shelf.get(art, *size);
        }
        arts.iter().all(|(art, _)| self.shelf.settled(art))
    }

    /// Waits for everything that was asked for.
    pub(crate) fn wait(&mut self, patience: Duration) {
        let Self { shelf, gpu, .. } = self;
        shelf.wait(patience, |pixels| gpu.upload(pixels));
    }

    /// Whether a model moves without a change of the stage.
    pub(crate) fn acting(&self) -> bool {
        let mut actors = self.actors.values();
        actors.any(|actor| actor.renderer.animating())
    }

    /// Clears the view.
    pub(crate) fn clear(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: (&wgpu::TextureView, wgpu::TextureFormat),
    ) {
        self.gpu.pass(encoder, target, Some(self.ground), &[]);
    }

    /// Draws `shot` with the weather and the models as they are at `time`.
    pub(crate) fn draw(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (target, format): (&wgpu::TextureView, wgpu::TextureFormat),
        shot: &Shot<'_>,
        time: Duration,
        scale: f32,
    ) {
        let size = (self.view.0 as f32, self.view.1 as f32);
        let lens = Lens {
            view: size,
            stage: stage_size(self.view, shot.snapshot),
            zoom: shot.zoom,
            pan: shot.pan,
            shake: shot.shake,
        };
        self.cast(encoder, shot, &lens, time);
        // Putting layers together is work of its own, to be done before the
        // first parameters of this picture are noted.
        for sprite in &shot.sprites {
            let size = card_size(lens.stage, sprite.character, shot.snapshot.camera.zoom);
            for character in sprite.before.into_iter().chain([sprite.character]) {
                self.face(character, size);
            }
        }

        let mut draws = vec![self.backdrop(shot, &lens)];
        draws.extend(self.video_card(shot, &lens));
        for sprite in &shot.sprites {
            draws.extend(self.sprite(sprite, shot, &lens));
        }
        let weather = self.weather(shot, &lens, time);
        let [sepia, blur, vignette, flash, glitch, ..] = shot.effects;
        debug_assert_eq!([SEPIA, BLUR, VIGNETTE, FLASH, GLITCH], [0, 1, 2, 3, 4]);
        let film = self.gpu.note(&FilmParams {
            sepia,
            blur,
            vignette,
            flash,
            glitch,
            time: time.as_secs_f32(),
            size: size.into(),
        });
        let bends = blur.max(glitch) > FAINT;
        let colors = sepia.max(vignette).max(flash) > FAINT;
        // Bending reads a picture and coloring another; the last one drawn is
        // the view.
        let filmed = |program, room: Arc<Texture>| Draw {
            program,
            params: film,
            pictures: [Some(room), None, None],
            instances: 1,
        };
        let own = self.own_effects(shot, time, scale);
        let ground = Some(self.ground);
        self.gpu.hand_over();
        let mut next = 0;
        if bends {
            let room = self.room(next, format);
            next += 1;
            self.gpu.pass(encoder, (&room.view, format), ground, &draws);
            draws = vec![filmed(Program::Bend, room)];
        }
        draws.extend(weather);
        if colors {
            let room = self.room(next, format);
            next += 1;
            self.gpu.pass(encoder, (&room.view, format), ground, &draws);
            draws = vec![filmed(Program::Grade, room)];
        }
        let Some((last, own)) = own.split_last() else {
            self.gpu.pass(encoder, (target, format), ground, &draws);
            return;
        };
        // Each goes over what the one before made of the stage. What is drawn
        // reads the latest room alone, so two are enough.
        let mut stage = self.room(next % 2, format);
        self.gpu
            .pass(encoder, (&stage.view, format), ground, &draws);
        for (effect, params) in own {
            next += 1;
            let room = self.room(next % 2, format);
            let onto = (&room.view, format);
            self.gpu.effect(encoder, onto, effect, *params, &stage);
            stage = room;
        }
        let (effect, params) = last;
        self.gpu
            .effect(encoder, (target, format), effect, *params, &stage);
    }

    /// The game's own effects that are on, and where their parameters are.
    fn own_effects(
        &mut self,
        shot: &Shot<'_>,
        time: Duration,
        scale: f32,
    ) -> Vec<(shader::Shader, [u32; 2])> {
        let points = |pixels: u32| Points(pixels as f32 / scale);
        let size = Size::new(points(self.view.0), points(self.view.1));
        let mut own = Vec::new();
        for (name, amount) in &shot.own_effects {
            let Some(effect) = self.effects.get(*name).filter(|_| *amount > FAINT) else {
                continue;
            };
            let none = Percentage(0.0);
            let nsh = shader::builtins(size, time.as_secs_f32(), scale, none, Points(0.0));
            let params = [
                self.gpu.note(&nsh),
                self.gpu.note(&[*amount, 0.0, 0.0, 0.0]),
            ];
            own.push((effect.clone(), params));
        }
        own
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

    /// The backdrop fills the view, also where the view is larger than the
    /// stage.
    fn backdrop(&mut self, shot: &Shot<'_>, lens: &Lens) -> Draw {
        let art = |painter: &mut Self, backdrop: Option<&Backdrop>| {
            let art = painter.backdrop_art(backdrop?);
            painter.shelf.get(&art, painter.view)
        };
        let from = art(self, shot.before);
        let to = art(self, shot.snapshot.backdrop.as_ref());
        let crossing = shot.passage.as_ref();
        let mask = crossing.and_then(|crossing| crossing.mask);
        let mask = mask.and_then(|mask| self.shelf.get(&Art::File(mask.to_owned()), (0, 0)));
        let shape = lens.view.0 / lens.view.1;
        let fit = |picture: &Option<Arc<Texture>>| {
            covering(shape, picture.as_ref().map_or(shape, |p| p.aspect()))
        };
        let passage = match crossing.map(|crossing| crossing.passage) {
            Some(Passage::Rule) if mask.is_none() => Passage::Dissolve,
            passage => passage.unwrap_or(Passage::Dissolve),
        };
        let params = self.gpu.note(&BackdropParams {
            place: whole_view(lens),
            from_fit: fit(&from),
            to_fit: fit(&to),
            mask_fit: fit(&mask),
            progress: crossing.map_or(1.0, |crossing| crossing.progress),
            passage: passage as u32,
            rest: [0.0; 2],
        });
        Draw {
            program: Program::Backdrop,
            params,
            pictures: [from, to, mask],
            instances: 1,
        }
    }

    fn video_card(&mut self, shot: &Shot<'_>, lens: &Lens) -> Option<Draw> {
        let art = self.video_art(shot.snapshot)?;
        let card = self.shelf.get(&art, self.view)?;
        let params = self.gpu.note(&whole_view(lens));
        Some(Draw {
            program: Program::Layer,
            params,
            pictures: [Some(card), None, None],
            instances: 1,
        })
    }

    /// The picture of a face.
    fn face(&mut self, character: &CharacterSnapshot, size: (u32, u32)) -> Option<Arc<Texture>> {
        let art = face(character);
        let Art::Stack(layers) = &art else {
            return self.shelf.get(&art, size);
        };
        if let Some(known) = self.shelf.get(&art, size) {
            return Some(known);
        }
        let files: Vec<_> = layers.iter().map(|file| Art::File(file.clone())).collect();
        let pictures: Vec<_> = files
            .iter()
            .filter_map(|file| self.shelf.get(file, size))
            .collect();
        // Half a face is worse than the last one for a moment longer.
        if !files.iter().all(|file| self.shelf.settled(file)) {
            return None;
        }
        let stack = self.gpu.stack(&pictures)?;
        Some(self.shelf.put(art, stack))
    }

    fn sprite(&mut self, sprite: &SpriteShot<'_>, shot: &Shot<'_>, lens: &Lens) -> Option<Draw> {
        if sprite.opacity <= 0.0 {
            return None;
        }
        let character = sprite.character;
        let size = card_size(lens.stage, character, shot.snapshot.camera.zoom);
        let acted = self
            .actors
            .get(&character.id)
            .and_then(|a| a.picture.clone());
        let (from, to, mix) = match acted {
            Some(picture) => (None, Some(picture), 1.0),
            None => {
                let to = self.face(character, size);
                let from = sprite.before.and_then(|before| self.face(before, size));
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
        let wide = |picture: &Texture| height * picture.aspect();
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
        let params = self.gpu.note(&SpriteParams {
            place: lens.place(x - anchor.0 * width, y - anchor.1 * height, width, height),
            from_fit: fit(from_width),
            to_fit: fit(to_width),
            mix,
            opacity: sprite.opacity,
            light: sprite.light,
            flip: if character.flip { 1.0 } else { 0.0 },
        });
        Some(Draw {
            program: Program::Sprite,
            params,
            pictures: [from, Some(to), None],
            instances: 1,
        })
    }

    /// Draws the models among the characters into pictures of their own.
    fn cast(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        shot: &Shot<'_>,
        lens: &Lens,
        time: Duration,
    ) {
        let on_stage = |id: &String| shot.sprites.iter().any(|s| s.character.id == *id);
        self.actors.retain(|id, _| on_stage(id));
        let Some(factory) = &mut self.factory else {
            return;
        };
        let Gpu { device, queue, .. } = &self.gpu;
        for sprite in &shot.sprites {
            let character = sprite.character;
            if let Some(actor) = self.actors.get_mut(&character.id)
                && actor.character != *character
            {
                actor.character = character.clone();
                if !actor.renderer.show(character) {
                    self.actors.remove(&character.id);
                }
            }
            if !self.actors.contains_key(&character.id)
                && let Some(renderer) = factory.make(device, queue, character)
            {
                let actor = Actor {
                    renderer,
                    character: character.clone(),
                    picture: None,
                };
                self.actors.insert(character.id.clone(), actor);
            }
            let Some(actor) = self.actors.get_mut(&character.id) else {
                continue;
            };
            let height = lens.stage.1 * SPRITE_HEIGHT as f32 * sprite.scale * lens.zoom;
            let height = height.clamp(1.0, 4096.0);
            let width = (height * actor.renderer.aspect()).clamp(1.0, 4096.0);
            let size = (width.ceil() as u32, height.ceil() as u32);
            let fits = |p: &&Arc<Texture>| (p.width, p.height) == size;
            let picture = match actor.picture.as_ref().filter(fits) {
                Some(picture) => Arc::clone(picture),
                None => Arc::new(self.gpu.canvas(size.0, size.1, crate::gpu::PICTURE)),
            };
            actor.renderer.render(&mut ActorFrame {
                device,
                queue,
                encoder: &mut *encoder,
                target: &picture.view,
                format: crate::gpu::PICTURE,
                width: size.0,
                height: size.1,
                time,
            });
            actor.picture = Some(picture);
        }
    }

    fn weather(&mut self, shot: &Shot<'_>, lens: &Lens, time: Duration) -> Vec<Draw> {
        /// How many pieces the strongest has.
        const KINDS: [(Program, f32); 4] = [
            (Program::Rain, 520.0),
            (Program::Snow, 420.0),
            (Program::Sakura, 110.0),
            (Program::Dust, 180.0),
        ];
        let mut draws = Vec::new();
        debug_assert_eq!(EFFECTS[RAIN..], ["rain", "snow", "sakura", "dust"]);
        for ((program, most), amount) in KINDS.into_iter().zip(&shot.effects[RAIN..]) {
            let amount = amount.clamp(0.0, 1.0);
            if amount <= FAINT {
                continue;
            }
            if program == Program::Rain {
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
            let pieces = most * amount;
            let params = self.gpu.note(&WeatherParams {
                zoom: lens.zoom.max(0.05),
                rest: 0.0,
                pan: lens.pan.into(),
                aspect: stage.0 / stage.1,
                more: 0.0,
                stage: [stage.0 / view.0, stage.1 / view.1],
                shake: [
                    lens.shake.0 * stage.1 / view.0,
                    lens.shake.1 * stage.1 / view.1,
                ],
                time: time.as_secs_f32(),
                pieces,
            });
            draws.push(Draw {
                program,
                params,
                pictures: [None, None, None],
                instances: pieces.ceil() as u32,
            });
        }
        draws
    }
}

/// What a character is drawn from.
fn face(character: &CharacterSnapshot) -> Art {
    match character.layers.as_slice() {
        [] if character.prop => Art::Card(Card::Thing {
            key: character.name.clone(),
            note: character.placeholder.clone(),
        }),
        [] => Art::Card(Card::Figure {
            name: character.name.clone(),
            color: character.color.clone(),
            expression: character.look(),
            note: character.placeholder.clone(),
        }),
        [only] => Art::File(only.clone()),
        layers => Art::Stack(layers.to_vec()),
    }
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
        };
        // The place the camera looks at is in the middle of the view.
        let place = lens.place(1200.0, 450.0, 160.0, 90.0);
        assert_eq!(place, [0.5, 0.5, 0.2, 0.2]);
    }
}
