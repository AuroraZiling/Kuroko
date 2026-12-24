//! The buttons of a controller and who made it.

use serde::{Deserialize, Serialize};

/// A button, by its place: what is written on it depends on the [`Family`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    /// The lowest of the four at the right.
    South,
    /// The rightmost of them.
    East,
    /// The leftmost of them.
    West,
    /// The highest of them.
    North,
    /// The upper one behind, at the left.
    LeftShoulder,
    /// The upper one behind, at the right.
    RightShoulder,
    /// The lower one behind, at the left.
    LeftTrigger,
    /// The lower one behind, at the right.
    RightTrigger,
    /// The small one left of the middle.
    Select,
    /// The small one right of the middle.
    Start,
    /// The left stick, pressed down.
    LeftStick,
    /// The right stick, pressed down.
    RightStick,
    /// Up, on the cross or with the left stick.
    Up,
    /// Down, on the cross or with the left stick.
    Down,
    /// Left, on the cross or with the left stick.
    Left,
    /// Right, on the cross or with the left stick.
    Right,
}

impl Button {
    /// All of them, in the order of the browsers' “standard gamepad”.
    pub const ALL: [Self; 16] = [
        Self::South,
        Self::East,
        Self::West,
        Self::North,
        Self::LeftShoulder,
        Self::RightShoulder,
        Self::LeftTrigger,
        Self::RightTrigger,
        Self::Select,
        Self::Start,
        Self::LeftStick,
        Self::RightStick,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
    ];
}

/// Whose names and signs are on the buttons.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    /// A, B, X and Y with A at the bottom, as on most controllers.
    #[default]
    Xbox,
    /// Cross, circle, square and triangle.
    Playstation,
    /// A, B, X and Y with A at the right.
    Nintendo,
}

impl Family {
    /// The family of a controller that calls itself `name`, by the number its
    /// maker has for USB if the system knows it. Browsers write the number
    /// into the name.
    pub fn of(name: &str, vendor: Option<u16>) -> Self {
        let name = name.to_ascii_lowercase();
        let made_by =
            |number: u16| vendor == Some(number) || name.contains(&format!("vendor: {number:04x}"));
        let called = |names: &[&str]| names.iter().any(|part| name.contains(part));
        if made_by(0x054c) || called(&["dualsense", "dualshock", "playstation", "sony"]) {
            Self::Playstation
        } else if made_by(0x057e) || called(&["nintendo", "joy-con", "switch"]) {
            Self::Nintendo
        } else {
            Self::Xbox
        }
    }
}
