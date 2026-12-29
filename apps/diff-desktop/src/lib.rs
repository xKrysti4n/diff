pub mod data;
pub mod models;
pub mod service_client;
pub mod shell;
pub mod tray;
pub mod updater;
pub mod views;

// Re-export extracted shared crates at their Stage 1 paths so existing tests & callers
// continue compiling seamlessly.
pub use diff_graphics::{image_cache, regions, rift_scene};
pub use diff_ui::{assets, components, theme};
