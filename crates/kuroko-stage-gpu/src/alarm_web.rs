//! Asks for a picture at a time.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use nsh_gpu::GpuWaker;
use wasm_bindgen::{JsCast, closure::Closure};

/// Wakes a view once, some time from now. It ends with its view.
#[derive(Debug)]
pub(crate) struct Alarm {
    waker: GpuWaker,
    /// How often it was set: the latest one counts.
    turn: Arc<AtomicU32>,
}

impl Alarm {
    pub(crate) fn new(waker: GpuWaker) -> Self {
        Self {
            waker,
            turn: Arc::default(),
        }
    }

    pub(crate) fn set(&self, left: Duration) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let turn = self.turn.fetch_add(1, Ordering::Relaxed) + 1;
        let (waker, latest) = (self.waker.clone(), Arc::downgrade(&self.turn));
        let ring = Closure::once_into_js(move || {
            let latest = latest.upgrade().map(|turn| turn.load(Ordering::Relaxed));
            if latest == Some(turn) {
                waker.wake();
            }
        });
        let left = i32::try_from(left.as_millis()).unwrap_or(i32::MAX);
        let ring = ring.unchecked_ref();
        let set = window.set_timeout_with_callback_and_timeout_and_arguments_0(ring, left);
        if set.is_err() {
            log::error!("nobody on stage will blink");
        }
    }
}
