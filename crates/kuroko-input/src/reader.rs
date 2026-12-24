//! From what is held down to what was pressed.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use serde::Serialize;

use crate::{Button, Family};

/// How far a trigger or a stick is moved when it counts as pressed. It lets go
/// at less than that, so that a hand that is not still presses it once.
const PRESSED: f32 = 0.5;
const RELEASED: f32 = 0.3;
/// How long a button is held until it repeats, and how often it does.
const REPEAT_AFTER: Duration = Duration::from_millis(420);
const REPEAT_EVERY: Duration = Duration::from_millis(110);

/// What is held down on one controller at a moment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    /// Which controller it is, as long as it is connected.
    pub id: u32,
    /// Whose signs are on it.
    pub family: Family,
    /// How far each of [`Button::ALL`] is pressed, from 0 to 1.
    pub buttons: [f32; Button::ALL.len()],
    /// Where the left stick is: right and down from the middle, up to 1.
    pub stick: (f32, f32),
}

impl Reading {
    fn value(&self, button: Button) -> f32 {
        let (x, y) = self.stick;
        // One direction at a time: the one the stick is pushed to the most.
        let stick = match button {
            Button::Right if x.abs() > y.abs() => x,
            Button::Left if x.abs() > y.abs() => -x,
            Button::Down if y.abs() >= x.abs() => y,
            Button::Up if y.abs() >= x.abs() => -y,
            _ => 0.0,
        };
        self.buttons[button as usize].max(stick)
    }
}

/// Something that happened on a controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PadEvent {
    /// A button was pressed, or is still held and counts again.
    Down {
        /// The button.
        button: Button,
        /// It is held, and was reported before.
        repeat: bool,
        /// Whose signs are on the controller.
        family: Family,
    },
    /// A button was let go.
    Up {
        /// The button.
        button: Button,
    },
    /// A controller that was used is no longer there.
    Lost,
}

#[derive(Debug, Default)]
struct Pad {
    /// The buttons that are down, with the time they count again.
    held: BTreeMap<Button, Duration>,
    used: bool,
}

/// Tells what was pressed on the controllers from what is held down on them.
#[derive(Debug, Default)]
pub struct Reader {
    pads: BTreeMap<u32, Pad>,
}

impl Reader {
    /// A reader that has seen no controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// What happened until `now`, a time on any clock that only goes on.
    /// `readings` has every controller there is.
    pub fn read(&mut self, now: Duration, readings: &[Reading]) -> Vec<PadEvent> {
        let mut events = Vec::new();
        let there: BTreeSet<u32> = readings.iter().map(|reading| reading.id).collect();
        self.pads.retain(|id, pad| {
            let stays = there.contains(id);
            if !stays {
                events.extend(pad.held.keys().map(|&button| PadEvent::Up { button }));
                events.extend(pad.used.then_some(PadEvent::Lost));
            }
            stays
        });
        for reading in readings {
            let known = self.pads.contains_key(&reading.id);
            let pad = self.pads.entry(reading.id).or_default();
            for button in Button::ALL {
                let value = reading.value(button);
                let due = pad.held.get(&button).copied();
                match due {
                    // What is held while the controller is found was pressed
                    // for something else.
                    None if value >= PRESSED && !known => {
                        pad.held.insert(button, Duration::MAX);
                    }
                    None if value >= PRESSED => {
                        pad.held.insert(button, now + REPEAT_AFTER);
                        pad.used = true;
                        events.push(PadEvent::Down {
                            button,
                            repeat: false,
                            family: reading.family,
                        });
                    }
                    Some(_) if value < RELEASED => {
                        pad.held.remove(&button);
                        events.push(PadEvent::Up { button });
                    }
                    // Late is no reason to catch up.
                    Some(due) if due <= now => {
                        pad.held.insert(button, now + REPEAT_EVERY);
                        events.push(PadEvent::Down {
                            button,
                            repeat: true,
                            family: reading.family,
                        });
                    }
                    _ => {}
                }
            }
        }
        events
    }

    /// When something that is held counts again, on the clock of
    /// [`Reader::read`]: a caller that is told of changes calls then too.
    pub fn due(&self) -> Option<Duration> {
        let held = self.pads.values().flat_map(|pad| pad.held.values());
        held.min().copied().filter(|due| *due < Duration::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn holding(buttons: &[Button]) -> Reading {
        let mut reading = Reading::default();
        for &button in buttons {
            reading.buttons[button as usize] = 1.0;
        }
        reading
    }

    fn down(button: Button, repeat: bool) -> PadEvent {
        PadEvent::Down {
            button,
            repeat,
            family: Family::Xbox,
        }
    }

    #[test]
    fn a_held_button_repeats_after_a_while() {
        let mut reader = Reader::new();
        assert_eq!(reader.read(ms(0), &[holding(&[])]), []);
        let held = [holding(&[Button::Down])];
        assert_eq!(reader.read(ms(10), &held), [down(Button::Down, false)]);
        assert_eq!(reader.due(), Some(ms(430)));
        assert_eq!(reader.read(ms(400), &held), []);
        assert_eq!(reader.read(ms(430), &held), [down(Button::Down, true)]);
        assert_eq!(reader.read(ms(500), &held), []);
        // A slow frame is one step, not several.
        assert_eq!(reader.read(ms(900), &held), [down(Button::Down, true)]);
        let up = PadEvent::Up {
            button: Button::Down,
        };
        assert_eq!(reader.read(ms(910), &[holding(&[])]), [up]);
        assert_eq!(reader.due(), None);
    }

    #[test]
    fn a_stick_is_pushed_one_way_and_an_unsteady_hand_does_it_once() {
        let mut reader = Reader::new();
        let at = |x, y| {
            [Reading {
                stick: (x, y),
                ..Reading::default()
            }]
        };
        reader.read(ms(0), &at(0.0, 0.0));
        assert_eq!(reader.read(ms(1), &at(0.2, -0.4)), []);
        assert_eq!(
            reader.read(ms(2), &at(0.4, -0.9)),
            [down(Button::Up, false)]
        );
        assert_eq!(reader.read(ms(3), &at(0.1, -0.45)), []);
        assert_eq!(reader.read(ms(4), &at(0.1, -0.6)), []);
        let up = PadEvent::Up { button: Button::Up };
        assert_eq!(
            reader.read(ms(5), &at(0.8, -0.1)),
            [up, down(Button::Right, false)]
        );
    }

    #[test]
    fn a_controller_comes_and_goes() {
        let mut reader = Reader::new();
        // The button that opened the game, on a browser's page.
        let first = [holding(&[Button::South])];
        assert_eq!(reader.read(ms(0), &first), []);
        assert_eq!(reader.read(ms(2000), &first), []);
        // Nobody misses one that was never used.
        reader.read(ms(2010), &[holding(&[])]);
        assert_eq!(reader.read(ms(2020), &[]), []);

        reader.read(ms(3000), &[holding(&[])]);
        reader.read(ms(3010), &[holding(&[Button::Start])]);
        let up = PadEvent::Up {
            button: Button::Start,
        };
        assert_eq!(reader.read(ms(3020), &[]), [up, PadEvent::Lost]);
    }

    #[test]
    fn the_signs_are_those_of_the_maker() {
        let web = "Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 09cc)";
        assert_eq!(Family::of(web, None), Family::Playstation);
        assert_eq!(Family::of("DualSense", None), Family::Playstation);
        assert_eq!(Family::of("Pro Controller", Some(0x057e)), Family::Nintendo);
        assert_eq!(
            Family::of("Xbox Wireless Controller", Some(0x045e)),
            Family::Xbox
        );
        assert_eq!(Family::of("8BitDo", None), Family::Xbox);
    }
}
