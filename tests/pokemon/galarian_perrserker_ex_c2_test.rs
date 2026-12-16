use deckgym::{
    actions::Action,
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_initialized_game},
};

/// Galarian Perrserker ex - Scritch-Scratch Nails: 70 damage, "Flip 2 coins. For each heads,
/// discard a random Energy from your opponent's Active Pokémon." Returns the number of Energy
/// discarded in each seeded run, checking the damage on the way.
fn run(seed: u64, defender_energy: usize) -> usize {
    let mut game = get_initialized_game(seed);
    let mut state = game.get_state_clone();
    state.current_player = 0;
    state.turn_count = 1;
    state.set_board(
        vec![PlayedCard::from_id(CardId::C2070GalarianPerrserkerEx)
            .with_energy(vec![EnergyType::Metal, EnergyType::Colorless])],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)
            .with_energy(vec![EnergyType::Grass; defender_energy])],
    );
    game.set_state(state);
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::C2070GalarianPerrserkerEx, 0),
        is_stack: false,
    });
    game.play_until_stable();
    let state = game.get_state_clone();
    // Damage is always dealt, regardless of the coin flips.
    assert_eq!(
        state.get_active(1).get_remaining_hp(),
        150 - 70,
        "seed {seed}"
    );
    let left = state.get_active(1).attached_energy.len();
    assert_eq!(state.discard_energies[1].len(), defender_energy - left);
    defender_energy - left
}

#[test]
fn test_scritch_scratch_nails_discards_zero_one_or_two() {
    let mut seen = [false; 3];
    for seed in 0..100 {
        seen[run(seed, 3)] = true;
    }
    assert_eq!(seen, [true; 3], "expected 0, 1 and 2 heads outcomes");
}

#[test]
fn test_scritch_scratch_nails_with_fewer_energy_than_heads() {
    let mut seen = [false; 2];
    for seed in 0..100 {
        let discarded = run(seed, 1);
        assert!(discarded <= 1);
        seen[discarded] = true;
    }
    assert_eq!(seen, [true; 2]);
    for seed in 0..20 {
        assert_eq!(run(seed, 0), 0);
    }
}
