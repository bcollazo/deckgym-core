use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

/// Kingdra - Aqua Burst: 30 damage for each [W] Energy attached to this Pokémon.
#[test]
fn test_kingdra_aqua_burst_counts_only_water_energy() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2019Kingdra).with_energy(vec![
            EnergyType::Water,
            EnergyType::Water,
            EnergyType::Water,
            EnergyType::Fire,
        ])],
        vec![PlayedCard::from_id(CardId::B4197WailordEx)],
    );
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::C2019Kingdra, 0),
        is_stack: false,
    });
    game.play_until_stable();
    let state = game.get_state_clone();
    // 250 HP Wailord ex takes 3 x 30 (the base damage is not added on top).
    assert_eq!(state.get_active(1).get_remaining_hp(), 250 - 90);
}
