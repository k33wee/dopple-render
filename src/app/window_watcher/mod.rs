mod dispatch_output;
mod dispatch_registry;
mod dispatch_toplevel;
mod spawn;
mod state;
mod types;

pub use spawn::spawn_watcher;
pub use types::{PointerTargetMode, Rect, TrackedWindow, WatcherData, WindowGeometry};
