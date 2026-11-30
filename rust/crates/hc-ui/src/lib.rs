//! Interface egui d'Hypercruise, partagée entre le bureau et Android.

mod app;
pub mod engine;
mod icons;
mod navigation;
pub mod places;
pub mod platform;
mod store;
mod theme;

pub use app::App;
