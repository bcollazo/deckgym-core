use super::*;
use deckgym::actions::Action;
use deckgym::models::EnergyType;
use deckgym::test_support::attack_action;

fn end_turn(g: &mut Game<'static>, actor: usize) {
    g.apply_action(&Action {
        actor,
        action: SimpleAction::EndTurn,
        is_stack: false,
    });
}

/// The opponent's Liepard (Slash, 40 damage) attacks our Active Pokémon after we play the
/// Supporter; returns the damage our Active took, and optionally repeats on the following round.
fn damage_taken_by_active(supporter: Option<CardId>, ours: Vec<PlayedCard>) -> (u32, u32) {
    let mut g = get_test_game_with_board(
        ours,
        vec![PlayedCard::from_id(CardId::A1a052Liepard).with_energy(vec![EnergyType::Darkness])],
    );
    let start = g.get_state_clone().get_remaining_hp(0, 0);
    if let Some(id) = supporter {
        play(&mut g, id);
    }
    end_turn(&mut g, 0);
    let attack = |g: &mut Game<'static>| {
        g.apply_action(&Action {
            actor: 1,
            action: attack_action(CardId::A1a052Liepard, 0),
            is_stack: false,
        });
    };
    attack(&mut g);
    let first = start - g.get_state_clone().get_remaining_hp(0, 0);
    // Our next turn, then the opponent's second turn: the effect has expired.
    end_turn(&mut g, 0);
    end_turn(&mut g, 1);
    let before = g.get_state_clone().get_remaining_hp(0, 0);
    attack(&mut g);
    (first, before - g.get_state_clone().get_remaining_hp(0, 0))
}

#[test]
fn young_expeditioner_reduces_damage_to_basic_pokemon_for_one_opponent_turn() {
    for supporter in [
        CardId::C2087YoungExpeditioner,
        CardId::C2108YoungExpeditioner,
    ] {
        let (first, second) = damage_taken_by_active(Some(supporter), vec![pokemon("A1 001")]);
        assert_eq!(first, 20, "{supporter:?}");
        assert_eq!(second, 40, "{supporter:?} lasts one turn only");
    }
}

#[test]
fn young_expeditioner_does_not_protect_evolved_pokemon() {
    let (first, _) = damage_taken_by_active(
        Some(CardId::C2087YoungExpeditioner),
        vec![pokemon("A1 002")],
    );
    assert_eq!(first, 40);
}

#[test]
fn basic_pokemon_take_full_damage_without_young_expeditioner() {
    let (first, second) = damage_taken_by_active(None, vec![pokemon("A1 211")]);
    assert_eq!((first, second), (40, 40));
}

/// A Fossil is played "as if it were a 40-HP Basic [C] Pokémon".
#[test]
fn young_expeditioner_protects_a_fossil() {
    for (with_supporter, remaining_hp) in [(false, 10), (true, 30)] {
        let mut g = get_test_game_with_board(
            vec![PlayedCard::from_id(CardId::A1216HelixFossil)],
            vec![PlayedCard::from_id(CardId::C2062Purrloin).with_energy(vec![EnergyType::Darkness])],
        );
        if with_supporter {
            play(&mut g, CardId::C2087YoungExpeditioner);
        }
        end_turn(&mut g, 0);
        // Purrloin's Cat Kick does 30.
        g.apply_action(&Action {
            actor: 1,
            action: attack_action(CardId::C2062Purrloin, 0),
            is_stack: false,
        });
        assert_eq!(g.get_state_clone().get_remaining_hp(0, 0), remaining_hp);
    }
}
