//! Serperior's Jungle Totem: "Each [G] Energy attached to your [G] Pokémon provides 2 [G] Energy."
//! Attacks that count attached Energy count what it provides, on either side of the board.

use std::collections::BTreeSet;

use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_initialized_game_with_board, get_test_game_with_board},
};

fn attack(card_id: CardId) -> Action {
    Action {
        actor: 0,
        action: attack_action(card_id, 0),
        is_stack: false,
    }
}

fn serperior() -> PlayedCard {
    PlayedCard::from_id(CardId::A1a006Serperior)
}

/// Remaining HP of the opponent's Active Pokémon after the attacker's first attack.
fn defender_hp_after_attack(
    attacker: CardId,
    player_board: Vec<PlayedCard>,
    opponent_board: Vec<PlayedCard>,
) -> u32 {
    let mut game = get_test_game_with_board(player_board, opponent_board);
    game.apply_action(&attack(attacker));
    game.get_state_clone().get_active(1).get_remaining_hp()
}

#[test]
fn test_powerful_bloom_flips_two_coins_per_grass_energy() {
    let hp_seen: BTreeSet<u32> = (0..64)
        .map(|seed| {
            let mut game = get_initialized_game_with_board(
                seed,
                0,
                3,
                vec![
                    PlayedCard::from_id(CardId::A1a003CelebiEx)
                        .with_energy(vec![EnergyType::Grass]),
                    serperior(),
                ],
                vec![PlayedCard::from_id(CardId::A2049PalkiaEx)],
            );
            game.apply_action(&attack(CardId::A1a003CelebiEx));
            game.get_state_clone().get_active(1).get_remaining_hp()
        })
        .collect();

    // 2 coins on a 150 HP Palkia ex: 0, 1 or 2 heads.
    assert_eq!(hp_seen, BTreeSet::from([50, 100, 150]));
}

#[test]
fn test_leaf_blast_counts_doubled_grass_energy() {
    let hp = defender_hp_after_attack(
        CardId::A3b002Leafeon,
        vec![
            PlayedCard::from_id(CardId::A3b002Leafeon).with_energy(vec![EnergyType::Grass]),
            serperior(),
        ],
        vec![PlayedCard::from_id(CardId::A2049PalkiaEx)],
    );
    // 10 + 20 x 2
    assert_eq!(hp, 150 - 50);
}

#[test]
fn test_energized_leaves_counts_doubled_grass_energy() {
    let hp = defender_hp_after_attack(
        CardId::B2017TealMaskOgerponEx,
        vec![
            PlayedCard::from_id(CardId::B2017TealMaskOgerponEx)
                .with_energy(vec![EnergyType::Grass, EnergyType::Grass]),
            serperior(),
        ],
        vec![PlayedCard::from_id(CardId::A2049PalkiaEx).with_energy(vec![EnergyType::Water])],
    );
    // 4 + 1 Energy reaches the threshold of 5: 60 + 60
    assert_eq!(hp, 150 - 120);
}

#[test]
fn test_energy_arrow_counts_opponents_doubled_grass_energy() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::A3084TapuLele).with_energy(vec![EnergyType::Psychic])],
        vec![
            PlayedCard::from_id(CardId::A1a003CelebiEx).with_energy(vec![EnergyType::Grass]),
            serperior(),
        ],
    );
    game.apply_action(&attack(CardId::A3084TapuLele));
    let (_, choices) = game.get_state_clone().generate_possible_actions();
    let hit_active = choices
        .iter()
        .find(|choice| {
            matches!(&choice.action, SimpleAction::ApplyDamage { targets, .. } if targets[0].2 == 0)
        })
        .expect("Energy Arrow should be able to target the Active Pokémon");
    game.apply_action(hit_active);

    // 20 x 2
    let hp = game.get_state_clone().get_active(1).get_remaining_hp();
    assert_eq!(hp, 130 - 40);
}

#[test]
fn test_synchro_dance_compares_with_opponents_doubled_grass_energy() {
    let hp = defender_hp_after_attack(
        CardId::B4069MrMime,
        vec![PlayedCard::from_id(CardId::B4069MrMime)
            .with_energy(vec![EnergyType::Psychic, EnergyType::Psychic])],
        vec![
            PlayedCard::from_id(CardId::A1a003CelebiEx).with_energy(vec![EnergyType::Grass]),
            serperior(),
        ],
    );
    // 2 Energy each: 40 + 40
    assert_eq!(hp, 130 - 80);
}

#[test]
fn test_crush_the_weak_compares_with_opponents_doubled_grass_energy() {
    let hp = defender_hp_after_attack(
        CardId::B2107Scrafty,
        vec![PlayedCard::from_id(CardId::B2107Scrafty)
            .with_energy(vec![EnergyType::Darkness, EnergyType::Darkness])],
        vec![
            PlayedCard::from_id(CardId::A1a003CelebiEx).with_energy(vec![EnergyType::Grass]),
            serperior(),
        ],
    );
    // 2 Energy each, so Scrafty does not have more: no bonus
    assert_eq!(hp, 130 - 50);
}
