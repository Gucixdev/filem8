//! Disk usage, in three independent parts: `scan` walks a folder into a `Node` tree (on whatever thread the caller
//! likes, with progress and cancel), `treemap` lays sizes out as tiles, `bubbles` as circles. Nothing here draws or
//! knows about a window.
pub mod bubbles;
pub mod cache;
mod scan;
pub mod treemap;

pub use scan::{scan, Node, Opts, Progress};

/// A rectangle in the layout's own units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// A circle: centre and radius.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Circle {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}
