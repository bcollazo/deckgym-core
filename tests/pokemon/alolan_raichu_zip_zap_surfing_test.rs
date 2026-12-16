use deckgym::{
    actions::Action,
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_initialized_game},
};

fn run(card: CardId, moved: bool) -> (u32, bool) {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();
    state.current_player = 0;
    state.turn_count = 3;
    let mut raichu = PlayedCard::from_id(card).with_energy(vec![EnergyType::Lightning; 3]);
    raichu.moved_to_active_this_turn = moved;
    state.set_board(
        vec![raichu],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    game.set_state(state);
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(card, 0),
        is_stack: false,
    });
    game.play_until_stable();
    let state = game.get_state_clone();
    let target = state.get_active(1);
    (150 - target.get_remaining_hp(), target.is_paralyzed())
}

#[test]
fn test_zip_zap_surfing_paralyzes_if_moved_from_bench() {
    for card in [CardId::C2030AlolanRaichu, CardId::C2115AlolanRaichu] {
        assert_eq!(run(card, true), (80, true));
    }
}

#[test]
fn test_zip_zap_surfing_no_paralysis_otherwise() {
    for card in [CardId::C2030AlolanRaichu, CardId::C2115AlolanRaichu] {
        assert_eq!(run(card, false), (80, false));
    }
}
