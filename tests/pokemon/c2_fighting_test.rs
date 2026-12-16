use deckgym::{
    actions::Action,
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

/// Machop's Training attaches a [F] Energy from the Energy Zone to itself.
#[test]
fn test_machop_training_attaches_fighting_energy_to_self() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2050Machop).with_energy(vec![EnergyType::Fighting])],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );

    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::C2050Machop, 0),
        is_stack: false,
    });
    game.play_until_stable();

    let state = game.get_state_clone();
    let machop_energy = &state.in_play_pokemon[0][0]
        .as_ref()
        .unwrap()
        .attached_energy;
    assert_eq!(
        machop_energy,
        &vec![EnergyType::Fighting, EnergyType::Fighting]
    );
}
