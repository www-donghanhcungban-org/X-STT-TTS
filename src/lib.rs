//! Self-hosted Vietnamese and English speech server for X-Studio and DHCB.

pub mod api;
pub mod audio;
pub mod compact;
pub mod config;
#[cfg(feature = "accelerated")]
pub mod ct2;
pub mod engine;
pub mod error;
pub mod models;
mod pronunciation;
pub mod serve;
pub mod sherpa;
pub mod telemetry;
pub mod tools;
pub mod vieneu;
