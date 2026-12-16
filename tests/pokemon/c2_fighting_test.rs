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

/// Machamp's Goal-Saving Chop: after it, a Knock Out on the opponent's turn earns them nothing.
fn points_after_opponent_knocks_out_machamp(machamp: CardId, use_chop: bool) -> u8 {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(machamp).with_energy(vec![
                EnergyType::Fighting,
                EnergyType::Fighting,
                EnergyType::Fighting,
                EnergyType::Colorless,
            ]),
            PlayedCard::from_id(CardId::A1001Bulbasaur),
        ],
        vec![
            PlayedCard::from_id(CardId::A1035Charizard).with_energy(vec![
                EnergyType::Fire,
                EnergyType::Fire,
                EnergyType::Colorless,
                EnergyType::Colorless,
            ]),
            PlayedCard::from_id(CardId::A1033Charmander),
        ],
    );

    if use_chop {
        game.apply_action(&Action {
            actor: 0,
            action: attack_action(machamp, 0),
            is_stack: false,
        });
        // Opponent's Charizard took 100 and survives.
        assert_eq!(game.get_state_clone().get_active(1).get_remaining_hp(), 50);
    }
    // Pass the turn to the opponent (the effect lasts through their next turn).
    let mut state = game.get_state_clone();
    state.current_player = 1;
    state.turn_count += 1;
    game.set_state(state);

    game.apply_action(&Action {
        actor: 1,
        action: attack_action(CardId::A1035Charizard, 0),
        is_stack: false,
    });
    // The attack's Knock Out is resolved on the following step.
    game.play_until_stable();
    game.get_state_clone().points[1]
}

#[test]
fn test_machamp_goal_saving_chop_denies_opponent_points_next_turn() {
    for machamp in [CardId::C2052Machamp, CardId::C2095Machamp] {
        assert_eq!(points_after_opponent_knocks_out_machamp(machamp, false), 1);
        assert_eq!(points_after_opponent_knocks_out_machamp(machamp, true), 0);
    }
}
