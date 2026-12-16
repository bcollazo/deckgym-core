use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    database::get_card_by_enum,
    models::PlayedCard,
    test_support::get_test_game_with_board,
    Game,
};

/// Lugia ex has 150 HP, enough to survive the hits below.
const BIG_HP: u32 = 150;

fn board_with_bomb_holder() -> Game<'static> {
    get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2079LugiaEx)],
        vec![PlayedCard::from_id(CardId::C2079LugiaEx)
            .with_tool(get_card_by_enum(CardId::C2084GiantBomb))],
    )
}

fn hit(game: &mut Game<'static>, damage: u32, target_idx: usize) {
    game.apply_action(&Action {
        actor: 0,
        action: SimpleAction::ApplyDamage {
            attacking_ref: (0, 0),
            targets: vec![(damage, 1, target_idx)],
            is_from_active_attack: true,
        },
        is_stack: false,
    });
}

#[test]
fn test_giant_bomb_hits_attacker_for_80_after_120_damage() {
    let mut game = board_with_bomb_holder();
    hit(&mut game, 120, 0);
    let state = game.get_state_clone();
    assert_eq!(state.get_active(1).get_remaining_hp(), BIG_HP - 120);
    assert_eq!(state.get_active(0).get_remaining_hp(), BIG_HP - 80);
}

#[test]
fn test_giant_bomb_does_not_trigger_below_120_damage() {
    let mut game = board_with_bomb_holder();
    hit(&mut game, 110, 0);
    let state = game.get_state_clone();
    assert_eq!(state.get_active(1).get_remaining_hp(), BIG_HP - 110);
    assert_eq!(state.get_active(0).get_remaining_hp(), BIG_HP);
}

#[test]
fn test_giant_bomb_does_not_trigger_from_non_attack_damage() {
    let mut game = board_with_bomb_holder();
    game.apply_action(&Action {
        actor: 0,
        action: SimpleAction::ApplyDamage {
            attacking_ref: (0, 0),
            targets: vec![(120, 1, 0)],
            is_from_active_attack: false,
        },
        is_stack: false,
    });
    let state = game.get_state_clone();
    assert_eq!(state.get_active(0).get_remaining_hp(), BIG_HP);
}

#[test]
fn test_giant_bomb_does_not_trigger_on_the_bench() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2079LugiaEx)],
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur),
            PlayedCard::from_id(CardId::C2079LugiaEx)
                .with_tool(get_card_by_enum(CardId::C2084GiantBomb)),
        ],
    );
    hit(&mut game, 130, 1);
    let state = game.get_state_clone();
    assert_eq!(state.get_active(0).get_remaining_hp(), BIG_HP);
}

#[test]
fn test_giant_bomb_is_discarded_at_the_end_of_the_opponents_turn() {
    let mut game = board_with_bomb_holder();

    // The holder's owner (player 1) ending their own turn keeps the Tool.
    let mut state = game.get_state_clone();
    state.current_player = 1;
    game.set_state(state);
    game.apply_action(&Action {
        actor: 1,
        action: SimpleAction::EndTurn,
        is_stack: false,
    });
    assert!(game.get_state_clone().get_active(1).has_tool_attached());

    // The opponent (player 0) ending their turn discards it, whether or not it was used.
    let mut state = game.get_state_clone();
    state.current_player = 0;
    game.set_state(state);
    game.apply_action(&Action {
        actor: 0,
        action: SimpleAction::EndTurn,
        is_stack: false,
    });
    let state = game.get_state_clone();
    assert!(!state.get_active(1).has_tool_attached());
    assert_eq!(state.discard_piles[1].len(), 1);
}
