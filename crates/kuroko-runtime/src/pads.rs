//! Game controllers, for TSX.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use kuroko_input::{Button, Family, Reader, Reading};
use nsh_core::{JsonValue, prelude::*};
use serde::Deserialize;

/// How long [`KurokoPads::next`] waits for something to happen.
#[cfg(not(target_arch = "wasm32"))]
const WAIT: Duration = Duration::from_millis(500);

/// A controller as browsers describe it.
#[derive(Deserialize)]
struct WebPad {
    index: u32,
    id: String,
    buttons: Vec<f32>,
    axes: Vec<f32>,
}

/// The game controllers of this device. What happens on them is a
/// [`PadEvent`](kuroko_input::PadEvent).
#[class]
#[derive(Default)]
pub struct KurokoPads {
    reader: Reader,
    #[cfg(not(target_arch = "wasm32"))]
    heard: Option<Arc<Mutex<Heard>>>,
}

#[cfg(not(target_arch = "wasm32"))]
struct Heard {
    events: mpsc::Receiver<kuroko_input::PadEvent>,
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    _pads: kuroko_input::Pads,
}

#[class]
impl KurokoPads {
    /// Listens to the controllers. On the web the page has them, for `read`;
    /// on phones there are none yet.
    pub fn open() -> KurokoPads {
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        {
            let (hear, events) = mpsc::channel();
            let pads = kuroko_input::Pads::listen(move |event| {
                // Nobody is there any more when the player closes.
                let _ = hear.send(event);
            });
            match pads {
                Ok(pads) => {
                    let heard = Heard {
                        events,
                        _pads: pads,
                    };
                    return Self {
                        heard: Some(Arc::new(Mutex::new(heard))),
                        ..Self::default()
                    };
                }
                Err(error) => log::warn!("{error}"),
            }
        }
        Self::default()
    }

    /// What happened since the last call, or nothing after a while without;
    /// `null` where this device's controllers cannot be listened to.
    pub async fn next(this: Instance<Self>) -> JsonValue {
        next(this).await
    }

    /// Stops listening.
    pub fn close(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.heard = None;
        }
    }

    /// What happened until `now`, in milliseconds, going by the controllers a
    /// browser has: each with its `index`, `id`, `buttons` as numbers from 0 to
    /// 1, and `axes`.
    pub fn read(&mut self, now: f64, pads: JsonValue) -> Result<JsonValue, String> {
        let pads: Vec<WebPad> = serde_json::from_value(pads).map_err(|error| error.to_string())?;
        let readings: Vec<_> = pads.iter().map(reading).collect();
        let now = Duration::from_secs_f64(now.max(0.0) / 1000.0);
        serde_json::to_value(self.reader.read(now, &readings)).map_err(|error| error.to_string())
    }
}

fn reading(pad: &WebPad) -> Reading {
    let at = |values: &[f32], at: usize| values.get(at).copied().unwrap_or(0.0);
    Reading {
        id: pad.index,
        family: Family::of(&pad.id, None),
        buttons: Button::ALL.map(|button| at(&pad.buttons, button as usize)),
        stick: (at(&pad.axes, 0), at(&pad.axes, 1)),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn next(this: Instance<KurokoPads>) -> JsonValue {
    let Some(heard) = this.with(|pads| pads.heard.clone()) else {
        return JsonValue::Null;
    };
    drop(this);
    let events = blocking(move || {
        let heard = heard.lock().ok()?;
        let first = match heard.events.recv_timeout(WAIT) {
            Ok(first) => Some(first),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        };
        Some(
            first
                .into_iter()
                .chain(heard.events.try_iter())
                .collect::<Vec<_>>(),
        )
    });
    let events = events.await.ok().flatten();
    events.map_or(JsonValue::Null, |events| {
        serde_json::to_value(events).unwrap_or_default()
    })
}

#[cfg(target_arch = "wasm32")]
async fn next(_: Instance<KurokoPads>) -> JsonValue {
    JsonValue::Null
}
