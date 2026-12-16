use super::*;
use deckgym::models::StatusCondition;

/// Pokémon Checkup is not part of either player's turn, so the Checkup that ends Machamp's own
/// turn comes before "your opponent's next turn" and its Knock Outs still give points.
#[test]
fn goal_saving_chop_does_not_deny_the_point_for_a_checkup_knock_out_before_that_turn() {
    let machamp = CardId::C2052Machamp;
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(machamp)
                .with_energy(vec![EnergyType::Fighting; 4])
                .with_remaining_hp(10),
            PlayedCard::from_id(machamp),
        ],
        vec![PlayedCard::from_id(CardId::A1056BlastoiseEx)],
    );
    let mut state = game.get_state_clone();
    state.apply_status_condition(0, 0, StatusCondition::Poisoned);
    game.set_state(state);

    attack(&mut game, machamp);
    end_turn(&mut game, 0);

    let state = game.get_state_clone();
    assert_eq!(state.enumerate_in_play_pokemon(0).count(), 1);
    assert_eq!(state.points, [0, 1]);
}
