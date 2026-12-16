use super::*;
use deckgym::database::get_card_by_enum;

const JIRACHI: CardId = CardId::C2072Jirachi;

/// `jirachi` uses Doom Desire on `defender`, which has a Benched Bulbasaur behind it, and player 0
/// ends their turn.
fn game_after_doom_desire(jirachi: CardId, defender: PlayedCard) -> Game<'static> {
    let mut game = game_with(
        jirachi,
        vec![EnergyType::Metal, EnergyType::Fire],
        vec![defender, PlayedCard::from_id(CardId::A1001Bulbasaur)],
    );
    attack(&mut game, jirachi);
    end_turn(&mut game, 0);
    game
}

fn active_hp(game: &Game<'static>, player: usize) -> (String, u32) {
    let state = game.get_state_clone();
    let active = state.get_active(player);
    (active.get_name(), active.get_remaining_hp())
}

#[test]
fn doom_desire_knocks_out_the_defending_pokemon_at_the_end_of_the_opponents_next_turn() {
    for id in [JIRACHI, CardId::C2132Jirachi] {
        let mut game = game_after_doom_desire(id, PlayedCard::from_id(CardId::B4037WailordEx));
        let state = game.get_state_clone();
        assert!(state.get_active(0).attached_energy.is_empty(), "{id:?}");
        assert_eq!(
            state.discard_energies[0],
            vec![EnergyType::Metal, EnergyType::Fire]
        );
        assert_eq!(active_hp(&game, 1), ("Wailord ex".to_string(), 250));
        assert_eq!(state.points, [0, 0]);

        end_turn(&mut game, 1);
        assert_eq!(active_hp(&game, 1), ("Bulbasaur".to_string(), 70));
        assert_eq!(game.get_state_clone().points, [2, 0], "{id:?}");
    }
}

/// The effect is on the Defending Pokémon, not on the Active Spot, and retreating removes it.
#[test]
fn doom_desire_knocks_out_nothing_if_the_defending_pokemon_retreats() {
    let mut game = game_after_doom_desire(
        JIRACHI,
        PlayedCard::from_id(CardId::B4037WailordEx).with_energy(vec![EnergyType::Water; 4]),
    );
    let retreat = SimpleAction::Retreat(1);
    assert!(is_legal(&game, &retreat));
    game.apply_action(&Action {
        actor: 1,
        action: retreat,
        is_stack: false,
    });
    end_turn(&mut game, 1);

    let state = game.get_state_clone();
    assert_eq!(active_hp(&game, 1), ("Bulbasaur".to_string(), 70));
    assert_eq!(state.enumerate_in_play_pokemon(1).count(), 2);
    assert_eq!(state.points, [0, 0]);
}

/// Clear Veil prevents effects of the opponent's attacks, and this is one.
#[test]
fn doom_desire_does_not_affect_a_clear_veil_holder() {
    let mut game = game_after_doom_desire(
        JIRACHI,
        PlayedCard::from_id(CardId::B4037WailordEx)
            .with_tool(get_card_by_enum(CardId::B4149ClearVeil)),
    );
    end_turn(&mut game, 1);
    assert_eq!(active_hp(&game, 1), ("Wailord ex".to_string(), 250));
    assert_eq!(game.get_state_clone().points, [0, 0]);
}
