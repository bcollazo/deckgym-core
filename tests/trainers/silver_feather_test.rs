use deckgym::{
    actions::SimpleAction,
    card_ids::CardId,
    models::{Card, EnergyType, PlayedCard},
    test_support::{get_test_game_with_board, play_trainer, trainer_from_id},
};

fn can_play(game: &deckgym::Game<'static>, card_id: CardId) -> bool {
    let mut state = game.get_state_clone();
    state.hands[0] = vec![Card::Trainer(trainer_from_id(card_id))];
    let (_, actions) = state.generate_possible_actions();
    actions
        .iter()
        .any(|a| matches!(a.action, SimpleAction::Play { .. }))
}

#[test]
fn test_silver_feather_attaches_two_water_energy_to_active_lugia_ex() {
    for card_id in [CardId::C2083SilverFeather, CardId::C2099SilverFeather] {
        let mut game = get_test_game_with_board(
            vec![PlayedCard::from_id(CardId::C2079LugiaEx)],
            vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        );
        let mut state = game.get_state_clone();
        state.discard_energies[0] = vec![
            EnergyType::Water,
            EnergyType::Fire,
            EnergyType::Water,
            EnergyType::Water,
        ];
        state.hands[0] = vec![Card::Trainer(trainer_from_id(card_id))];
        game.set_state(state);

        play_trainer(&mut game, 0, trainer_from_id(card_id));

        let state = game.get_state_clone();
        assert_eq!(
            state.get_active(0).attached_energy,
            vec![EnergyType::Water, EnergyType::Water],
            "{card_id:?}"
        );
        assert_eq!(
            state.discard_energies[0],
            vec![EnergyType::Fire, EnergyType::Water],
            "{card_id:?}"
        );
    }
}

#[test]
fn test_silver_feather_attaches_only_one_with_a_single_water_in_discard() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2079LugiaEx)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    let mut state = game.get_state_clone();
    state.discard_energies[0] = vec![EnergyType::Water, EnergyType::Fire];
    state.hands[0] = vec![Card::Trainer(trainer_from_id(CardId::C2083SilverFeather))];
    game.set_state(state);

    play_trainer(&mut game, 0, trainer_from_id(CardId::C2083SilverFeather));

    assert_eq!(
        game.get_state_clone().get_active(0).attached_energy,
        vec![EnergyType::Water]
    );
}

#[test]
fn test_silver_feather_needs_active_lugia_ex_and_water_in_discard() {
    // Lugia ex on the Bench only: not playable.
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur),
            PlayedCard::from_id(CardId::C2079LugiaEx),
        ],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    let mut state = game.get_state_clone();
    state.discard_energies[0] = vec![EnergyType::Water, EnergyType::Water];
    game.set_state(state);
    assert!(!can_play(&game, CardId::C2083SilverFeather));

    // Active Lugia ex but no [W] Energy in the discard pile: not playable.
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2079LugiaEx)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    let mut state = game.get_state_clone();
    state.discard_energies[0] = vec![EnergyType::Fire];
    game.set_state(state);
    assert!(!can_play(&game, CardId::C2083SilverFeather));

    // Active Lugia ex and [W] in the discard pile: playable.
    let mut state = game.get_state_clone();
    state.discard_energies[0] = vec![EnergyType::Water];
    game.set_state(state);
    assert!(can_play(&game, CardId::C2083SilverFeather));
}
