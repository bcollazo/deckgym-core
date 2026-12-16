use super::*;
use deckgym::actions::Action;
use deckgym::models::EnergyType as E;

fn can_attack_after_alder(card: &str, energy: Vec<E>) -> bool {
    let mut g = board(vec![pokemon(card).with_energy(energy)]);
    play(&mut g, CardId::PC023Alder);
    g.get_state_clone()
        .generate_possible_actions()
        .1
        .iter()
        .any(|a| matches!(a.action, SimpleAction::Attack(_)))
}

fn can_attack_without_alder(card: &str, energy: Vec<E>) -> bool {
    let g = board(vec![pokemon(card).with_energy(energy)]);
    g.get_state_clone()
        .generate_possible_actions()
        .1
        .iter()
        .any(|a| matches!(a.action, SimpleAction::Attack(_)))
}

#[test]
fn alder_cuts_two_colorless_from_bouffalant_attacks() {
    // Continuous Headbutt costs [C][C][C]: one Energy is enough with Alder, none is not.
    assert!(can_attack_after_alder("A4 150", vec![E::Colorless]));
    assert!(!can_attack_after_alder("A4 150", vec![]));
    // Revenge and Rising Lunge cost [C][C]: free with Alder.
    for card in ["B1a 064", "P-C 021"] {
        assert!(can_attack_after_alder(card, vec![]), "{card}");
        assert!(!can_attack_without_alder(card, vec![]), "{card}");
    }
    assert!(!can_attack_without_alder("A4 150", vec![E::Colorless]));
}

#[test]
fn alder_only_reduces_colorless_cost_of_volcarona() {
    // Volcanic Ash costs [R][R][C]: Alder removes only the [C].
    assert!(can_attack_after_alder("A1a 014", vec![E::Fire, E::Fire]));
    assert!(!can_attack_after_alder("A1a 014", vec![E::Fire]));
    assert!(!can_attack_without_alder("A1a 014", vec![E::Fire, E::Fire]));
}

#[test]
fn alder_does_not_help_other_pokemon_or_last_past_the_turn() {
    // Bulbasaur's Vine Whip costs [G][C].
    assert!(!can_attack_after_alder("A1 001", vec![E::Grass]));
    let mut g = board(vec![pokemon("A4 150").with_energy(vec![E::Colorless])]);
    play(&mut g, CardId::PC023Alder);
    for actor in [0, 1] {
        g.apply_action(&Action {
            actor,
            action: SimpleAction::EndTurn,
            is_stack: false,
        });
    }
    assert!(!g
        .get_state_clone()
        .generate_possible_actions()
        .1
        .iter()
        .any(|a| matches!(a.action, SimpleAction::Attack(_))));
}
