//! `Simulation` with a fixed seed: game `i` of a run plays `seed + i`, so the whole run can be
//! reproduced without every game starting from the same deal.

use deckgym::{
    players::PlayerCode,
    state::GameOutcome,
    test_support::{init_random_players, load_test_decks},
    Game, Simulation,
};

const SEED: u64 = 42;
const NUM_GAMES: u32 = 40;

fn run_seeded(parallel: bool) -> Vec<Option<GameOutcome>> {
    let (deck_a, deck_b) = load_test_decks();
    Simulation::new_with_decks(
        deck_a,
        deck_b,
        vec![PlayerCode::R, PlayerCode::R],
        NUM_GAMES,
        Some(SEED),
        parallel,
        None,
    )
    .expect("simulation should be created")
    .run()
}

/// What each game of the run should be: a single game played on `SEED + i`.
fn single_games() -> Vec<Option<GameOutcome>> {
    (0..u64::from(NUM_GAMES))
        .map(|i| Game::new(init_random_players(), SEED + i).play())
        .collect()
}

#[test]
fn seeded_run_gives_game_i_the_seed_plus_i() {
    let expected = single_games();
    // Guards the test itself: if all of these games ended the same way, it could not tell
    // "seed + i" from "the same seed every time".
    assert!(
        expected.iter().any(|outcome| outcome != &expected[0]),
        "pick a SEED whose games do not all end the same way"
    );
    assert_eq!(run_seeded(false), expected);
}

#[test]
fn seeded_run_is_reproducible_sequentially_and_in_parallel() {
    let first = run_seeded(false);
    assert_eq!(run_seeded(false), first);
    assert_eq!(run_seeded(true), first);
}
