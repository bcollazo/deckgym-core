use super::*;
use deckgym::database::get_card_by_enum;

const BISHARP: CardId = CardId::C2065Bisharp;
const KINGAMBIT: CardId = CardId::C2066Kingambit;

#[test]
fn slashing_strike_cannot_be_used_again_during_the_next_turn_only() {
    for (id, damage) in [(BISHARP, 90), (KINGAMBIT, 130)] {
        let mut game = game_with(
            id,
            vec![EnergyType::Darkness; 3],
            vec![PlayedCard::from_id(CardId::B4037WailordEx)],
        );
        let slashing_strike = attack_action(id, 0);
        assert!(is_legal(&game, &slashing_strike), "{id:?}");
        attack(&mut game, id);
        let hp = game.get_state_clone().get_active(1).get_remaining_hp();
        assert_eq!(hp, 250 - damage, "{id:?}");

        end_turn(&mut game, 0);
        end_turn(&mut game, 1);
        assert_eq!(game.get_state_clone().current_player, 0);
        assert!(is_legal(&game, &SimpleAction::EndTurn), "{id:?}");
        assert!(!is_legal(&game, &slashing_strike), "{id:?}");

        end_turn(&mut game, 0);
        end_turn(&mut game, 1);
        assert!(is_legal(&game, &slashing_strike), "{id:?}");
    }
}

/// The effect is on "this Pokémon", and evolving removes it.
#[test]
fn kingambit_can_use_slashing_strike_the_turn_after_bisharp_did() {
    let mut game = game_with(
        BISHARP,
        vec![EnergyType::Darkness; 3],
        vec![PlayedCard::from_id(CardId::B4037WailordEx)],
    );
    attack(&mut game, BISHARP);
    end_turn(&mut game, 0);
    end_turn(&mut game, 1);

    let mut state = game.get_state_clone();
    state.hands[0] = vec![get_card_by_enum(KINGAMBIT)];
    game.set_state(state);
    assert!(!is_legal(&game, &attack_action(BISHARP, 0)));
    let evolve = SimpleAction::Evolve {
        evolution: get_card_by_enum(KINGAMBIT),
        in_play_idx: 0,
        from_deck: false,
    };
    assert!(is_legal(&game, &evolve));
    game.apply_action(&Action {
        actor: 0,
        action: evolve,
        is_stack: false,
    });

    assert!(is_legal(&game, &attack_action(KINGAMBIT, 0)));
    attack(&mut game, KINGAMBIT);
    let state = game.get_state_clone();
    assert_eq!(state.get_active(1).get_remaining_hp(), 250 - 90 - 130);
}
