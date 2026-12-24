//! The expectiminimax player plays the turn's one Supporter at the right moment of the turn.

use deckgym::{
    actions::SimpleAction,
    card_ids::CardId,
    database::get_card_by_enum,
    models::{Card, EnergyType, PlayedCard},
    players::{baseline_value_function, ExpectiMiniMaxPlayer, Player, Tactics},
    test_support::{get_test_game_with_board, load_test_decks},
    Game,
};

fn bulbasaur() -> PlayedCard {
    PlayedCard::from_id(CardId::A1001Bulbasaur)
}

/// Player 0 is to move with `hand` and a Grass Energy to attach; player 1 holds
/// `opponent_hand_size` cards.
fn game_with(
    boards: [Vec<PlayedCard>; 2],
    hand: &[CardId],
    opponent_hand_size: usize,
    seed: u64,
) -> Game<'static> {
    let [board, opponent_board] = boards;
    let mut state = get_test_game_with_board(board, opponent_board).get_state_clone();
    state.hands[0] = hand.iter().map(|&id| get_card_by_enum(id)).collect();
    state.hands[1] = vec![get_card_by_enum(CardId::A1002Ivysaur); opponent_hand_size];
    state.energy_zone[0].current = Some(EnergyType::Grass);
    let (deck_a, deck_b) = load_test_decks();
    let players = [deck_a, deck_b]
        .into_iter()
        .map(|deck| {
            Box::new(ExpectiMiniMaxPlayer {
                deck,
                max_depth: 3,
                write_debug_trees: false,
                value_function: Box::new(baseline_value_function),
                tactics: Tactics::ALL,
            }) as Box<dyn Player>
        })
        .collect();
    Game::from_state(state, players, seed)
}

fn game_with_hand(hand: &[CardId], opponent_hand_size: usize, seed: u64) -> Game<'static> {
    let boards = [vec![bulbasaur()], vec![bulbasaur()]];
    game_with(boards, hand, opponent_hand_size, seed)
}

/// Plays player 0's turn. Returns the hand Copycat was played from, if it was played.
fn hand_at_copycat(game: &mut Game<'static>) -> Option<Vec<String>> {
    loop {
        let before = game.get_state_clone();
        if game.is_game_over() || before.current_player != 0 {
            return None;
        }
        if let SimpleAction::Play { trainer_card } = game.play_tick().action {
            if trainer_card.name == "Copycat" {
                return Some(before.hands[0].iter().map(Card::get_name).collect());
            }
        }
    }
}

#[test]
fn copycat_waits_until_the_playable_cards_are_down() {
    let hand = [
        CardId::B1225Copycat,
        CardId::A1001Bulbasaur,
        CardId::A1033Charmander,
        CardId::PA005PokeBall,
    ];
    for seed in 0..20 {
        let left = hand_at_copycat(&mut game_with_hand(&hand, 7, seed)).expect("Copycat is played");
        for name in ["Bulbasaur", "Charmander", "Poké Ball"] {
            let extra_from_ball = usize::from(name == "Bulbasaur");
            let count = left.iter().filter(|n| *n == name).count();
            assert!(
                count <= extra_from_ball,
                "seed {seed}: shuffled away {left:?}"
            );
        }
    }
}

#[test]
fn copycat_reprint_is_played_when_it_nets_cards() {
    for seed in 0..20 {
        let mut game = game_with_hand(&[CardId::B4b424Copycat], 4, seed);
        assert!(hand_at_copycat(&mut game).is_some(), "seed {seed}");
    }
}

#[test]
fn copycat_is_kept_when_it_would_shrink_the_hand() {
    let hand = [
        CardId::B1225Copycat,
        CardId::A1003Venusaur,
        CardId::A1003Venusaur,
        CardId::A1003Venusaur,
    ];
    for seed in 0..20 {
        assert_eq!(hand_at_copycat(&mut game_with_hand(&hand, 0, seed)), None);
    }
}
