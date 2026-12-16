use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    models::PlayedCard,
    test_support::get_test_game_with_board,
};

const VENOMOTHS: [CardId; 3] = [
    CardId::C2005Venomoth,
    CardId::C2118Venomoth,
    CardId::PC014Venomoth,
];

fn use_ability_action(in_play_idx: usize) -> Action {
    Action {
        actor: 0,
        action: SimpleAction::UseAbility { in_play_idx },
        is_stack: false,
    }
}

/// Stinging Scales does 10 damage to each opposing Pokémon that already has damage on it, and
/// leaves undamaged ones alone.
#[test]
fn test_venomoth_stinging_scales_only_hits_damaged_pokemon() {
    for card_id in VENOMOTHS {
        let mut game = get_test_game_with_board(
            vec![PlayedCard::from_id(card_id)],
            vec![
                PlayedCard::from_id(CardId::A1211Snorlax).with_damage(20),
                PlayedCard::from_id(CardId::A1001Bulbasaur),
                PlayedCard::from_id(CardId::A1053Squirtle).with_damage(10),
            ],
        );

        game.apply_action(&use_ability_action(0));
        game.play_until_stable();

        let state = game.get_state_clone();
        assert_eq!(state.get_active(1).get_remaining_hp(), 120, "{card_id:?}");
        assert_eq!(
            state.in_play_pokemon[1][1]
                .as_ref()
                .unwrap()
                .get_remaining_hp(),
            70,
            "undamaged Pokemon must not be hit"
        );
        assert_eq!(
            state.in_play_pokemon[1][2]
                .as_ref()
                .unwrap()
                .get_remaining_hp(),
            40,
            "{card_id:?}"
        );
    }
}

/// The Ability is once per turn and is not offered when no opposing Pokémon is damaged.
#[test]
fn test_venomoth_stinging_scales_availability() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2005Venomoth)],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    let (_, actions) = game.get_state_clone().generate_possible_actions();
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a.action, SimpleAction::UseAbility { .. })),
        "no damaged opposing Pokemon, so the Ability should not be offered"
    );

    let mut state = game.get_state_clone();
    state.in_play_pokemon[1][0] = Some(PlayedCard::from_id(CardId::A1211Snorlax).with_damage(10));
    game.set_state(state);
    let (_, actions) = game.get_state_clone().generate_possible_actions();
    assert!(actions
        .iter()
        .any(|a| matches!(a.action, SimpleAction::UseAbility { in_play_idx: 0 })));

    game.apply_action(&use_ability_action(0));
    game.play_until_stable();
    let (_, actions) = game.get_state_clone().generate_possible_actions();
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a.action, SimpleAction::UseAbility { .. })),
        "Stinging Scales can only be used once per turn"
    );
}

/// A damaged Benched Pokémon that drops to 0 HP is Knocked Out and awards a point.
#[test]
fn test_venomoth_stinging_scales_can_knock_out_a_damaged_bench_pokemon() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2005Venomoth)],
        vec![
            PlayedCard::from_id(CardId::A1211Snorlax),
            PlayedCard::from_id(CardId::A1001Bulbasaur).with_damage(60),
        ],
    );

    game.apply_action(&use_ability_action(0));
    game.play_until_stable();

    let state = game.get_state_clone();
    assert!(state.in_play_pokemon[1][1].is_none());
    assert_eq!(state.points[0], 1);
}
