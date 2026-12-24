//! Asks for a picture at a time.
//!
//! Someone who blinks looks the same for seconds. A view that said it moves
//! all the time would be drawn all the time.

use std::{
    sync::mpsc::{RecvTimeoutError, Sender, channel},
    thread,
    time::{Duration, Instant},
};

use nsh_gpu::GpuWaker;

/// Wakes a view once, some time from now. It ends with its view.
#[derive(Debug)]
pub(crate) struct Alarm(Sender<Instant>);

impl Alarm {
    pub(crate) fn new(waker: GpuWaker) -> Self {
        let (set, times) = channel::<Instant>();
        let ring = move || {
            while let Ok(mut time) = times.recv() {
                // The latest one counts.
                loop {
                    let left = time.saturating_duration_since(Instant::now());
                    match times.recv_timeout(left) {
                        Ok(other) => time = other,
                        Err(RecvTimeoutError::Timeout) => break waker.wake(),
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
        };
        let thread = thread::Builder::new().name("kuroko alarm".to_owned());
        if let Err(error) = thread.spawn(ring) {
            log::error!("nobody on stage will blink: {error}");
        }
        Self(set)
    }

    pub(crate) fn set(&self, left: Duration) {
        // Without its thread there is nobody to tell.
        let _ = self.0.send(Instant::now() + left);
    }
}
