use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
    Game,
};

/// A game where `attacker` is player 0's lone Active Pokémon, holding `energy`.
fn game_with(
    attacker: CardId,
    energy: Vec<EnergyType>,
    opponent_board: Vec<PlayedCard>,
) -> Game<'static> {
    get_test_game_with_board(
        vec![PlayedCard::from_id(attacker).with_energy(energy)],
        opponent_board,
    )
}

/// Player 0 uses the first attack of `attacker`.
fn attack(game: &mut Game<'static>, attacker: CardId) {
    game.apply_action(&Action {
        actor: 0,
        action: attack_action(attacker, 0),
        is_stack: false,
    });
}

/// `actor` ends their turn; a forced promotion and the next player's draw are then resolved.
fn end_turn(game: &mut Game<'static>, actor: usize) {
    game.apply_action(&Action {
        actor,
        action: SimpleAction::EndTurn,
        is_stack: false,
    });
    game.play_until_stable();
}

/// Whether `action` is legal right now.
fn is_legal(game: &Game<'static>, action: &SimpleAction) -> bool {
    let (_, actions) = game.get_state_clone().generate_possible_actions();
    actions.iter().any(|possible| possible.action == *action)
}

mod bisharp_kingambit;
mod dragapult;
mod jirachi;
mod lechonk;
mod machamp;
