use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

/// Kingdra - Aqua Burst: 30 damage for each [W] Energy attached to this Pokémon.
#[test]
fn test_kingdra_aqua_burst_counts_only_water_energy() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2019Kingdra).with_energy(vec![
            EnergyType::Water,
            EnergyType::Water,
            EnergyType::Water,
            EnergyType::Fire,
        ])],
        vec![PlayedCard::from_id(CardId::B4197WailordEx)],
    );
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::C2019Kingdra, 0),
        is_stack: false,
    });
    game.play_until_stable();
    let state = game.get_state_clone();
    // 250 HP Wailord ex takes 3 x 30 (the base damage is not added on top).
    assert_eq!(state.get_active(1).get_remaining_hp(), 250 - 90);
}

/// Lapras - Tornado Shot: discard a [W] Energy, 30 damage to 1 opposing Benched Pokémon.
#[test]
fn test_lapras_tornado_shot_discards_energy_and_hits_bench() {
    let mut game = get_test_game_with_board(
        vec![PlayedCard::from_id(CardId::C2022Lapras)
            .with_energy(vec![EnergyType::Water, EnergyType::Water])],
        vec![
            PlayedCard::from_id(CardId::B4197WailordEx),
            PlayedCard::from_id(CardId::A1211Snorlax),
        ],
    );
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::C2022Lapras, 0),
        is_stack: false,
    });
    let (actor, choices) = game.get_state_clone().generate_possible_actions();
    assert_eq!(actor, 0);
    assert_eq!(choices.len(), 1);
    game.apply_action(&choices[0]);
    game.play_until_stable();

    let state = game.get_state_clone();
    assert_eq!(state.get_active(1).get_remaining_hp(), 250 - 40);
    assert_eq!(
        state.in_play_pokemon[1][1]
            .as_ref()
            .unwrap()
            .get_remaining_hp(),
        150 - 30
    );
    assert_eq!(state.get_active(0).attached_energy, vec![EnergyType::Water]);
    assert_eq!(state.discard_energies[0], vec![EnergyType::Water]);
}

/// Piplup ex - Bratty Bubble: attach a [W] Energy from the Energy Zone to 1 Benched Pokémon.
#[test]
fn test_piplup_ex_bratty_bubble_attaches_water_to_bench() {
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::C2025PiplupEx).with_energy(vec![EnergyType::Water]),
            PlayedCard::from_id(CardId::A1211Snorlax),
        ],
        vec![PlayedCard::from_id(CardId::B4197WailordEx)],
    );
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(CardId::C2025PiplupEx, 0),
        is_stack: false,
    });
    let (actor, choices) = game.get_state_clone().generate_possible_actions();
    assert_eq!(actor, 0);
    let attach = choices
        .iter()
        .find(|c| {
            matches!(&c.action, SimpleAction::Attach { attachments, .. }
            if attachments.iter().all(|(_, e, idx)| *idx == 1 && *e == EnergyType::Water))
        })
        .expect("attaching to the Benched Pokémon should be offered")
        .clone();
    game.apply_action(&attach);
    game.play_until_stable();

    let state = game.get_state_clone();
    assert_eq!(state.get_active(1).get_remaining_hp(), 250 - 40);
    assert_eq!(
        state.in_play_pokemon[0][1]
            .as_ref()
            .unwrap()
            .attached_energy,
        vec![EnergyType::Water]
    );
    assert_eq!(state.get_active(0).attached_energy, vec![EnergyType::Water]);
}
