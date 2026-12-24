//! Spine models for Kuroko.
//!
//! What computes them are the Spine Runtimes, by way of the crate
//! `rusty_spine`. They are not open source and not a part of Kuroko. The Spine
//! Runtimes License lets you put them into a product if each of its users has a
//! Spine Editor licence, or if you have one yourself under whose terms you
//! give the product to others; and it asks you to hand on its notice. So this
//! crate is empty unless its feature `runtime` is on, which nothing in Kuroko
//! turns on by itself. Read the licence before you do:
//! <https://esotericsoftware.com/spine-runtimes-license>.
//!
//! It opens skeletons of Spine 4.2: a `.skel` or a `.json`, with an `.atlas` of
//! the same name and its pictures in the same folder.

#[cfg(feature = "runtime")]
mod model;

#[cfg(feature = "runtime")]
pub use model::Spine;
