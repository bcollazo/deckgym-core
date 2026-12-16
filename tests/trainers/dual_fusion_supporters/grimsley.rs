use super::*;
use deckgym::actions::Action;
use deckgym::models::EnergyType;
use deckgym::test_support::{attack_action, get_initialized_game_with_board};
use std::collections::HashSet;

/// Plays Grimsley on a fresh game with `seed` and attacks with the Active Pokémon; returns the
/// damage dealt to the 150 HP Snorlax defender.
fn grimsley_then_attack(seed: u64, supporter: CardId, attacker: CardId) -> u32 {
    let mut g = get_initialized_game_with_board(
        seed,
        0,
        3,
        vec![PlayedCard::from_id(attacker)
            .with_energy(vec![EnergyType::Darkness, EnergyType::Colorless])],
        vec![pokemon("A1 211")],
    );
    play(&mut g, supporter);
    g.apply_action(&Action {
        actor: 0,
        action: attack_action(attacker, 0),
        is_stack: false,
    });
    150 - g.get_state_clone().get_remaining_hp(1, 0)
}

#[test]
fn grimsley_adds_100_to_liepard_only_on_heads_for_both_printings() {
    let mut results = HashSet::new();
    for seed in 0..40 {
        for supporter in [CardId::C2086Grimsley, CardId::C2107Grimsley] {
            results.insert(grimsley_then_attack(seed, supporter, CardId::A1a052Liepard));
        }
    }
    assert_eq!(results, [40, 140].into_iter().collect());
}

#[test]
fn grimsley_does_not_boost_other_pokemon() {
    for seed in 0..40 {
        let damage = grimsley_then_attack(seed, CardId::C2086Grimsley, CardId::A1a051Purrloin);
        let baseline = {
            let mut g = get_initialized_game_with_board(
                seed,
                0,
                3,
                vec![PlayedCard::from_id(CardId::A1a051Purrloin)
                    .with_energy(vec![EnergyType::Darkness, EnergyType::Colorless])],
                vec![pokemon("A1 211")],
            );
            g.apply_action(&Action {
                actor: 0,
                action: attack_action(CardId::A1a051Purrloin, 0),
                is_stack: false,
            });
            150 - g.get_state_clone().get_remaining_hp(1, 0)
        };
        assert_eq!(damage, baseline);
    }
}
