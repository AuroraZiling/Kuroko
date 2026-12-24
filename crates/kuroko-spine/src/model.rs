//! A Spine skeleton as Kuroko's stage knows models.
//!
//! A skeleton has no parameters. Its animations stand in for them: one that is
//! held halfway is as far as its middle. So a card can open a mouth with an
//! animation that opens it.
#![allow(unsafe_code)]

use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};

use kuroko_model::{
    About, Acting, Bounds, Drawing, Files, Group, Mesh, Mixing, Model, ModelError, MotionInfo,
    Opened, Paint, Parameter, Reader, Step, Texture, Vertex, beside,
};
use rusty_spine::{
    AnimationState, AnimationStateData, Atlas, BlendMode, Physics, Skeleton, SkeletonBinary,
    SkeletonClipping, SkeletonData, SkeletonJson,
    draw::{ColorSpace, CullDirection, SimpleDrawer},
    extension,
};

/// The name of the skin that everybody wears.
const EVERYBODYS: &str = "default";

/// Opens Spine skeletons.
#[derive(Debug, Clone, Copy, Default)]
pub struct Spine;

/// The picture of an atlas that a part is cut out of, by its name.
struct Page(String);

/// The runtime keeps some things for the whole program while it reads.
fn reading() -> MutexGuard<'static, ()> {
    static READING: Mutex<()> = Mutex::new(());
    static PAGES: Once = Once::new();
    PAGES.call_once(|| {
        extension::set_create_texture_cb(|page, _| {
            let name = page.name().to_owned();
            page.renderer_object().set(Page(name));
        });
        extension::set_dispose_texture_cb(|page| {
            // SAFETY: the function above put it there, and nothing else does.
            unsafe { page.renderer_object().dispose::<Page>() };
        });
    });
    READING.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Reader for Spine {
    fn name(&self) -> &'static str {
        "Spine"
    }

    fn takes(&self, file: &str) -> bool {
        let file = file.to_ascii_lowercase();
        file.ends_with(".skel") || (file.ends_with(".json") && !file.ends_with(".model3.json"))
    }

    fn open(&self, file: &str, files: &Files) -> Result<Opened, ModelError> {
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        let sheet = format!("{stem}.atlas");
        let (Some(content), Some(atlas)) = (files.get(file), files.get(&sheet)) else {
            let asked = [file.to_owned(), sheet].into_iter();
            let asked = asked.filter(|file| !files.contains_key(file));
            return Ok(Opened::Needs(asked.collect()));
        };
        let broken = |error: &dyn std::fmt::Display| ModelError::Broken(format!("{file}: {error}"));
        let guard = reading();
        let atlas = Atlas::new(atlas, "").map_err(|error| broken(&error))?;
        let pages = atlas
            .pages()
            .map(|page| (page.name().to_owned(), page.pma()));
        let pages: Vec<_> = pages.collect();
        if pages.is_empty() {
            return Err(broken(&"its atlas names no picture"));
        }
        let mut asked = Vec::new();
        let mut textures = Vec::new();
        for (name, premultiplied) in &pages {
            let path = beside(file, name)?;
            match files.get(&path) {
                Some(bytes) => textures.push(Texture::File {
                    bytes: bytes.to_vec(),
                    premultiplied: *premultiplied,
                }),
                None => asked.push(path),
            }
        }
        if !asked.is_empty() {
            return Ok(Opened::Needs(asked));
        }
        let atlas = Arc::new(atlas);
        let data = match file.to_ascii_lowercase().ends_with(".json") {
            true => SkeletonJson::new(atlas).read_skeleton_data(content),
            false => SkeletonBinary::new(atlas).read_skeleton_data(content),
        };
        let data = Arc::new(data.map_err(|error| broken(&error))?);
        let names = pages.into_iter().map(|(name, _)| name).collect();
        let mut puppet = Puppet::new(&data, Arc::new(names), textures, guard);

        let animations = data.animations();
        let motions = animations.map(|animation| MotionInfo {
            name: animation.name().to_owned(),
            seconds: animation.duration(),
        });
        let motions: Vec<_> = motions.collect();
        let parameters = motions.iter().map(|motion| Parameter {
            name: motion.name.clone(),
            least: 0.0,
            usual: 0.0,
            most: 1.0,
        });
        let skins = data.skins().map(|skin| skin.name().to_owned());
        let mut about = About {
            parameters: parameters.collect(),
            motions,
            skins: skins.filter(|skin| skin != EVERYBODYS).collect(),
            ..About::default()
        };
        about.guess();
        puppet.about = Arc::new(about);
        puppet.act(&Acting::default());
        if puppet.is_bare()
            && let Some(first) = puppet.about.skins.first().cloned()
        {
            puppet.usual = Some(first);
            puppet.act(&Acting::default());
        }
        let bounds = Bounds::around(puppet.drawing.vertices.iter().map(|corner| corner.at));
        let bounds = bounds.ok_or_else(|| broken(&"there is nothing to see of it"))?;
        if let Some(about) = Arc::get_mut(&mut puppet.about) {
            about.bounds = bounds;
        }
        Ok(Opened::Model(Box::new(puppet)))
    }
}

struct Puppet {
    about: Arc<About>,
    data: Arc<SkeletonData>,
    skeleton: Skeleton,
    state: AnimationState,
    clipping: SkeletonClipping,
    pages: Arc<Vec<String>>,
    textures: Vec<Texture>,
    /// The skin it wears where nobody says.
    usual: Option<String>,
    /// The skin it wears now.
    skin: Option<String>,
    drawing: Drawing,
}

impl Puppet {
    fn new(
        data: &Arc<SkeletonData>,
        pages: Arc<Vec<String>>,
        textures: Vec<Texture>,
        _reading: MutexGuard<'static, ()>,
    ) -> Self {
        let state = AnimationStateData::new(Arc::clone(data));
        Self {
            about: Arc::default(),
            data: Arc::clone(data),
            skeleton: Skeleton::new(Arc::clone(data)),
            state: AnimationState::new(Arc::new(state)),
            clipping: SkeletonClipping::new(),
            pages,
            textures,
            usual: None,
            skin: None,
            drawing: Drawing::default(),
        }
    }

    /// Whether something it should show at rest is only in one of its skins.
    fn is_bare(&self) -> bool {
        let named = self.data.slots();
        let named = named.filter(|slot| slot.attachment_name().is_some());
        let shown = self.skeleton.slots();
        named.count() > shown.filter(|slot| slot.attachment().is_some()).count()
    }

    /// Takes up an animation over the others: `seconds` into it, and as much of
    /// it as `weight` says.
    fn play(&mut self, track: usize, name: &str, seconds: f32, looped: bool, weight: f32) -> bool {
        let entry = self.state.set_animation_by_name(track, name, looped);
        let Ok(mut entry) = entry else {
            return false;
        };
        entry.set_mix_duration(0.0);
        entry.set_track_time(seconds);
        entry.set_alpha(weight.clamp(0.0, 1.0));
        true
    }

    /// The place of a picture among those of the atlas.
    fn page<T>(&self, object: Option<*const T>) -> usize {
        // SAFETY: what is there was put there as a `Page`, and lives as long as
        // the atlas, which the skeleton keeps.
        let page = object.map(|object| unsafe { &*object.cast::<Page>() });
        let page = page.and_then(|page| self.pages.iter().position(|name| *name == page.0));
        page.unwrap_or(usize::MAX)
    }

    fn draw(&mut self) {
        let drawer = SimpleDrawer {
            cull_direction: CullDirection::Clockwise,
            premultiplied_alpha: false,
            color_space: ColorSpace::SRGB,
        };
        let parts = drawer.draw(&mut self.skeleton, Some(&mut self.clipping));
        let mut drawing = std::mem::take(&mut self.drawing);
        drawing.vertices.clear();
        drawing.indices.clear();
        let mut steps = Vec::with_capacity(parts.len());
        for part in parts {
            if part.color.a <= 0.0 || part.indices.is_empty() {
                continue;
            }
            let first = drawing.vertices.len() as u32;
            let corners = part.vertices.iter().zip(&part.uvs);
            // Spine's skeletons stand on the ground and go up.
            let corners = corners.map(|(&[x, y], &uv)| Vertex { at: [x, -y], uv });
            drawing.vertices.extend(corners);
            let start = drawing.indices.len() as u32;
            let indices = part.indices.iter().map(|&index| first + u32::from(index));
            drawing.indices.extend(indices);
            let (light, dark) = (part.color, part.dark_color);
            steps.push(Step::Mesh(Mesh {
                indices: start..drawing.indices.len() as u32,
                texture: self.page(part.attachment_renderer_object),
                paint: Paint {
                    mixing: match part.blend_mode {
                        BlendMode::Normal => Mixing::Normal,
                        BlendMode::Additive => Mixing::Add,
                        BlendMode::Multiply => Mixing::Multiply,
                        BlendMode::Screen => Mixing::Screen,
                    },
                    opacity: light.a,
                    tint: [light.r, light.g, light.b],
                    screen: [dark.r, dark.g, dark.b],
                    mask: None,
                },
            }));
        }
        drawing.groups = vec![Group { steps }];
        self.drawing = drawing;
    }
}

impl Model for Puppet {
    fn about(&self) -> &About {
        &self.about
    }

    fn again(&self) -> Box<dyn Model> {
        let pages = Arc::clone(&self.pages);
        let mut again = Self::new(&self.data, pages, Vec::new(), reading());
        again.about = Arc::clone(&self.about);
        again.usual.clone_from(&self.usual);
        again.act(&Acting::default());
        Box::new(again)
    }

    fn take_textures(&mut self) -> Vec<Texture> {
        std::mem::take(&mut self.textures)
    }

    fn act(&mut self, acting: &Acting<'_>) {
        let known = |skin: &&str| self.about.skins.iter().any(|known| known == skin);
        let skin = acting.skin.filter(known).or(self.usual.as_deref());
        if self.skin.as_deref() != skin {
            self.skin = skin.map(str::to_owned);
            // It cannot fail for a skin that is there.
            let _ = self.skeleton.set_skin_by_name(skin.unwrap_or(EVERYBODYS));
        }
        self.skeleton.set_to_setup_pose();
        self.state.clear_tracks();
        let mut track = 0;
        for playing in acting.motions.iter().filter(|one| one.weight > 0.0) {
            let (seconds, looped) = (playing.seconds, playing.looped);
            let there = self.play(track, &playing.name, seconds, looped, playing.weight);
            track += usize::from(there);
        }
        for setting in acting.settings {
            let far = (setting.value * setting.weight).clamp(0.0, 1.0);
            let length = self.about.motion(&setting.parameter).unwrap_or_default();
            if far > 0.0 {
                let there = self.play(track, &setting.parameter, far * length, false, 1.0);
                track += usize::from(there);
            }
        }
        self.state.apply(&mut self.skeleton);
        let physics = match acting.passed {
            Some(passed) => {
                self.skeleton.update(passed);
                Physics::Update
            }
            None => Physics::Reset,
        };
        self.skeleton.update_world_transform(physics);
        self.draw();
    }

    fn drawing(&self) -> &Drawing {
        &self.drawing
    }
}

#[cfg(test)]
mod tests {
    use kuroko_model::{Playing, Readers, Setting};

    use super::*;

    /// A body with an arm and a mouth, in either of two shirts.
    const SKELETON: &str = r#"{
        "skeleton": { "hash": "a", "spine": "4.2.22", "x": 0, "y": 0, "width": 100, "height": 200 },
        "bones": [
            { "name": "root" },
            { "name": "arm", "parent": "root", "x": 50, "y": 100 }
        ],
        "slots": [
            { "name": "body", "bone": "root", "attachment": "shirt" },
            { "name": "arm", "bone": "arm", "attachment": "arm", "blend": "additive" },
            { "name": "mouth", "bone": "root", "attachment": "shut" }
        ],
        "skins": [
            { "name": "default", "attachments": {
                "arm": { "arm": { "x": 20, "width": 40, "height": 10 } },
                "mouth": {
                    "shut": { "path": "arm", "y": 180, "width": 20, "height": 2 },
                    "open": { "path": "arm", "y": 180, "width": 20, "height": 16 }
                }
            } },
            { "name": "day", "attachments": { "body": {
                "shirt": { "path": "day", "y": 100, "width": 100, "height": 200 }
            } } },
            { "name": "night", "attachments": { "body": {
                "shirt": { "path": "night", "y": 100, "width": 100, "height": 100 }
            } } }
        ],
        "animations": {
            "wave": { "bones": { "arm": { "rotate": [{}, { "time": 1, "value": 90 }] } } },
            "mouth-open": { "slots": { "mouth": { "attachment": [
                { "name": "shut" }, { "time": 0.5, "name": "open" }
            ] } } }
        }
    }"#;
    const ATLAS: &str = "rin.png\nsize: 64, 64\nfilter: Linear, Linear\npma: true\n\
        day\nbounds: 0, 0, 32, 64\nnight\nbounds: 32, 0, 16, 64\narm\nbounds: 48, 0, 16, 16\n";

    fn read(file: &str) -> Result<Vec<u8>, String> {
        match file {
            "a/rin.json" => Ok(SKELETON.into()),
            "a/rin.atlas" => Ok(ATLAS.into()),
            "a/rin.png" => Ok(b"a picture".to_vec()),
            _ => Err(format!("no {file}")),
        }
    }

    fn model() -> Box<dyn Model> {
        let readers = Readers::default().with(Arc::new(Spine));
        readers.read("a/rin.json", read).expect("a model")
    }

    fn told(model: &mut dyn Model, motions: &[Playing], settings: &[Setting], skin: Option<&str>) {
        model.act(&Acting {
            motions,
            settings,
            skin,
            passed: None,
        });
    }

    fn box_of(model: &dyn Model, step: usize) -> [f32; 4] {
        let drawing = model.drawing();
        let Step::Mesh(mesh) = &drawing.groups[0].steps[step] else {
            panic!("a mesh");
        };
        assert_eq!(mesh.texture, 0);
        let indices = &drawing.indices[mesh.indices.start as usize..mesh.indices.end as usize];
        let corners = indices.iter().map(|&at| drawing.vertices[at as usize].at);
        let bounds = Bounds::around(corners).expect("corners");
        let Bounds {
            left,
            top,
            width,
            height,
        } = bounds;
        [left, top, width, height].map(f32::round)
    }

    #[test]
    fn a_skeleton_is_read_with_its_atlas() {
        let mut model = model();
        let about = model.about();
        assert_eq!(about.skins, ["day", "night"]);
        assert_eq!(
            (about.motion("wave"), &about.mouth[..]),
            (Some(1.0), &["mouth-open".to_owned()][..])
        );
        assert_eq!((about.bounds.top, about.bounds.height), (-200.0, 200.0));
        let textures = model.take_textures();
        assert!(matches!(
            &textures[..],
            [Texture::File {
                premultiplied: true,
                ..
            }]
        ));
        // It wears the first skin where nobody says.
        assert_eq!(box_of(model.as_ref(), 0), [-50.0, -200.0, 100.0, 200.0]);
        let Step::Mesh(arm) = &model.drawing().groups[0].steps[1] else {
            panic!("a mesh");
        };
        assert_eq!(arm.paint.mixing, Mixing::Add);
    }

    #[test]
    fn it_moves_talks_and_changes_clothes() {
        let mut model = model();
        let wave = |seconds: f32, weight: f32| Playing {
            name: "wave".to_owned(),
            seconds,
            looped: false,
            weight,
        };
        assert_eq!(box_of(model.as_ref(), 1), [50.0, -105.0, 40.0, 10.0]);
        told(model.as_mut(), &[wave(5.0, 1.0)], &[], Some("night"));
        assert_eq!(box_of(model.as_ref(), 1), [45.0, -140.0, 10.0, 40.0]);
        assert_eq!(box_of(model.as_ref(), 0), [-50.0, -150.0, 100.0, 100.0]);
        // Halfway through is as far as half of the whole.
        told(model.as_mut(), &[wave(0.5, 1.0)], &[], None);
        let through = box_of(model.as_ref(), 1);
        told(model.as_mut(), &[wave(5.0, 0.5)], &[], None);
        assert_eq!(box_of(model.as_ref(), 1), through);

        for (weight, height) in [(0.0, 2.0), (0.4, 2.0), (1.0, 16.0)] {
            let open = Setting {
                parameter: "mouth-open".to_owned(),
                value: 1.0,
                weight,
            };
            told(model.as_mut(), &[], &[open], None);
            assert_eq!(box_of(model.as_ref(), 2)[3], height);
        }
        assert_eq!(box_of(model.again().as_ref(), 2)[3], 2.0);
    }

    #[test]
    fn a_broken_file_is_reported() {
        let readers = Readers::default().with(Arc::new(Spine));
        let broken = readers.read("a/rin.json", |file| match file {
            "a/rin.json" => Ok(b"{ \"bones\": 3".to_vec()),
            file => read(file),
        });
        let broken = broken.err().expect("an error").to_string();
        assert!(
            broken.starts_with("a/rin.json") || broken.contains("a/rin.json"),
            "{broken}"
        );
        let lost = readers.read("a/miku.skel", read).err().expect("an error");
        assert!(lost.to_string().contains("a/miku.skel"), "{lost}");
    }
}
