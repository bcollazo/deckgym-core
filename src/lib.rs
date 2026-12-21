pub mod actions;
pub mod card_ids;
pub mod card_logic;
pub mod card_validation;
pub mod combinatorics;
pub mod data_exporter;
pub mod database;
pub mod deck;
pub mod effects;
pub mod example_utils;
pub mod game;
pub mod gameplay_stats_collector;
mod hooks;
pub mod models;
pub mod move_generation;
pub mod optimize;
pub mod perf_watch;
pub mod players;
pub mod replay;
pub mod simulate;
pub mod simulation_event_handler;
pub mod stadiums;
pub mod state;
pub mod temp_deck;
pub mod tools;
pub mod trainer_identity;

pub mod test_support;

/// The engine's version, from Cargo.toml. The Release workflow bumps it on
/// every release, so it names the release this build came from.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use deck::Deck;
pub use game::Game;
pub use hooks::to_playable_card;
pub use move_generation::generate_possible_trainer_actions;
pub use optimize::{
    cli_optimize, optimize, optimize_with_configs, EnemyDeckConfig, OptimizationConfig,
    ParallelConfig, SimulationConfig,
};
pub use simulate::{play, simulate, PlayConfig, PlayResult, Simulation, SimulationCallbacks};
pub use simulation_event_handler::ComputedStats;
pub use state::State;

#[cfg(feature = "python")]
pub mod python_bindings;

#[cfg(feature = "tui")]
pub mod tui;

#[cfg(feature = "python")]
use pyo3::prelude::*;
#[cfg(feature = "python")]
use pyo3::types::PyModule;

#[cfg(feature = "python")]
#[pymodule]
fn deckgym(py: Python, m: &Bound<'_, PyModule>) -> PyResult<()> {
    python_bindings::deckgym(py, m)
}
