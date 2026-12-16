use deckgym::{
    actions::Action,
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

/// Mega Delphox ex's Mystic Flare does 110 damage and leaves the Defending Pokémon both Burned
/// and Confused.
#[test]
fn test_mystic_flare_damages_burns_and_confuses() {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::C2014MegaDelphoxEx).with_energy(vec![
                EnergyType::Fire,
                EnergyType::Fire,
                EnergyType::Colorless,
            ]),
        ],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );

    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::C2014MegaDelphoxEx, 0),
        is_stack: false,
    });
    game.play_until_stable();

    let state = game.get_state_clone();
    let defender = state.get_active(1);
    assert_eq!(defender.get_remaining_hp(), 150 - 110);
    assert!(defender.is_burned());
    assert!(defender.is_confused());
}
