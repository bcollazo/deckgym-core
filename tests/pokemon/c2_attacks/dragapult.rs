use super::*;
use deckgym::actions::SimpleAction;

const ENERGY: [EnergyType; 3] = [EnergyType::Fire, EnergyType::Psychic, EnergyType::Water];

#[test]
fn dragon_darts_does_60_to_two_different_chosen_pokemon_on_both_printings() {
    for id in [CardId::C2075Dragapult, CardId::C2097Dragapult] {
        let mut game = game_with(
            id,
            ENERGY.to_vec(),
            vec![
                PlayedCard::from_id(CardId::A1211Snorlax),
                PlayedCard::from_id(CardId::A1129MewtwoEx),
                PlayedCard::from_id(CardId::B4197WailordEx),
            ],
        );
        attack(&mut game, id);

        let (actor, choices) = game.get_state_clone().generate_possible_actions();
        assert_eq!(actor, 0);
        let targets: Vec<_> = choices
            .iter()
            .map(|choice| match &choice.action {
                SimpleAction::ApplyDamage { targets, .. } => targets.clone(),
                other => panic!("unexpected choice: {other:?}"),
            })
            .collect();
        let pair = |a: usize, b: usize| vec![(60, 1, a), (60, 1, b)];
        assert_eq!(targets, vec![pair(0, 1), pair(0, 2), pair(1, 2)]);

        // Both Benched Pokémon: the Active one is untouched, and no Energy is discarded.
        game.apply_action(&choices[2]);
        let state = game.get_state_clone();
        let hp: Vec<u32> = state
            .enumerate_in_play_pokemon(1)
            .map(|(_, pokemon)| pokemon.get_remaining_hp())
            .collect();
        assert_eq!(hp, vec![150, 150 - 60, 250 - 60], "{id:?}");
        assert_eq!(state.get_active(0).attached_energy, ENERGY);
    }
}

#[test]
fn dragon_darts_hits_a_lone_pokemon_once() {
    let id = CardId::C2075Dragapult;
    let mut game = game_with(
        id,
        ENERGY.to_vec(),
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    attack(&mut game, id);
    game.play_until_stable();
    assert_eq!(
        game.get_state_clone().get_active(1).get_remaining_hp(),
        150 - 60
    );
}
