pub mod easing;

mod cubicEasing;
#[path = "Animation.rs"]
mod animation;
#[path = "Animator.rs"]
mod animator;
#[path = "Clip.rs"]
mod clip;

pub use animation::Animation;
pub use animator::{AnimationTarget, Animator, Track};
pub use clip::{Clip, ClipProps};
pub use cubicEasing::createCubicEasingFunc;
pub use easing::{AnimationEasing, EasingFunc};
