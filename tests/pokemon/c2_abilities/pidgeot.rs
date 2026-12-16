use deckgym::{card_ids::CardId, models::PlayedCard, test_support::get_test_game_with_board, Game};

use super::{offers_ability, use_ability};

fn game_with_two_benched_pidgeot() -> Game<'static> {
    get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur),
            PlayedCard::from_id(CardId::C2078Pidgeot),
            PlayedCard::from_id(CardId::C2078Pidgeot),
        ],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    )
}

#[test]
fn mach_draw_draws_a_card_once_per_turn_for_each_pidgeot() {
    let mut game = game_with_two_benched_pidgeot();
    let before = game.get_state_clone();
    assert!(offers_ability(&game, 1));

    use_ability(&mut game, 1);

    let after = game.get_state_clone();
    assert_eq!(after.hands[0].len(), before.hands[0].len() + 1);
    assert_eq!(after.decks[0].cards.len(), before.decks[0].cards.len() - 1);
    assert_eq!(after.hands[1].len(), before.hands[1].len());
    assert!(!offers_ability(&game, 1));
    assert!(offers_ability(&game, 2));

    use_ability(&mut game, 2);

    let after = game.get_state_clone();
    assert_eq!(after.hands[0].len(), before.hands[0].len() + 2);
    assert!(!offers_ability(&game, 2));
}

#[test]
fn mach_draw_is_not_offered_with_an_empty_deck() {
    let mut game = game_with_two_benched_pidgeot();
    let mut state = game.get_state_clone();
    state.decks[0].cards.clear();
    game.set_state(state);

    assert!(!offers_ability(&game, 1));
}
