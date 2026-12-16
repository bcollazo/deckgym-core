use super::*;
use deckgym::test_support::get_initialized_game_with_board;
use std::collections::HashSet;

/// Pikachu, Pikachu ex and Electabuzz are Basic [L] Pokémon.
const LIGHTNING_BASICS: [&str; 3] = ["A1 094", "A1 101", "A1 096"];

#[test]
fn canari_puts_two_random_basic_lightning_pokemon_into_hand_for_both_printings() {
    let mut seen = HashSet::new();
    for supporter in [CardId::C2085Canari, CardId::C2106Canari] {
        for seed in 0..30 {
            let mut g = get_initialized_game_with_board(
                seed,
                0,
                3,
                vec![pokemon("A1 001")],
                vec![pokemon("A1 211")],
            );
            let mut s = g.get_state_clone();
            let mut deck: Vec<Card> = LIGHTNING_BASICS
                .iter()
                .map(|id| get_card_by_enum(CardId::from_card_id(id).unwrap()))
                .collect();
            let basic_lightning = deck.clone();
            // Distractors: a non-[L] Basic, an [L] Stage 1 and a Trainer.
            deck.push(get_card_by_enum(CardId::A1001Bulbasaur));
            deck.push(get_card_by_enum(CardId::from_card_id("A1 098").unwrap()));
            deck.push(get_card_by_enum(CardId::PA001Potion));
            s.decks[0].cards = deck;
            g.set_state(s);
            play(&mut g, supporter);
            let s = g.get_state_clone();
            assert_eq!(s.hands[0].len(), 2);
            assert_eq!(s.decks[0].cards.len(), 4);
            assert!(s.hands[0].iter().all(|c| basic_lightning.contains(c)));
            assert_ne!(s.hands[0][0], s.hands[0][1]);
            let mut ids: Vec<_> = s.hands[0].iter().map(|c| c.get_id()).collect();
            ids.sort();
            seen.insert(ids);
        }
    }
    assert_eq!(seen.len(), 3, "every pair of eligible cards is reachable");
}

#[test]
fn canari_takes_what_exists_and_is_playable_with_no_eligible_cards() {
    let mut g = board(vec![pokemon("A1 001")]);
    let mut s = g.get_state_clone();
    s.decks[0].cards = vec![
        get_card_by_enum(CardId::A1094Pikachu),
        get_card_by_enum(CardId::A1001Bulbasaur),
    ];
    g.set_state(s);
    play(&mut g, CardId::C2085Canari);
    let s = g.get_state_clone();
    assert_eq!(s.hands[0], vec![get_card_by_enum(CardId::A1094Pikachu)]);
    assert_eq!(s.decks[0].cards.len(), 1);

    let mut g = board(vec![pokemon("A1 001")]);
    let mut s = g.get_state_clone();
    s.decks[0].cards = vec![get_card_by_enum(CardId::A1001Bulbasaur)];
    g.set_state(s);
    play(&mut g, CardId::C2106Canari);
    let s = g.get_state_clone();
    assert!(s.hands[0].is_empty());
    assert_eq!(s.decks[0].cards.len(), 1);
}
