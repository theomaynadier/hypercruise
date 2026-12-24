//! Interface egui d'Hypercruise, partagée entre le bureau et Android.

mod app;
pub mod engine;
mod glyphs;
mod icons;
pub mod maps;
mod mascot;
mod navigation;
pub mod places;
pub mod platform;
mod recorder;
mod store;
mod theme;
mod traffic;
mod update;

pub use app::App;
