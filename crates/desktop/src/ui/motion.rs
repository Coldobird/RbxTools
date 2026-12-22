//! The stepped animations' clock, which stops with Windows' own animations
//! (`prefers-reduced-motion: reduce`).

use crate::{app::now_ms, platform::window::animations_enabled};

/// The step a looping animation of `steps` steps, `every` ms each, is at;
/// `None` while animations are off.
pub fn step(every: u64, steps: u64) -> Option<u64> {
    animations_enabled().then(|| now_ms() / every % steps)
}

/// When an animation stepping `every` ms next changes.
pub fn next_step(every: u64) -> Option<u64> {
    animations_enabled().then(|| (now_ms() / every + 1) * every)
}
