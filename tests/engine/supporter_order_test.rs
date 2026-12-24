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

/// Plays player 0's turn. Returns what player 0 did, in order.
fn play_turn(game: &mut Game<'static>) -> Vec<SimpleAction> {
    let mut actions = vec![];
    while !game.is_game_over() && game.get_state_clone().current_player == 0 {
        let action = game.play_tick();
        if action.actor == 0 {
            actions.push(action.action);
        }
    }
    actions
}

/// When in the turn the Trainer called `name` was played.
fn when_played(actions: &[SimpleAction], name: &str) -> Option<usize> {
    actions.iter().position(
        |action| matches!(action, SimpleAction::Play { trainer_card } if trainer_card.name == name),
    )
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

#[test]
fn sabrina_is_kept_when_the_opponent_would_promote_something_better() {
    let ready = bulbasaur().with_energy(vec![EnergyType::Grass, EnergyType::Grass]);
    for seed in 0..20 {
        let boards = [vec![bulbasaur()], vec![bulbasaur(), ready.clone()]];
        let actions = play_turn(&mut game_with(boards, &[CardId::A1225Sabrina], 3, seed));
        assert_eq!(when_played(&actions, "Sabrina"), None, "seed {seed}");
    }
}

#[test]
fn sabrina_does_not_send_away_a_pokemon_about_to_be_knocked_out() {
    // One more Energy and Vine Whip's 40 knocks out the Active Bulbasaur
    let attacker = bulbasaur().with_energy(vec![EnergyType::Grass]);
    let ready = bulbasaur().with_energy(vec![EnergyType::Grass, EnergyType::Grass]);
    for seed in 0..20 {
        let boards = [
            vec![attacker.clone()],
            vec![ready.clone().with_damage(40), bulbasaur()],
        ];
        let mut game = game_with(boards, &[CardId::A1225Sabrina], 3, seed);
        let actions = play_turn(&mut game);
        assert_eq!(
            game.get_state_clone().points[0],
            1,
            "seed {seed}: {actions:?}"
        );
    }
}

#[test]
fn greninja_damages_the_pokemon_that_cyrus_then_brings_up_for_the_knockout() {
    // Vine Whip does 40: the Charmander on the Bench is in reach only after Water Shuriken's 20,
    // and Cyrus can only bring it up once it has that damage.
    let attacker = bulbasaur().with_energy(vec![EnergyType::Grass, EnergyType::Grass]);
    let greninja = PlayedCard::from_id(CardId::A1089Greninja);
    let ivysaur = PlayedCard::from_id(CardId::A1002Ivysaur).with_damage(10);
    let charmander = PlayedCard::from_id(CardId::A1033Charmander);
    for seed in 0..20 {
        let boards = [
            vec![attacker.clone(), greninja.clone()],
            vec![bulbasaur(), ivysaur.clone(), charmander.clone()],
        ];
        let mut game = game_with(boards, &[CardId::A2150Cyrus], 3, seed);
        let actions = play_turn(&mut game);
        assert_eq!(
            game.get_state_clone().points[0],
            1,
            "seed {seed}: {actions:?}"
        );
    }
}
