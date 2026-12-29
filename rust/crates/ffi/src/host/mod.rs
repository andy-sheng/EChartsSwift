//! What every host needs between its platform and the core: the animation loop, and the translation of
//! its input into the event sequence a browser would send. Ported from `Sources/RenderCore/Host`,
//! which is hand-written, not a translation of upstream.

#[path = "animation_loop.rs"]
mod animation_loop;
#[path = "handler_proxy.rs"]
mod handler_proxy;
#[path = "pointer_input.rs"]
mod pointer_input;

pub use animation_loop::{AnimationLoop, FrameClock};
pub use handler_proxy::HostHandlerProxy;
pub use pointer_input::{Button, PointerInput, Sample, TouchPhase, TouchSample};
