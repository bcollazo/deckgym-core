use deckgym::{
    actions::Action,
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

/// Bellossom - Petal Blizzard: 40 damage to each of the opponent's Pokémon, Active and Benched.
#[test]
fn test_bellossom_petal_blizzard_hits_every_opponent_pokemon() {
    for card_id in [CardId::C2003Bellossom, CardId::C2089Bellossom] {
        let mut game = get_test_game_with_board(
            vec![PlayedCard::from_id(card_id)
                .with_energy(vec![EnergyType::Grass, EnergyType::Grass])],
            vec![
                PlayedCard::from_id(CardId::A1211Snorlax),
                PlayedCard::from_id(CardId::A1001Bulbasaur),
                PlayedCard::from_id(CardId::A1053Squirtle),
            ],
        );

        game.apply_action(&Action {
            actor: 0,
            action: attack_action(card_id, 0),
            is_stack: false,
        });
        game.play_until_stable();

        let state = game.get_state_clone();
        assert_eq!(state.get_active(1).get_remaining_hp(), 110);
        assert_eq!(
            state.in_play_pokemon[1][1]
                .as_ref()
                .unwrap()
                .get_remaining_hp(),
            30
        );
        assert_eq!(
            state.in_play_pokemon[1][2]
                .as_ref()
                .unwrap()
                .get_remaining_hp(),
            20
        );
        // The attacker is untouched.
        assert_eq!(state.get_active(0).get_remaining_hp(), 130);
    }
}
