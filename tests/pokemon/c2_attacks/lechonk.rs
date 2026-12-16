use super::*;
use deckgym::{
    database::get_card_by_enum,
    models::Card,
    test_support::{get_initialized_game_with_board, play_trainer, trainer_from_id},
};

const LECHONK: CardId = CardId::PC022Lechonk;

fn lechonk_game(seed: u64, hand: Vec<Card>, discard_pile: Vec<Card>) -> Game<'static> {
    let mut game = get_initialized_game_with_board(
        seed,
        0,
        3,
        vec![PlayedCard::from_id(LECHONK).with_energy(vec![EnergyType::Colorless])],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    let mut state = game.get_state_clone();
    state.hands[0] = hand;
    state.discard_piles[0] = discard_pile;
    game.set_state(state);
    game
}

/// Will makes the coin heads, and is itself the only card in the discard pile by then.
#[test]
fn follow_the_scent_heads_returns_a_supporter_from_the_discard_pile() {
    let will = get_card_by_enum(CardId::A4156Will);
    let mut game = lechonk_game(0, vec![will.clone()], vec![]);
    play_trainer(&mut game, 0, trainer_from_id(CardId::A4156Will));
    assert_eq!(game.get_state_clone().discard_piles[0], vec![will.clone()]);

    attack(&mut game, LECHONK);
    let state = game.get_state_clone();
    assert_eq!(state.hands[0], vec![will]);
    assert!(state.discard_piles[0].is_empty());
    assert_eq!(state.get_active(1).get_remaining_hp(), 150);
}

#[test]
fn follow_the_scent_moves_one_card_of_any_kind_on_heads_and_none_on_tails() {
    let pokemon = get_card_by_enum(CardId::A1211Snorlax);
    let item = get_card_by_enum(CardId::A2b111PokeBall);
    let (mut tails, mut got_pokemon, mut got_item) = (0, 0, 0);
    for seed in 0..40 {
        let mut game = lechonk_game(seed, vec![], vec![pokemon.clone(), item.clone()]);
        attack(&mut game, LECHONK);
        let state = game.get_state_clone();
        let (hand, pile) = (&state.hands[0], &state.discard_piles[0]);
        if hand.is_empty() {
            assert_eq!(*pile, vec![pokemon.clone(), item.clone()]);
            tails += 1;
        } else if *hand == vec![pokemon.clone()] {
            assert_eq!(*pile, vec![item.clone()]);
            got_pokemon += 1;
        } else {
            assert_eq!(*hand, vec![item.clone()]);
            assert_eq!(*pile, vec![pokemon.clone()]);
            got_item += 1;
        }
    }
    assert!(tails > 0 && got_pokemon > 0 && got_item > 0);
}

#[test]
fn follow_the_scent_with_an_empty_discard_pile_does_nothing() {
    for seed in 0..10 {
        let mut game = lechonk_game(seed, vec![], vec![]);
        attack(&mut game, LECHONK);
        let state = game.get_state_clone();
        assert!(state.hands[0].is_empty());
        assert!(state.discard_piles[0].is_empty());
    }
}
