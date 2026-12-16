use deckgym::{
    actions::Action,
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
mod dragapult;
mod lechonk;
