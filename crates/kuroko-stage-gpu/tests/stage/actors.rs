//! Characters drawn by a renderer of their own.

use std::sync::{Arc, Mutex};

use kuroko_stage_gpu::{ActorFrame, DynamicActorFactory, DynamicActorRenderer, StageView, wgpu};
use kuroko_vm::CharacterSnapshot;
use serde_json::json;

use crate::{BLUE, GRAY, RED, Set, assert_color, at, halfway, someone, state};

/// Knows everyone whose only layer is a `.model`, and paints them blue.
struct Models {
    shown: Arc<Mutex<Vec<String>>>,
}

struct Model {
    shown: Arc<Mutex<Vec<String>>>,
}

fn is_model(character: &CharacterSnapshot) -> bool {
    matches!(character.layers.as_slice(), [only] if only.ends_with(".model"))
}

impl DynamicActorFactory for Models {
    fn make(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        character: &CharacterSnapshot,
    ) -> Option<Box<dyn DynamicActorRenderer>> {
        is_model(character).then(|| {
            let shown = Arc::clone(&self.shown);
            Box::new(Model { shown }) as Box<dyn DynamicActorRenderer>
        })
    }
}

impl DynamicActorRenderer for Model {
    fn aspect(&self) -> f32 {
        0.5
    }

    fn show(&mut self, character: &CharacterSnapshot) -> bool {
        let mut shown = self.shown.lock().expect("a list");
        shown.push(character.expression.clone());
        is_model(character)
    }

    fn render(&mut self, frame: &mut ActorFrame<'_>) {
        assert!(frame.height.abs_diff(frame.width * 2) <= 1);
        let part = |i: usize| f64::from(BLUE[i]) / 255.0;
        let color = wgpu::Color {
            r: part(0),
            g: part(1),
            b: part(2),
            a: 1.0,
        };
        frame
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
    }
}

#[test]
fn a_model_is_placed_and_faded_as_a_sprite_is() {
    let shown = Arc::default();
    let mut set = Set::new();
    let models = Models {
        shown: Arc::clone(&shown),
    };
    set.stage = StageView::new().with_root(set.root()).with_actors(models);
    set.plain("bg.png", GRAY);
    set.plain("body.png", RED);

    let mut model = someone(&["rin.model"]);
    set.show(state(Some("bg.png"), vec![model.clone()], json!([])));
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.5, 0.5), BLUE, 1);
    // Half as wide as high, in the middle.
    assert_color(at(&taken, 0.36, 0.5), GRAY, 1);

    // Another expression is the model's own affair.
    model["expression"] = json!("smile");
    set.show(state(Some("bg.png"), vec![model.clone()], json!([])));
    assert_color(at(&set.take(1.0), 0.5, 0.5), BLUE, 1);
    assert_eq!(*shown.lock().expect("a list"), ["smile"]);

    let exit = json!([
        { "cue": "exit", "character": model, "animation": "fade", "duration_ms": 1000 }
    ]);
    set.show(state(Some("bg.png"), vec![], exit));
    set.take(2.0);
    // Leaving starts slowly: half of the way is at 0.68 of the time.
    let halfway = halfway(GRAY, BLUE);
    assert_color(at(&set.take(2.685), 0.5, 0.5), halfway, 6);
    assert_color(at(&set.take(3.0), 0.5, 0.5), GRAY, 1);

    // Who has pictures is drawn from them.
    set.show(state(
        Some("bg.png"),
        vec![someone(&["body.png"])],
        json!([]),
    ));
    assert_color(at(&set.take(4.0), 0.5, 0.8), RED, 1);
}
