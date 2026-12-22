//! In-app Tips: "A player can only have up to 10 cards in their hand." The game's messages say what
//! happens to a card that doesn't fit: "Hand full; unable to draw cards" and "Hand full; unable to
//! return card". It stays where it is: in the deck, in the discard pile or in play. A Pokémon goes
//! back to the hand with the cards it evolved from, so it stays in play if they don't all fit.

use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    database::get_card_by_enum,
    models::{Card, EnergyType, PlayedCard},
    players::{create_players, PlayerCode},
    test_support::{attack_action, get_initialized_game_with_board, play_trainer, trainer_from_id},
    Deck, Game, State,
};

fn cards(ids: &[CardId]) -> Vec<Card> {
    ids.iter().map(|id| get_card_by_enum(*id)).collect()
}

fn pokemon(id: CardId) -> PlayedCard {
    PlayedCard::from_id(id).with_energy(vec![EnergyType::Colorless; 4])
}

fn evolved(id: CardId, from: CardId) -> PlayedCard {
    let mut evolved = pokemon(id);
    evolved.cards_behind = cards(&[from]);
    evolved
}

/// Player 0's turn. Each player holds `hands[player]` Potions, and both decks are 10 Bulbasaur.
fn game_with_hands(
    seed: u64,
    board: Vec<PlayedCard>,
    opponent_board: Vec<PlayedCard>,
    hands: [usize; 2],
) -> Game<'static> {
    let mut game = get_initialized_game_with_board(seed, 0, 3, board, opponent_board);
    edit(&mut game, |state| {
        state.hands = hands.map(|size| cards(&vec![CardId::PA001Potion; size]));
        state.discard_piles = [vec![], vec![]];
        for deck in state.decks.iter_mut() {
            deck.cards = cards(&[CardId::A1001Bulbasaur; 10]);
        }
    });
    game
}

fn edit(game: &mut Game<'static>, change: impl FnOnce(&mut State)) {
    let mut state = game.get_state_clone();
    change(&mut state);
    game.set_state(state);
}

/// Player 0 plays `trainer`, holding `others` more cards.
fn play_holding(game: &mut Game<'static>, trainer: CardId, others: usize) {
    edit(game, |state| {
        state.hands[0] = cards(&vec![CardId::PA001Potion; others]);
        state.hands[0].push(get_card_by_enum(trainer));
    });
    play_trainer(game, 0, trainer_from_id(trainer));
}

fn act(game: &mut Game<'static>, action: SimpleAction) {
    game.apply_action(&Action {
        actor: 0,
        action,
        is_stack: false,
    });
}

/// Player 0 evolves their Active Pokémon from the hand and uses the Ability that this sets off.
fn evolve_and_use_ability(game: &mut Game<'static>, evolution: CardId) {
    let evolution = get_card_by_enum(evolution);
    edit(game, |state| state.hands[0].push(evolution.clone()));
    act(
        game,
        SimpleAction::Evolve {
            evolution,
            in_play_idx: 0,
            from_deck: false,
        },
    );
    act(game, SimpleAction::UseAbility { in_play_idx: 0 });
}

/// Takes the first of the choices the last action left.
fn choose_first(game: &mut Game<'static>) {
    let (_, choices) = game.get_state_clone().generate_possible_actions();
    assert!(choices[0].is_stack, "a choice should be pending");
    game.apply_action(&choices[0]);
}

fn name_in_play(state: &State, player: usize, in_play_idx: usize) -> Option<String> {
    state.in_play_pokemon[player][in_play_idx]
        .as_ref()
        .map(|pokemon| pokemon.get_name())
}

#[test]
fn test_cards_from_the_deck_stop_at_10() {
    // Sightseer finds 4 Stage 1 Pokémon, and Lisia puts 2 Basic Pokémon into the hand.
    let board = || vec![pokemon(CardId::A1211Snorlax)];
    for (trainer, in_deck, found) in [
        (CardId::B2150Sightseer, CardId::B4130Raticate, 4),
        (CardId::B1226Lisia, CardId::A1077Magikarp, 2),
    ] {
        for (others, taken) in [(9, 1), (5, found)] {
            let mut game = game_with_hands(0, board(), board(), [0, 0]);
            edit(&mut game, |state| {
                state.decks[0].cards = cards(&[in_deck; 4])
            });
            play_holding(&mut game, trainer, others);
            let state = game.get_state_clone();
            assert_eq!(state.hands[0].len(), others + taken, "{trainer:?}");
            assert_eq!(state.decks[0].cards.len(), 4 - taken, "{trainer:?}");
        }
    }
}

#[test]
fn test_treasure_collecting_shuffles_back_the_items_that_do_not_fit() {
    let mut game = game_with_hands(
        0,
        vec![pokemon(CardId::B4129Rattata)],
        vec![pokemon(CardId::A1211Snorlax)],
        [9, 0],
    );
    edit(&mut game, |state| {
        state.decks[0].cards = cards(&[CardId::PA005PokeBall; 4])
    });
    evolve_and_use_ability(&mut game, CardId::B4130Raticate);
    let state = game.get_state_clone();
    assert_eq!(state.hands[0].len(), 10);
    assert_eq!(state.decks[0].cards.len(), 3);
}

#[test]
fn test_dig_up_is_random_when_only_one_tool_fits() {
    // "You may put 2 random Pokémon Tool cards from your discard pile into your hand."
    let tools = cards(&[CardId::A2148RockyHelmet, CardId::A2147GiantCape]);
    let mut came_back = [false; 2];
    for seed in 0..20 {
        let mut game = game_with_hands(
            seed,
            vec![pokemon(CardId::B2110GalarianMeowth)],
            vec![pokemon(CardId::A1211Snorlax)],
            [9, 0],
        );
        edit(&mut game, |state| state.discard_piles[0] = tools.clone());
        evolve_and_use_ability(&mut game, CardId::B2111GalarianPerrserker);
        let state = game.get_state_clone();
        assert_eq!(state.hands[0].len(), 10);
        for (tool, came) in tools.iter().zip(&mut came_back) {
            *came |= state.hands[0].contains(tool);
        }
    }
    assert_eq!(came_back, [true; 2]);
}

#[test]
fn test_a_copied_supporter_does_not_free_a_place_in_the_hand() {
    // Smeargle's Portrait uses Serena's Choice from the opponent's hand.
    for (held, in_deck) in [(10, 10), (9, 9)] {
        let mut game = game_with_hands(
            0,
            vec![pokemon(CardId::B2130Smeargle)],
            vec![pokemon(CardId::A1211Snorlax)],
            [held, 0],
        );
        edit(&mut game, |state| {
            state.hands[1] = cards(&[CardId::C1127SerenasChoice])
        });
        act(&mut game, SimpleAction::UseAbility { in_play_idx: 0 });
        choose_first(&mut game);
        let state = game.get_state_clone();
        assert_eq!(state.hands[0].len(), 10, "{held} cards in hand");
        assert_eq!(state.decks[0].cards.len(), in_deck);
    }
}

#[test]
fn test_may_sends_back_as_many_as_came() {
    let board = || vec![pokemon(CardId::A1211Snorlax)];
    let mut game = game_with_hands(0, board(), board(), [0, 0]);
    play_holding(&mut game, CardId::B1223May, 9);
    assert_eq!(game.get_state_clone().hands[0].len(), 10);
    choose_first(&mut game);
    let state = game.get_state_clone();
    assert_eq!(state.hands[0].len(), 9);
    assert_eq!(state.decks[0].cards.len(), 10);
}

#[test]
fn test_cards_from_the_discard_pile_stop_at_10() {
    // Fisher: a [W] Pokémon for each heads of 3 coins.
    let mut fullest = 0;
    for seed in 0..40 {
        let board = || vec![pokemon(CardId::A1211Snorlax)];
        let mut game = game_with_hands(seed, board(), board(), [0, 0]);
        edit(&mut game, |state| {
            state.discard_piles[0] = cards(&[CardId::A1053Squirtle; 5])
        });
        play_holding(&mut game, CardId::A4159Fisher, 9);
        fullest = fullest.max(game.get_state_clone().hands[0].len());
    }
    assert_eq!(fullest, 10);

    // Team Rocket's Slowpoke's Scavenge: an Item, with 10 cards in hand.
    for (held, left) in [(10, 1), (9, 0)] {
        let mut game = game_with_hands(
            0,
            vec![pokemon(CardId::B4a025TeamRocketsSlowpoke)],
            vec![pokemon(CardId::A1211Snorlax)],
            [held, 0],
        );
        edit(&mut game, |state| {
            state.discard_piles[0] = cards(&[CardId::PA005PokeBall])
        });
        act(
            &mut game,
            attack_action(CardId::B4a025TeamRocketsSlowpoke, 0),
        );
        let state = game.get_state_clone();
        assert_eq!(state.hands[0].len(), 10);
        assert_eq!(state.discard_piles[0].len(), left, "{held} cards in hand");
    }
}

#[test]
fn test_ilima_leaves_a_pokemon_in_play_if_its_cards_do_not_all_fit() {
    for (others, returned) in [(9, false), (8, true)] {
        let raticate = evolved(CardId::B4130Raticate, CardId::B4129Rattata)
            .with_damage(10)
            .with_tool(get_card_by_enum(CardId::A2148RockyHelmet));
        let mut game = game_with_hands(
            0,
            vec![pokemon(CardId::A1211Snorlax), raticate],
            vec![pokemon(CardId::A1211Snorlax)],
            [0, 0],
        );
        play_holding(&mut game, CardId::A3149Ilima, others);
        choose_first(&mut game);
        let state = game.get_state_clone();
        let helmet = get_card_by_enum(CardId::A2148RockyHelmet);
        assert_eq!(state.discard_piles[0].contains(&helmet), returned);
        if returned {
            assert_eq!(state.hands[0].len(), 10);
            assert_eq!(name_in_play(&state, 0, 1), None);
            assert_eq!(state.discard_energies[0].len(), 4);
        } else {
            assert_eq!(state.hands[0].len(), 9);
            let raticate = state.in_play_pokemon[0][1].as_ref().expect("still in play");
            assert_eq!(raticate.cards_behind.len(), 1);
            assert_eq!(raticate.attached_energy.len(), 4);
        }
    }
}

#[test]
fn test_koga_leaves_weezing_active_if_its_cards_do_not_all_fit() {
    let helmet = get_card_by_enum(CardId::A2148RockyHelmet);
    for (others, returned) in [(9, false), (8, true)] {
        let weezing = evolved(CardId::A1177Weezing, CardId::A1176Koffing).with_tool(helmet.clone());
        let mut game = game_with_hands(
            0,
            vec![weezing, pokemon(CardId::A1211Snorlax)],
            vec![pokemon(CardId::A1211Snorlax)],
            [0, 0],
        );
        play_holding(&mut game, CardId::A1222Koga, others);
        let state = game.get_state_clone();
        assert_eq!(state.discard_piles[0].contains(&helmet), returned);
        if returned {
            assert_eq!(state.hands[0].len(), 10);
            assert_eq!(name_in_play(&state, 0, 0), None);
            assert_eq!(state.discard_energies[0].len(), 4);
        } else {
            assert_eq!(state.hands[0].len(), 9);
            assert_eq!(name_in_play(&state, 0, 0).as_deref(), Some("Weezing"));
            assert!(state.move_generation_stack.is_empty(), "nobody promotes");
        }
    }
}

#[test]
fn test_attacks_put_nothing_into_the_opponents_full_hand() {
    // Fan Rotom's Spin Storm returns the Active Pokémon on heads.
    let times_returned = |held: usize| {
        (0..20)
            .filter(|seed| {
                let mut game = game_with_hands(
                    *seed,
                    vec![pokemon(CardId::A2142FanRotom)],
                    vec![
                        pokemon(CardId::A1211Snorlax),
                        pokemon(CardId::A1001Bulbasaur),
                    ],
                    [0, held],
                );
                act(&mut game, attack_action(CardId::A2142FanRotom, 0));
                let state = game.get_state_clone();
                assert!(state.hands[1].len() <= 10);
                name_in_play(&state, 1, 0).is_none()
            })
            .count()
    };
    assert!(times_returned(9) > 0);
    assert_eq!(times_returned(10), 0);

    // Celebi's Temporal Leaves.
    for (held, active) in [(10, "Raticate"), (9, "Rattata")] {
        let celebi = PlayedCard::from_id(CardId::A4a006Celebi)
            .with_energy(vec![EnergyType::Grass, EnergyType::Grass]);
        let raticate = evolved(CardId::B4130Raticate, CardId::B4129Rattata);
        let mut game = game_with_hands(0, vec![celebi], vec![raticate], [0, held]);
        act(&mut game, attack_action(CardId::A4a006Celebi, 0));
        let state = game.get_state_clone();
        assert_eq!(state.hands[1].len(), 10, "{held} cards in hand");
        assert_eq!(name_in_play(&state, 1, 0).as_deref(), Some(active));
    }
}

#[test]
fn test_rescue_scarf_cannot_return_a_pokemon_to_a_full_hand() {
    // Knocked Out, it can't stay in play, so it is discarded like any other.
    for (held, rescued) in [(10, false), (9, true)] {
        let bulbasaur = pokemon(CardId::A1001Bulbasaur)
            .with_remaining_hp(10)
            .with_tool(get_card_by_enum(CardId::A4155RescueScarf));
        let mut game = game_with_hands(
            0,
            vec![pokemon(CardId::A1211Snorlax)],
            vec![bulbasaur, pokemon(CardId::A1033Charmander)],
            [0, held],
        );
        act(&mut game, attack_action(CardId::A1211Snorlax, 0));
        let state = game.get_state_clone();
        assert_eq!(state.points[0], 1);
        assert_eq!(state.hands[1].len(), 10, "{held} cards in hand");
        let bulbasaur = get_card_by_enum(CardId::A1001Bulbasaur);
        assert_eq!(state.discard_piles[1].contains(&bulbasaur), !rescued);
    }
}

#[test]
fn test_elesa_leaves_the_tools_that_do_not_fit() {
    let with_helmet =
        |id: CardId| pokemon(id).with_tool(get_card_by_enum(CardId::A2148RockyHelmet));
    let mut game = game_with_hands(
        0,
        vec![
            with_helmet(CardId::A1211Snorlax),
            with_helmet(CardId::A1001Bulbasaur),
        ],
        vec![with_helmet(CardId::A1211Snorlax)],
        [0, 10],
    );
    play_holding(&mut game, CardId::B3b066Elesa, 9);
    let state = game.get_state_clone();
    let attached_tools = |player: usize| -> usize {
        state
            .enumerate_in_play_pokemon(player)
            .map(|(_, pokemon)| pokemon.attached_tools.len())
            .sum()
    };
    assert_eq!(state.hands[0].len(), 10);
    assert_eq!(attached_tools(0), 1);
    assert_eq!(state.hands[1].len(), 10);
    assert_eq!(attached_tools(1), 1);
}

#[test]
fn test_no_hand_passes_10_cards_in_random_games() {
    // Decks full of cards that return cards to a hand or fetch them.
    let returns = "Energy: Psychic\n2 A1 176\n2 A1 177\n2 A1 189\n2 A1 190\n2 A3 149\n2 A1 222\n2 B3b 066\n2 A2 147\n2 A4 155\n2 P-A 007";
    let fetches = "Energy: Water\n2 A1 053\n2 A1 054\n2 B4 129\n2 B4 130\n2 A4 159\n2 B1 223\n2 B2 150\n2 P-A 007\n2 A2 142\n2 P-A 005";
    let deck = |list: &str| Deck::from_string(list).expect("a valid deck");
    let mut fullest = 0;
    for seed in 0..30 {
        let players = create_players(
            deck(returns),
            deck(fetches),
            vec![PlayerCode::R, PlayerCode::R],
        );
        let mut game = Game::new(players, seed);
        while !game.is_game_over() {
            game.play_tick();
            for hand in &game.get_state_clone().hands {
                fullest = fullest.max(hand.len());
            }
        }
    }
    assert_eq!(fullest, 10);
}

#[test]
fn test_abilities_that_only_add_a_card_need_room_in_the_hand() {
    // Recorded in game: with 10 cards in hand, Team Rocket's Slowking ex's Evil Inspiration ("you
    // may draw a card") couldn't be used.
    for id in [
        CardId::B4a026TeamRocketsSlowkingEx,
        CardId::C2078Pidgeot,  // Mach Draw
        CardId::C1015Ribombee, // Honey Gather
    ] {
        for (held, offered) in [(9, true), (10, false)] {
            let game = game_with_hands(
                0,
                vec![pokemon(id)],
                vec![pokemon(CardId::A1211Snorlax)],
                [held, 0],
            );
            let (_, actions) = game.get_state_clone().generate_possible_actions();
            let use_ability = SimpleAction::UseAbility { in_play_idx: 0 };
            assert_eq!(
                actions.iter().any(|action| action.action == use_ability),
                offered,
                "{id:?} with {held} cards"
            );
        }
    }
}
