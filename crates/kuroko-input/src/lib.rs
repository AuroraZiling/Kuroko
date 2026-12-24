//! Game controllers for the player.
//!
//! A [`Reader`] is told what is held down on each controller and says what
//! was pressed, what repeats and which controller it was. It knows nothing of
//! the system, so it does the same on the web, where the page reads the
//! controllers, as on desktops, where [`Pads`] does.

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod desktop;
mod pad;
mod reader;

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub use crate::desktop::{Pads, PadsError};
pub use crate::{
    pad::{Button, Family},
    reader::{PadEvent, Reader, Reading},
};
