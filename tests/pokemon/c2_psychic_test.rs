use deckgym::{
    actions::Action,
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

const SNORLAX_HP: u32 = 150;

fn attack(game: &mut deckgym::Game, id: CardId) {
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(id, 0),
        is_stack: false,
    });
}

/// Togekiss - Cheering Tailwind: Basic Pokémon attacks do +30 to the opponent's Active Pokémon.
#[test]
fn test_togekiss_cheering_tailwind_boosts_basic_attackers() {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur)
                .with_energy(vec![EnergyType::Grass, EnergyType::Colorless]),
            PlayedCard::from_id(CardId::C2041Togekiss),
        ],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    attack(&mut game, CardId::A1001Bulbasaur);
    // Vine Whip does 40; +30 from Togekiss on the Bench.
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        SNORLAX_HP - 70
    );
}

#[test]
fn test_togekiss_cheering_tailwind_does_not_boost_evolved_attackers() {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::C2093Togekiss)
                .with_energy(vec![EnergyType::Colorless, EnergyType::Colorless]),
            PlayedCard::from_id(CardId::C2041Togekiss),
        ],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    attack(&mut game, CardId::C2093Togekiss);
    // Speed Wing does 60; Togekiss is Stage 2, so no boost.
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        SNORLAX_HP - 60
    );
}

#[test]
fn test_togekiss_cheering_tailwind_does_not_stack_without_togekiss() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)
            .with_energy(vec![EnergyType::Grass, EnergyType::Colorless])],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    attack(&mut game, CardId::A1001Bulbasaur);
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        SNORLAX_HP - 40
    );
}
