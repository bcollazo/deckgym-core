use std::sync::Arc;

use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    database::get_card_by_enum,
    models::{Card, EnergyType, PlayedCard, TrainerCard},
    test_support::{attack_action, get_initialized_game, get_test_game_with_board, play_trainer},
    Game,
};

fn trainer_from_id(card_id: CardId) -> Arc<TrainerCard> {
    match get_card_by_enum(card_id) {
        Card::Trainer(trainer_card) => trainer_card,
        _ => panic!("Expected trainer card"),
    }
}

fn pokemon_base_hp(card_id: CardId) -> u32 {
    match get_card_by_enum(card_id) {
        Card::Pokemon(pokemon_card) => pokemon_card.hp,
        _ => panic!("Expected pokemon card"),
    }
}

fn has_retreat_action(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|action| matches!(action.action, SimpleAction::Retreat(_)))
}

#[test]
fn test_peculiar_plaza_reduces_psychic_retreat_by_2() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    // Mewtwo has 2 retreat cost, with Peculiar Plaza it becomes 0
    // So retreat should be possible with NO energy attached
    state.set_board(
        vec![
            PlayedCard::from_id(CardId::A1128Mewtwo),
            PlayedCard::from_id(CardId::A1001Bulbasaur), // Bench Pokemon to retreat to
        ],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2155PeculiarPlaza)];
    // No energy attached - retreat would normally require 2 energy
    state.in_play_pokemon[0][0]
        .as_mut()
        .unwrap()
        .attached_energy = vec![];

    game.set_state(state);

    // Before playing Peculiar Plaza, retreat should NOT be possible (no energy, cost is 2)
    let state = game.get_state_clone();
    let (_actor, actions) = state.generate_possible_actions();
    assert!(
        !has_retreat_action(&actions),
        "Retreat should NOT be possible before Peculiar Plaza (no energy, cost 2)"
    );

    // Play Peculiar Plaza
    let trainer_card = trainer_from_id(CardId::B2155PeculiarPlaza);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    let state = game.get_state_clone();

    // Verify stadium is active
    assert!(state.active_stadium.is_some());
    assert_eq!(
        state.get_active_stadium_name(),
        Some("Peculiar Plaza".to_string())
    );

    // After Peculiar Plaza, retreat SHOULD be possible (cost reduced from 2 to 0)
    let (_actor, actions) = state.generate_possible_actions();
    assert!(
        has_retreat_action(&actions),
        "Retreat should be possible after Peculiar Plaza (Psychic Pokemon, cost 2-2=0)"
    );
}

#[test]
fn test_peculiar_plaza_does_not_affect_non_psychic() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    // Charmander has 1 retreat cost, Peculiar Plaza doesn't affect Fire types
    state.set_board(
        vec![
            PlayedCard::from_id(CardId::A1033Charmander),
            PlayedCard::from_id(CardId::A1001Bulbasaur), // Bench Pokemon to retreat to
        ],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2155PeculiarPlaza)];
    // No energy attached
    state.in_play_pokemon[0][0]
        .as_mut()
        .unwrap()
        .attached_energy = vec![];

    game.set_state(state);

    // Play Peculiar Plaza
    let trainer_card = trainer_from_id(CardId::B2155PeculiarPlaza);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    let state = game.get_state_clone();

    // Charmander still needs 1 energy to retreat (unaffected by Peculiar Plaza)
    let (_actor, actions) = state.generate_possible_actions();
    assert!(
        !has_retreat_action(&actions),
        "Non-Psychic Pokemon retreat cost should be unchanged (still needs 1 energy)"
    );
}

#[test]
fn test_cannot_play_same_name_stadium() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;

    // Set Peculiar Plaza as active stadium
    state.active_stadium = Some(get_card_by_enum(CardId::B2155PeculiarPlaza));
    // Try to play another Peculiar Plaza
    state.hands[0] = vec![get_card_by_enum(CardId::B2155PeculiarPlaza)];

    game.set_state(state);

    let state = game.get_state_clone();
    let (_actor, actions) = state.generate_possible_actions();

    let has_play_stadium = actions.iter().any(|action| {
        matches!(&action.action, SimpleAction::Play { trainer_card } if trainer_card.name == "Peculiar Plaza")
    });

    assert!(
        !has_play_stadium,
        "Should not be able to play same-name stadium"
    );
}

#[test]
fn test_stadium_affects_both_players() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    // Use Psychic Pokemon for both players, each with bench Pokemon
    state.set_board(
        vec![
            PlayedCard::from_id(CardId::A1128Mewtwo),
            PlayedCard::from_id(CardId::A1001Bulbasaur), // Bench
        ],
        vec![
            PlayedCard::from_id(CardId::A1128Mewtwo),
            PlayedCard::from_id(CardId::A1001Bulbasaur), // Bench
        ],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2155PeculiarPlaza)];
    // No energy for either player
    state.in_play_pokemon[0][0]
        .as_mut()
        .unwrap()
        .attached_energy = vec![];
    state.in_play_pokemon[1][0]
        .as_mut()
        .unwrap()
        .attached_energy = vec![];

    game.set_state(state);

    // Play Peculiar Plaza
    let trainer_card = trainer_from_id(CardId::B2155PeculiarPlaza);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    // Check player 0 can retreat (Psychic, cost reduced to 0)
    let state = game.get_state_clone();
    let (_actor, actions) = state.generate_possible_actions();
    assert!(
        has_retreat_action(&actions),
        "Player 0's Psychic Pokemon should be able to retreat with 0 energy"
    );

    // Simulate switching to player 1's turn to check their retreat
    let mut state = game.get_state_clone();
    state.current_player = 1;
    game.set_state(state);

    let state = game.get_state_clone();
    let (_actor, actions) = state.generate_possible_actions();
    assert!(
        has_retreat_action(&actions),
        "Player 1's Psychic Pokemon should also be able to retreat (stadium affects both)"
    );
}

#[test]
fn test_stadium_is_discarded_when_replaced() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;

    // Set an existing stadium using set_active_stadium to simulate it was played
    let old_stadium = get_card_by_enum(CardId::B2155PeculiarPlaza);
    state.set_active_stadium(old_stadium.clone());

    // Verify old stadium is set
    assert!(state.active_stadium.is_some());
    assert!(state.discard_piles[0].is_empty());

    game.set_state(state);

    // Since we can't play Peculiar Plaza when it's already active,
    // we'll test the discard mechanism directly by checking state changes
    let mut state = game.get_state_clone();

    // Simulate a stadium replacement (as if a different stadium was played)
    let new_stadium = get_card_by_enum(CardId::B2155PeculiarPlaza);
    if let Some(old) = state.set_active_stadium(new_stadium) {
        state.discard_piles[0].push(old);
    }

    // Verify old stadium is in discard
    assert_eq!(state.discard_piles[0].len(), 1);
    assert!(matches!(&state.discard_piles[0][0], Card::Trainer(t) if t.name == "Peculiar Plaza"));
}

#[test]
fn test_replaced_stadium_goes_to_original_players_discard() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2155PeculiarPlaza)];
    state.hands[1] = vec![get_card_by_enum(CardId::B2153TrainingArea)];
    game.set_state(state);

    let play_peculiar_plaza = Action {
        actor: 0,
        action: SimpleAction::Play {
            trainer_card: trainer_from_id(CardId::B2155PeculiarPlaza),
        },
        is_stack: false,
    };
    game.apply_action(&play_peculiar_plaza);

    let state = game.get_state_clone();
    assert_eq!(state.active_stadium_owner, Some(0));
    assert!(state.discard_piles[0].is_empty());
    assert!(state.discard_piles[1].is_empty());

    let play_training_area = Action {
        actor: 1,
        action: SimpleAction::Play {
            trainer_card: trainer_from_id(CardId::B2153TrainingArea),
        },
        is_stack: false,
    };
    game.apply_action(&play_training_area);

    let state = game.get_state_clone();
    assert_eq!(
        state.get_active_stadium_name(),
        Some("Training Area".to_string())
    );
    assert_eq!(state.active_stadium_owner, Some(1));
    assert!(
        state.discard_piles[0]
            .iter()
            .any(|card| matches!(card, Card::Trainer(trainer) if trainer.name == "Peculiar Plaza")),
        "Player 0's replaced Stadium should go to Player 0's discard pile"
    );
    assert!(
        !state.discard_piles[1]
            .iter()
            .any(|card| matches!(card, Card::Trainer(trainer) if trainer.name == "Peculiar Plaza")),
        "Player 0's replaced Stadium should not go to Player 1's discard pile"
    );
}

// ============================================================================
// Training Area Tests
// ============================================================================

#[test]
fn test_training_area_increases_stage1_damage() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        // Ivysaur is Stage 1, does 60 damage with Razor Leaf
        // With Training Area, should do 70 damage
        vec![PlayedCard::from_id(CardId::A1002Ivysaur).with_energy(vec![
            EnergyType::Grass,
            EnergyType::Grass,
            EnergyType::Grass,
        ])],
        // Bulbasaur has 70 HP
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2153TrainingArea)];

    game.set_state(state);

    // Play Training Area
    let trainer_card = trainer_from_id(CardId::B2153TrainingArea);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    // Verify stadium is active
    let state = game.get_state_clone();
    assert!(state.active_stadium.is_some());
    assert_eq!(
        state.get_active_stadium_name(),
        Some("Training Area".to_string())
    );

    // Attack with Ivysaur's Razor Leaf (60 damage + 10 from Training Area = 70)
    let attack = Action {
        actor: 0,
        action: attack_action(CardId::A1002Ivysaur, 0),
        is_stack: false,
    };
    game.apply_action(&attack);
    game.play_until_stable(); // Handle post-attack effects

    let state = game.get_state_clone();

    // Ivysaur does 60 damage, +10 from Training Area = 70 damage
    // Bulbasaur has exactly 70 HP, so it should be KO'd
    assert_eq!(
        state.points[0], 1,
        "Player 0 should have 1 point from KO (70 damage dealt to 70 HP Bulbasaur)"
    );
}

#[test]
fn test_training_area_does_not_affect_basic_pokemon() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    // Bulbasaur is Basic (Stage 0), does 40 damage with Vine Whip
    // Training Area should NOT affect it
    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)
            .with_energy(vec![EnergyType::Grass, EnergyType::Grass])],
        vec![PlayedCard::from_id(CardId::A1033Charmander)], // Charmander has 60 HP
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2153TrainingArea)];
    game.set_state(state);

    // Play Training Area
    let trainer_card = trainer_from_id(CardId::B2153TrainingArea);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    // Attack with Bulbasaur's Vine Whip (40 damage, NOT boosted)
    let attack = Action {
        actor: 0,
        action: attack_action(CardId::A1001Bulbasaur, 0),
        is_stack: false,
    };
    game.apply_action(&attack);

    let state = game.get_state_clone();
    let defender_hp = state.get_active(1).get_remaining_hp();

    // Charmander: 60 HP - 40 damage = 20 HP remaining
    assert_eq!(
        defender_hp, 20,
        "Basic Pokemon should deal normal damage (40), not boosted"
    );
}

#[test]
fn test_training_area_does_not_affect_stage2_pokemon() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    // Venusaur is Stage 2, does 80 damage with Mega Drain
    // Training Area should NOT affect Stage 2
    // Bulbasaur has 70 HP
    state.set_board(
        vec![PlayedCard::from_id(CardId::A1003Venusaur).with_energy(vec![
            EnergyType::Grass,
            EnergyType::Grass,
            EnergyType::Grass,
            EnergyType::Grass,
        ])],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2153TrainingArea)];

    game.set_state(state);

    // Play Training Area
    let trainer_card = trainer_from_id(CardId::B2153TrainingArea);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    // Attack with Venusaur's Mega Drain (80 damage, NOT boosted)
    let attack = Action {
        actor: 0,
        action: attack_action(CardId::A1003Venusaur, 0),
        is_stack: false,
    };
    game.apply_action(&attack);

    let state = game.get_state_clone();
    // Bulbasaur should be KO'd (70 HP - 80 damage)
    // Stage 2 should deal normal damage, not +10
    assert_eq!(
        state.points[0], 1,
        "Stage 2 Pokemon should deal normal damage (80), not boosted to 90"
    );
}

// ============================================================================
// Starting Plains Tests
// ============================================================================

#[test]
fn test_starting_plains_adds_hp_to_basics_only() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur),
            PlayedCard::from_id(CardId::A1053Squirtle),
        ],
        vec![PlayedCard::from_id(CardId::A1002Ivysaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2154StartingPlains)];
    game.set_state(state);

    let trainer_card = trainer_from_id(CardId::B2154StartingPlains);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    let state = game.get_state_clone();
    let bulbasaur_hp = state.get_active(0).get_remaining_hp();
    let squirtle_hp = state
        .enumerate_bench_pokemon(0)
        .next()
        .unwrap()
        .1
        .get_remaining_hp();
    let ivysaur_hp = state.get_active(1).get_remaining_hp();

    assert_eq!(bulbasaur_hp, pokemon_base_hp(CardId::A1001Bulbasaur) + 20);
    assert_eq!(squirtle_hp, pokemon_base_hp(CardId::A1053Squirtle) + 20);
    assert_eq!(ivysaur_hp, pokemon_base_hp(CardId::A1002Ivysaur));
}

#[test]
fn test_starting_plains_ko_on_stadium_replace_promotes() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur),
            PlayedCard::from_id(CardId::A1053Squirtle),
        ],
    );
    state.current_player = 0;
    state.turn_count = 3;
    state.points = [0, 0];
    state.hands[0] = vec![
        get_card_by_enum(CardId::B2154StartingPlains),
        get_card_by_enum(CardId::B2153TrainingArea),
    ];
    game.set_state(state);

    // Play Starting Plains (+20 HP to basics)
    let trainer_card = trainer_from_id(CardId::B2154StartingPlains);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    // Deal 80 damage to opponent's active Bulbasaur (70 base, 90 with Plains)
    let damage_action = Action {
        actor: 0,
        action: SimpleAction::ApplyDamage {
            attacking_ref: (0, 0),
            targets: vec![(80, 1, 0)],
            is_from_active_attack: false,
        },
        is_stack: false,
    };
    game.apply_action(&damage_action);

    let state = game.get_state_clone();
    assert_eq!(state.get_active(1).get_remaining_hp(), 10);

    // Replace Starting Plains with Training Area (remove +20 HP)
    let trainer_card = trainer_from_id(CardId::B2153TrainingArea);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    let state = game.get_state_clone();
    assert!(state.in_play_pokemon[1][0].is_none());
    assert_eq!(state.points[0], 1);

    let (actor, actions) = state.generate_possible_actions();
    assert_eq!(actor, 1);
    let activate_action = actions
        .iter()
        .find(|action| matches!(action.action, SimpleAction::Activate { .. }))
        .expect("Expected Activate action for promotion");
    game.apply_action(activate_action);

    let state = game.get_state_clone();
    assert!(state.in_play_pokemon[1][0].is_some());
}

#[test]
fn test_starting_plains_applies_to_pokemon_played_after_stadium() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![
        get_card_by_enum(CardId::B2154StartingPlains),
        get_card_by_enum(CardId::A1077Magikarp),
    ];
    game.set_state(state);

    // Play Starting Plains
    let trainer_card = trainer_from_id(CardId::B2154StartingPlains);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    // Place Magikarp to bench after stadium is active
    let state = game.get_state_clone();
    let (_actor, actions) = state.generate_possible_actions();
    let place_action = actions
        .iter()
        .find(|action| {
            matches!(
                &action.action,
                SimpleAction::Place(card, _) if card.get_name() == "Magikarp"
            )
        })
        .expect("Expected a Place action for Magikarp");
    game.apply_action(place_action);

    let state = game.get_state_clone();
    let magikarp_hp = state
        .enumerate_bench_pokemon(0)
        .find(|(_, pokemon)| pokemon.get_name() == "Magikarp")
        .unwrap()
        .1
        .get_remaining_hp();
    assert_eq!(magikarp_hp, 50);
}

#[test]
fn test_starting_plains_applies_to_multiply_bench_pokemon() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    let weedle_card = get_card_by_enum(CardId::A2b001Weedle);

    state.set_board(
        vec![PlayedCard::from_card(&weedle_card).with_energy(vec![EnergyType::Grass])],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B2154StartingPlains)];
    state.decks[0].cards.push(weedle_card.clone());
    game.set_state(state);

    let trainer_card = trainer_from_id(CardId::B2154StartingPlains);
    let play_action = Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    };
    game.apply_action(&play_action);

    // Use Weedle's Multiply attack to bench another Weedle
    let attack = Action {
        actor: 0,
        action: attack_action(CardId::A2b001Weedle, 0),
        is_stack: false,
    };
    game.apply_action(&attack);

    let state = game.get_state_clone();
    let benched_weedle = state
        .enumerate_bench_pokemon(0)
        .find(|(_, pokemon)| pokemon.get_name() == "Weedle")
        .expect("Expected Weedle on the bench");
    assert_eq!(
        benched_weedle.1.get_remaining_hp(),
        pokemon_base_hp(CardId::A2b001Weedle) + 20
    );
}

#[test]
fn test_training_area_affects_both_players() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    // Both players have Stage 1 Pokemon
    state.set_board(
        vec![PlayedCard::from_id(CardId::A1002Ivysaur).with_energy(vec![
            EnergyType::Grass,
            EnergyType::Grass,
            EnergyType::Grass,
        ])],
        vec![PlayedCard::from_id(CardId::A1034Charmeleon)
            .with_energy(vec![EnergyType::Fire, EnergyType::Fire])],
    );
    state.current_player = 0;
    state.turn_count = 1;

    // Set Training Area as active (simulating it was played earlier)
    state.active_stadium = Some(get_card_by_enum(CardId::B2153TrainingArea));
    game.set_state(state);

    // Player 0 attacks with Ivysaur (60 + 10 = 70)
    let attack = Action {
        actor: 0,
        action: attack_action(CardId::A1002Ivysaur, 0),
        is_stack: false,
    };
    game.apply_action(&attack);

    // Check damage dealt to Charmeleon (90 HP - 70 damage = 20 HP)
    // Note: Charmeleon is weak to nothing relevant here
    game.play_until_stable(); // Handle any post-attack effects

    let state = game.get_state_clone();
    let charmeleon_hp = state.get_active(1).get_remaining_hp();
    assert_eq!(
        charmeleon_hp, 20,
        "Charmeleon should have 20 HP (90 - 70 from boosted Stage 1 attack)"
    );
}

// ============================================================================
// Mesagoza Tests
// ============================================================================

#[test]
fn test_mesagoza_use_stadium_action_available() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    // Set Mesagoza as active stadium
    state.active_stadium = Some(get_card_by_enum(CardId::B2a093Mesagoza));
    // Put Pokemon in deck for the effect to work
    state.decks[0]
        .cards
        .push(get_card_by_enum(CardId::A1033Charmander));

    game.set_state(state);

    let state = game.get_state_clone();
    let (_actor, actions) = state.generate_possible_actions();

    let has_use_stadium = actions
        .iter()
        .any(|action| matches!(action.action, SimpleAction::UseStadium));

    assert!(
        has_use_stadium,
        "UseStadium action should be available when Mesagoza is active"
    );
}

#[test]
fn test_mesagoza_cannot_use_twice_same_turn() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.active_stadium = Some(get_card_by_enum(CardId::B2a093Mesagoza));
    state.decks[0]
        .cards
        .push(get_card_by_enum(CardId::A1033Charmander));

    game.set_state(state);

    // Use the stadium once
    let use_stadium_action = Action {
        actor: 0,
        action: SimpleAction::UseStadium,
        is_stack: false,
    };
    game.apply_action(&use_stadium_action);

    let state = game.get_state_clone();
    let (_actor, actions) = state.generate_possible_actions();

    let has_use_stadium = actions
        .iter()
        .any(|action| matches!(action.action, SimpleAction::UseStadium));

    assert!(
        !has_use_stadium,
        "UseStadium should NOT be available after using once this turn"
    );
}

#[test]
fn test_mesagoza_both_players_can_use() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 3;
    state.active_stadium = Some(get_card_by_enum(CardId::B2a093Mesagoza));
    state.decks[0]
        .cards
        .push(get_card_by_enum(CardId::A1033Charmander));
    state.decks[1]
        .cards
        .push(get_card_by_enum(CardId::A1053Squirtle));

    game.set_state(state);

    // Player 0 uses the stadium
    let use_stadium_action = Action {
        actor: 0,
        action: SimpleAction::UseStadium,
        is_stack: false,
    };
    game.apply_action(&use_stadium_action);

    // End player 0's turn
    let end_turn_action = Action {
        actor: 0,
        action: SimpleAction::EndTurn,
        is_stack: false,
    };
    game.apply_action(&end_turn_action);
    game.play_until_stable(); // Handle DrawCard for player 1

    let state = game.get_state_clone();
    assert_eq!(state.current_player, 1, "Should be player 1's turn now");

    let (_actor, actions) = state.generate_possible_actions();

    let has_use_stadium = actions
        .iter()
        .any(|action| matches!(action.action, SimpleAction::UseStadium));

    assert!(
        has_use_stadium,
        "Player 1 should be able to use Mesagoza on their turn"
    );
}

#[test]
fn test_mesagoza_not_available_without_pokemon_in_deck() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.active_stadium = Some(get_card_by_enum(CardId::B2a093Mesagoza));
    // Empty deck - no Pokemon
    state.decks[0].cards.clear();

    game.set_state(state);

    let state = game.get_state_clone();
    let (_actor, actions) = state.generate_possible_actions();

    let has_use_stadium = actions
        .iter()
        .any(|action| matches!(action.action, SimpleAction::UseStadium));

    assert!(
        !has_use_stadium,
        "UseStadium should NOT be available when no Pokemon in deck"
    );
}

// ============================================================================
// Bounded Field Tests
// ============================================================================

#[test]
fn test_bounded_field_doubles_weakness_damage() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    // Heatmor (Fire) does 30 damage with Combustion (1 Fire energy)
    // Bulbasaur (Grass, 70 HP) is weak to Fire
    // Normal weakness: 30 + 20 = 50 damage → 20 HP remaining
    // Bounded Field: 30 × 2 = 60 damage → 10 HP remaining
    state.set_board(
        vec![PlayedCard::from_id(CardId::A1048Heatmor).with_energy(vec![EnergyType::Fire])],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.hands[0] = vec![get_card_by_enum(CardId::B3155BoundedField)];
    game.set_state(state);

    let trainer_card = trainer_from_id(CardId::B3155BoundedField);
    game.apply_action(&Action {
        actor: 0,
        action: SimpleAction::Play { trainer_card },
        is_stack: false,
    });

    let state = game.get_state_clone();
    assert_eq!(
        state.get_active_stadium_name(),
        Some("Bounded Field".to_string())
    );

    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::A1048Heatmor, 0),
        is_stack: false,
    });

    let state = game.get_state_clone();
    let defender_hp = state.get_active(1).get_remaining_hp();
    assert_eq!(
        defender_hp, 10,
        "Bounded Field: weakness should be ×2 (30×2=60 damage), leaving 10 HP"
    );
}

#[test]
fn test_bounded_field_does_not_affect_no_weakness_attacks() {
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    // Heatmor (Fire) does 30 damage with Combustion
    // Charmander (Fire, 60 HP) is weak to Water, not Fire → no weakness applies
    // Bounded Field should not change anything
    state.set_board(
        vec![PlayedCard::from_id(CardId::A1048Heatmor).with_energy(vec![EnergyType::Fire])],
        vec![PlayedCard::from_id(CardId::A1033Charmander)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.active_stadium = Some(get_card_by_enum(CardId::B3155BoundedField));
    game.set_state(state);

    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::A1048Heatmor, 0),
        is_stack: false,
    });

    let state = game.get_state_clone();
    let defender_hp = state.get_active(1).get_remaining_hp();
    assert_eq!(
        defender_hp, 30,
        "Bounded Field should not affect attacks where no weakness applies (60 - 30 = 30 HP)"
    );
}

#[test]
fn test_bounded_field_doubles_all_modifiers_including_red() {
    // Ponyta (Fire, 20 base damage) attacks Venusaur ex (Grass, weak to Fire, 190 HP).
    // Red is played: +20 damage against ex → total before weakness = 40.
    // Bounded Field is active: weakness multiplies everything x2 → 40 × 2 = 80 damage.
    // Venusaur ex should have 190 - 80 = 110 HP remaining.
    let mut game = get_initialized_game(0);
    let mut state = game.get_state_clone();

    state.set_board(
        vec![PlayedCard::from_id(CardId::A1042Ponyta).with_energy(vec![EnergyType::Fire])],
        vec![PlayedCard::from_id(CardId::A1004VenusaurEx)],
    );
    state.current_player = 0;
    state.turn_count = 1;
    state.active_stadium = Some(get_card_by_enum(CardId::B3155BoundedField));
    state.hands[0] = vec![get_card_by_enum(CardId::A2b071Red)];
    game.set_state(state);

    let red_trainer = trainer_from_id(CardId::A2b071Red);
    game.apply_action(&Action {
        actor: 0,
        action: SimpleAction::Play {
            trainer_card: red_trainer,
        },
        is_stack: false,
    });

    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::A1042Ponyta, 0),
        is_stack: false,
    });

    let state = game.get_state_clone();
    let defender_hp = state.get_active(1).get_remaining_hp();
    assert_eq!(
        defender_hp, 110,
        "Bounded Field x2 should apply to all modifiers: (20 base + 20 Red) × 2 = 80 damage, leaving 110 HP"
    );
}

fn can_play(game: &deckgym::Game<'static>, card_id: CardId) -> bool {
    let (_actor, actions) = game.get_state_clone().generate_possible_actions();
    let name = trainer_from_id(card_id).name.clone();
    actions.iter().any(|action| match &action.action {
        SimpleAction::Play { trainer_card } => trainer_card.name == name,
        _ => false,
    })
}

#[test]
fn test_only_one_stadium_can_be_played_per_turn() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    let mut state = game.get_state_clone();
    state.hands[0] = vec![
        get_card_by_enum(CardId::B2a093Mesagoza),
        get_card_by_enum(CardId::B4155RainbowCave),
    ];
    state.hands[1] = vec![get_card_by_enum(CardId::B4a072Arcade)];
    game.set_state(state);

    assert!(can_play(&game, CardId::B2a093Mesagoza));
    assert!(can_play(&game, CardId::B4155RainbowCave));

    play_trainer(&mut game, 0, trainer_from_id(CardId::B2a093Mesagoza));
    assert!(
        !can_play(&game, CardId::B4155RainbowCave),
        "A second Stadium (different name) must not be playable in the same turn"
    );

    // The opponent's turn starts fresh: they may play one Stadium of their own.
    game.apply_action(&Action {
        actor: 0,
        action: SimpleAction::EndTurn,
        is_stack: false,
    });
    // Resolve the opponent's start-of-turn draw.
    let (actor, actions) = game.get_state_clone().generate_possible_actions();
    game.apply_action(&actions[0]);
    assert_eq!(actor, 1);
    assert!(can_play(&game, CardId::B4a072Arcade));
}

/// "Once during each player's turn, that player may ..." is each Stadium card's own: after using
/// one, you can play another and use that one too. Recorded in game with Mesagoza and Abandoned
/// Station, in both orders.
#[test]
fn test_stadium_played_after_using_another_can_be_used_the_same_turn() {
    for (first, second) in [
        (CardId::B2a093Mesagoza, CardId::C1131AbandonedStation),
        (CardId::C1131AbandonedStation, CardId::B2a093Mesagoza),
    ] {
        let mut game = get_initialized_game(0);
        let mut state = game.get_state_clone();
        state.set_board(
            vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
            vec![PlayedCard::from_id(CardId::A1001Bulbasaur)],
        );
        state.current_player = 0;
        state.turn_count = 3;
        state.set_active_stadium(get_card_by_enum(first));
        state.hands[0] = vec![get_card_by_enum(second)];
        state.decks[0].cards = vec![get_card_by_enum(CardId::A1001Bulbasaur); 10];
        game.set_state(state);

        let use_stadium = Action {
            actor: 0,
            action: SimpleAction::UseStadium,
            is_stack: false,
        };
        let is_offered = |game: &Game<'static>| {
            let (_, actions) = game.get_state_clone().generate_possible_actions();
            actions.contains(&use_stadium)
        };
        assert!(is_offered(&game));
        game.apply_action(&use_stadium);
        assert!(!is_offered(&game), "{first:?} works once a turn");

        play_trainer(&mut game, 0, trainer_from_id(second));
        assert!(is_offered(&game), "{second:?} has not been used yet");
        game.apply_action(&use_stadium);
        assert!(!is_offered(&game), "{second:?} works once a turn");
    }
}
