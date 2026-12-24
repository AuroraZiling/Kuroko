//! The controllers of a desktop.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use gilrs::{Axis, Button as Theirs, Gamepad, Gilrs, GilrsBuilder};
use thiserror::Error;

use crate::{Button, Family, PadEvent, Reader, Reading};

/// How long nothing happens until the thread looks whether it is still wanted.
const IDLE: Duration = Duration::from_millis(500);

/// Why there are no controllers to listen to.
#[derive(Debug, Error)]
pub enum PadsError {
    /// The system did not give them.
    #[error("the system's controllers cannot be read: {0}")]
    System(String),
    /// There is no thread for them.
    #[error("no thread for the controllers: {0}")]
    Thread(#[from] std::io::Error),
}

/// Listens to the controllers of this device until it is dropped.
#[derive(Debug)]
pub struct Pads {
    over: Arc<AtomicBool>,
}

impl Pads {
    /// Has `hear` told what happens, on a thread of its own.
    pub fn listen(hear: impl Fn(PadEvent) + Send + 'static) -> Result<Self, PadsError> {
        let over = Arc::new(AtomicBool::new(false));
        let ends = Arc::clone(&over);
        // Opened on the thread that reads it: it is tied to one.
        let (ready, opened) = std::sync::mpsc::channel();
        thread::Builder::new()
            .name("kuroko-pads".to_owned())
            .spawn(move || match open() {
                Ok(gilrs) => {
                    let _ = ready.send(Ok(()));
                    run(gilrs, &ends, &hear);
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            })?;
        let gone = |_| PadsError::System("the thread ended".to_owned());
        opened.recv().map_err(gone)??;
        Ok(Self { over })
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
    }
}

fn open() -> Result<Gilrs, PadsError> {
    match GilrsBuilder::new().build() {
        // A system it knows nothing of has no controllers.
        Ok(gilrs) | Err(gilrs::Error::NotImplemented(gilrs)) => Ok(gilrs),
        Err(error) => Err(PadsError::System(error.to_string())),
    }
}

fn run(mut gilrs: Gilrs, over: &AtomicBool, hear: &impl Fn(PadEvent)) {
    let start = Instant::now();
    let mut reader = Reader::new();
    while !over.load(Ordering::Relaxed) {
        let now = start.elapsed();
        let readings: Vec<_> = gilrs
            .gamepads()
            .map(|(id, pad)| reading(usize::from(id) as u32, &pad))
            .collect();
        reader.read(now, &readings).into_iter().for_each(hear);
        let due = reader.due().map(|due| due.saturating_sub(start.elapsed()));
        // What came in together is one reading: each event is of one button.
        gilrs.next_event_blocking(Some(due.unwrap_or(IDLE).max(Duration::from_millis(1))));
    }
}

fn reading(id: u32, pad: &Gamepad<'_>) -> Reading {
    let value = |button: Theirs| pad.button_data(button).map_or(0.0, |data| data.value());
    let axis = |axis: Axis| pad.axis_data(axis).map_or(0.0, |data| data.value());
    Reading {
        id,
        family: Family::of(pad.name(), pad.vendor_id()),
        buttons: Button::ALL.map(|button| value(theirs(button))),
        // Theirs points up.
        stick: (axis(Axis::LeftStickX), -axis(Axis::LeftStickY)),
    }
}

fn theirs(button: Button) -> Theirs {
    match button {
        Button::South => Theirs::South,
        Button::East => Theirs::East,
        Button::West => Theirs::West,
        Button::North => Theirs::North,
        Button::LeftShoulder => Theirs::LeftTrigger,
        Button::RightShoulder => Theirs::RightTrigger,
        Button::LeftTrigger => Theirs::LeftTrigger2,
        Button::RightTrigger => Theirs::RightTrigger2,
        Button::Select => Theirs::Select,
        Button::Start => Theirs::Start,
        Button::LeftStick => Theirs::LeftThumb,
        Button::RightStick => Theirs::RightThumb,
        Button::Up => Theirs::DPadUp,
        Button::Down => Theirs::DPadDown,
        Button::Left => Theirs::DPadLeft,
        Button::Right => Theirs::DPadRight,
    }
}
