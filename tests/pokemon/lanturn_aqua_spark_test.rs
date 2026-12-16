use deckgym::{
    actions::Action,
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_initialized_game},
};

fn aqua_spark_damage(energy: Vec<EnergyType>) -> u32 {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();
    state.current_player = 0;
    state.turn_count = 3;
    state.set_board(
        vec![PlayedCard::from_id(CardId::C2032Lanturn).with_energy(energy)],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    game.set_state(state);
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::C2032Lanturn, 0),
        is_stack: false,
    });
    game.play_until_stable();
    let state = game.get_state_clone();
    150 - state.get_active(1).get_remaining_hp()
}

#[test]
fn test_aqua_spark_extra_damage_with_water_energy() {
    let damage = aqua_spark_damage(vec![
        EnergyType::Lightning,
        EnergyType::Water,
        EnergyType::Colorless,
    ]);
    assert_eq!(damage, 120);
}

#[test]
fn test_aqua_spark_base_damage_without_water_energy() {
    let damage = aqua_spark_damage(vec![
        EnergyType::Lightning,
        EnergyType::Colorless,
        EnergyType::Colorless,
    ]);
    assert_eq!(damage, 60);
}
