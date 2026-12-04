//! Analisa Kredit backend. `modules` holds one folder per domain; `shared`
//! holds cross-domain helpers; the root modules are wiring and infrastructure.

pub mod app;
pub mod config;
pub mod error;
pub mod modules;
pub mod shared;
pub mod state;

pub use app::build as create_app;
