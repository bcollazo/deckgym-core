use deckgym::{
    actions::Action,
    card_ids::CardId,
    database::get_card_by_enum,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

const SNORLAX_HP: u32 = 150;

fn attack(game: &mut deckgym::Game, id: CardId) {
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(id, 0),
        is_stack: false,
    });
}

/// Togekiss - Cheering Tailwind: Basic Pokémon attacks do +30 to the opponent's Active Pokémon.
#[test]
fn test_togekiss_cheering_tailwind_boosts_basic_attackers() {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::A1001Bulbasaur)
                .with_energy(vec![EnergyType::Grass, EnergyType::Colorless]),
            PlayedCard::from_id(CardId::C2041Togekiss),
        ],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    attack(&mut game, CardId::A1001Bulbasaur);
    // Vine Whip does 40; +30 from Togekiss on the Bench.
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        SNORLAX_HP - 70
    );
}

#[test]
fn test_togekiss_cheering_tailwind_does_not_boost_evolved_attackers() {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::C2093Togekiss)
                .with_energy(vec![EnergyType::Colorless, EnergyType::Colorless]),
            PlayedCard::from_id(CardId::C2041Togekiss),
        ],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    attack(&mut game, CardId::C2093Togekiss);
    // Speed Wing does 60; Togekiss is Stage 2, so no boost.
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        SNORLAX_HP - 60
    );
}

#[test]
fn test_togekiss_cheering_tailwind_does_not_stack_without_togekiss() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::A1001Bulbasaur)
            .with_energy(vec![EnergyType::Grass, EnergyType::Colorless])],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    attack(&mut game, CardId::A1001Bulbasaur);
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        SNORLAX_HP - 40
    );
}

/// Hoopa - Devilish Hands: 6 random hits of 20 damage spread over the opponent's Pokémon.
#[test]
fn test_hoopa_devilish_hands_deals_six_hits_of_20() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2047Hoopa).with_energy(vec![
            EnergyType::Psychic,
            EnergyType::Psychic,
            EnergyType::Psychic,
        ])],
        vec![
            PlayedCard::from_id(CardId::A1211Snorlax),
            PlayedCard::from_id(CardId::A1211Snorlax),
        ],
    );
    attack(&mut game, CardId::C2047Hoopa);
    game.play_until_stable();
    let state = game.get_state_clone();
    let total: u32 = (0..2)
        .map(|idx| {
            SNORLAX_HP
                - state.in_play_pokemon[1][idx]
                    .as_ref()
                    .unwrap()
                    .get_remaining_hp()
        })
        .sum();
    assert_eq!(total, 120);
}

#[test]
fn test_hoopa_devilish_hands_with_only_active_does_all_damage_to_it() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2047Hoopa).with_energy(vec![
            EnergyType::Psychic,
            EnergyType::Psychic,
            EnergyType::Psychic,
        ])],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    attack(&mut game, CardId::C2047Hoopa);
    game.play_until_stable();
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        SNORLAX_HP - 120
    );
}

/// Sinistea - Dual Draw: each player draws a card.
#[test]
fn test_sinistea_dual_draw_each_player_draws() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2048Sinistea).with_energy(vec![EnergyType::Colorless])],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    let before = game.get_state_clone();
    let (h0, h1) = (before.hands[0].len(), before.hands[1].len());
    attack(&mut game, CardId::C2048Sinistea);
    game.play_until_stable();
    let after = game.get_state_clone();
    assert_eq!(after.hands[0].len(), h0 + 1);
    assert_eq!(after.hands[1].len(), h1 + 1);
    assert_eq!(after.get_active(1).get_remaining_hp(), SNORLAX_HP);
}

/// Polteageist - Poltergeist: 40 damage for each Trainer card in the opponent's hand.
#[test]
fn test_polteageist_poltergeist_counts_trainers_in_opponent_hand() {
    for id in [CardId::C2049Polteageist, CardId::C2094Polteageist] {
        let mut game = get_test_game_with_board(
            vec![PlayedCard::from_id(id).with_energy(vec![EnergyType::Psychic])],
            vec![PlayedCard::from_id(CardId::A1211Snorlax)],
        );
        let mut state = game.get_state_clone();
        state.hands[1] = vec![
            get_card_by_enum(CardId::A1219Erika),
            get_card_by_enum(CardId::PA001Potion),
            get_card_by_enum(CardId::A1001Bulbasaur),
        ];
        game.set_state(state);
        attack(&mut game, id);
        assert_eq!(
            game.get_state_clone().get_active(1).get_remaining_hp(),
            SNORLAX_HP - 80
        );
    }
}

#[test]
fn test_polteageist_poltergeist_does_nothing_without_trainers() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2049Polteageist).with_energy(vec![EnergyType::Psychic])],
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    let mut state = game.get_state_clone();
    state.hands[1] = vec![get_card_by_enum(CardId::A1001Bulbasaur)];
    game.set_state(state);
    attack(&mut game, CardId::C2049Polteageist);
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        SNORLAX_HP
    );
}
