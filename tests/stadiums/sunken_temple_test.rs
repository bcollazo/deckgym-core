use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    database::get_card_by_enum,
    models::PlayedCard,
    test_support::get_test_game_with_board,
    Game,
};

fn game_with_sunken_temple() -> Game<'static> {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur),
            PlayedCard::from_id(CardId::A1001Bulbasaur),
        ],
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur),
            PlayedCard::from_id(CardId::A1001Bulbasaur),
        ],
    );
    let mut state = game.get_state_clone();
    state.active_stadium = Some(get_card_by_enum(CardId::C2088SunkenTemple));
    game.set_state(state);
    game
}

fn deal(game: &mut Game<'static>, source: usize, target: usize, idx: usize, from_attack: bool) {
    game.apply_action(&Action {
        actor: source,
        action: SimpleAction::ApplyDamage {
            attacking_ref: (source, 0),
            targets: vec![(30, target, idx)],
            is_from_active_attack: from_attack,
        },
        is_stack: false,
    });
}

fn hp(game: &Game<'static>, player: usize, idx: usize) -> u32 {
    game.get_state_clone().in_play_pokemon[player][idx]
        .as_ref()
        .unwrap()
        .get_remaining_hp()
}

#[test]
fn test_sunken_temple_prevents_opponent_damage_to_both_players_benches() {
    let mut game = game_with_sunken_temple();
    // Player 0 hits player 1's Bench; player 1 hits player 0's Bench.
    deal(&mut game, 0, 1, 1, true);
    deal(&mut game, 1, 0, 1, true);
    assert_eq!(hp(&game, 1, 1), 70);
    assert_eq!(hp(&game, 0, 1), 70);
}

#[test]
fn test_sunken_temple_prevents_ability_damage_to_the_bench() {
    let mut game = game_with_sunken_temple();
    deal(&mut game, 0, 1, 1, false);
    assert_eq!(hp(&game, 1, 1), 70);
}

#[test]
fn test_sunken_temple_does_not_protect_the_active_spot() {
    let mut game = game_with_sunken_temple();
    deal(&mut game, 0, 1, 0, true);
    assert_eq!(hp(&game, 1, 0), 40);
}

#[test]
fn test_sunken_temple_does_not_stop_a_players_own_bench_damage() {
    let mut game = game_with_sunken_temple();
    deal(&mut game, 0, 0, 1, false);
    assert_eq!(hp(&game, 0, 1), 40);
}

#[test]
fn test_bench_damage_applies_without_sunken_temple() {
    let mut game = game_with_sunken_temple();
    let mut state = game.get_state_clone();
    state.active_stadium = None;
    game.set_state(state);
    deal(&mut game, 0, 1, 1, true);
    assert_eq!(hp(&game, 1, 1), 40);
}
