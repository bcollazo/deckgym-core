use log::{trace, LevelFilter};
use rand::rngs::StdRng;
use std::fmt::Write;
use std::vec;
use std::{fmt, fmt::Debug, fs, io, path::Path};

use crate::actions::{forecast_action, Action, SimpleAction};
use crate::card_ids::CardId;
use crate::models::{TrainerCard, TrainerType};
use crate::trainer_identity::canonical_trainer_id;
use crate::{Deck, State};

use super::Player;

// Type alias for value functions
// Takes a state and player index, returns a score
// Using Box<dyn Fn> to allow closures with captured variables
pub type ValueFunction = Box<dyn Fn(&State, usize) -> f64>;

/// Refinements of the plain search, mostly about when to play the turn's one Supporter. Each is
/// a switch so that it can be measured on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tactics {
    /// A choice that completes an action (the target of Cyrus, the opponent's answer to Sabrina)
    /// costs no search depth, and the search does not stop in the middle of one. Without this a
    /// Supporter with a choice uses two of the plies, so little of what it sets up is seen: the
    /// knockout after Cyrus, or after an Ability damages the Pokémon that Cyrus then brings up.
    pub free_choices: bool,
    /// Copycat after the rest of the hand, and before the turn ends if it nets cards.
    pub copycat_last: bool,
}

impl Tactics {
    pub const NONE: Self = Self {
        free_choices: false,
        copycat_last: false,
    };
    pub const ALL: Self = Self {
        free_choices: true,
        copycat_last: true,
    };
}

impl Default for Tactics {
    fn default() -> Self {
        Self::ALL
    }
}

struct DebugStateNode {
    acting_player: usize,
    children: Vec<DebugActionNode>,
    proba: f64,
    value: f64,
}

struct DebugActionNode {
    action: Action,
    children: Vec<DebugStateNode>,
    value: f64,
}

pub struct ExpectiMiniMaxPlayer {
    pub deck: Deck,
    pub max_depth: usize, // max_depth = 1 it should be value function player
    pub write_debug_trees: bool,
    pub value_function: ValueFunction,
    pub tactics: Tactics,
}

impl Player for ExpectiMiniMaxPlayer {
    fn decision_fn(
        &mut self,
        rng: &mut StdRng,
        state: &State,
        possible_actions: &[Action],
    ) -> Action {
        let myself = possible_actions[0].actor;

        // Create a tree for debugging purposes
        let mut root = DebugStateNode {
            acting_player: myself,
            children: vec![],
            proba: 1.0,
            value: 0.0,
        };

        // Get value for each possible action
        let original_level = log::max_level();
        log::set_max_level(LevelFilter::Info); // Temporarily silence debug and trace logs
        let free_choices = self.tactics.free_choices;
        let is_free = free_choices && possible_actions[0].is_stack;
        let mut scores: Vec<f64> = Vec::with_capacity(possible_actions.len());
        for action in possible_actions.iter() {
            let (score, action_node) = expected_value_function(
                rng,
                state,
                action,
                self.max_depth - usize::from(!is_free),
                myself,
                &self.value_function,
                free_choices,
            );
            scores.push(score);
            root.children.push(action_node);
        }
        let best_idx = self.order_turn(state, possible_actions, &scores);
        log::set_max_level(original_level); // Restore the original logging level

        trace!("Scores: {scores:?}");
        let best_score = scores[best_idx];
        root.value = best_score;

        // Output Tree in Dot format for visualization if enabled
        if self.write_debug_trees {
            let folder = "expectiminimax_trees";
            fs::create_dir_all(folder).unwrap();

            // Find next available filename to avoid overwriting
            let mut counter = 0;
            let filename = loop {
                let candidate = format!(
                    "{}/expectiminimax_tree_turn{}_p{}_{}.dot",
                    folder, state.turn_count, myself, counter
                );
                if !Path::new(&candidate).exists() {
                    break candidate;
                }
                counter += 1;
            };
            save_tree_as_dot(&root, state, filename).unwrap();
        }

        // You can now use both best_idx and best_score as needed
        possible_actions[best_idx].clone()
    }

    fn get_deck(&self) -> Deck {
        self.deck.clone()
    }
}

impl ExpectiMiniMaxPlayer {
    /// The action to take now: the one the search scored best, unless the order of the turn
    /// matters in a way the search cannot see.
    ///
    /// The value functions count cards in hand without looking at them, random draws look alike
    /// in either order, and actions that commute tie. So the search has no opinion on when in
    /// the turn to shuffle the hand away.
    fn order_turn(&self, state: &State, actions: &[Action], scores: &[f64]) -> usize {
        let tactics = self.tactics;
        let pick = best_index(scores, |_| true).expect("There is at least one action");
        let myself = actions[pick].actor;
        let hand = &state.hands[myself];
        let playing = |id| actions.iter().position(|a| trainer_id(a) == Some(id));

        if ends_turn(&actions[pick]) {
            let nets_cards = state.hands[(myself + 1) % 2].len() >= hand.len();
            return playing(CardId::B1225Copycat)
                .filter(|_| tactics.copycat_last && nets_cards)
                .unwrap_or(pick);
        }
        // A playable card shuffled away by Copycat is a card lost, so when something else is
        // worth doing first, do that; Copycat is still there afterwards.
        let is_copycat = |i: usize| trainer_id(&actions[i]) == Some(CardId::B1225Copycat);
        if tactics.copycat_last && is_copycat(pick) {
            return best_index(scores, |i| !is_copycat(i))
                .filter(|&i| leaves_copycat_playable(&actions[i]))
                .unwrap_or(pick);
        }
        pick
    }
}

/// Index of the highest score among the actions that `keep` accepts.
fn best_index(scores: &[f64], keep: impl Fn(usize) -> bool) -> Option<usize> {
    (0..scores.len())
        .filter(|&i| keep(i))
        .max_by(|&a, &b| scores[a].partial_cmp(&scores[b]).unwrap())
}

fn played_trainer(action: &Action) -> Option<&TrainerCard> {
    match &action.action {
        SimpleAction::Play { trainer_card } => Some(trainer_card),
        _ => None,
    }
}

/// The Trainer this action plays, as the first printing of its effect.
fn trainer_id(action: &Action) -> Option<CardId> {
    played_trainer(action).and_then(canonical_trainer_id)
}

fn is_supporter(action: &Action) -> bool {
    played_trainer(action)
        .is_some_and(|trainer| trainer.trainer_card_type == TrainerType::Supporter)
}

fn ends_turn(action: &Action) -> bool {
    matches!(
        action.action,
        SimpleAction::Attack(_) | SimpleAction::EndTurn
    )
}

/// Whether to take this action ahead of Copycat. Another Supporter would use up the turn's one
/// Supporter, and a retreat is better decided with the new hand.
fn leaves_copycat_playable(action: &Action) -> bool {
    !ends_turn(action)
        && !is_supporter(action)
        && !matches!(action.action, SimpleAction::Retreat(_))
}

fn expected_value_function(
    rng: &mut StdRng,
    state: &State,
    action: &Action,
    depth: usize,
    myself: usize,
    value_function: &ValueFunction,
    free_choices: bool,
) -> (f64, DebugActionNode) {
    let indent = "\t".repeat(10 - depth.min(10));
    trace!("{indent}E({myself}) depth left: {depth} action: {action:?}");

    let (probabilities, mutations) = forecast_action(state, action).into_branches();
    let mut outcomes: Vec<State> = vec![];
    for mutation in mutations {
        let mut state_copy = state.clone();
        mutation(rng, &mut state_copy, action);
        outcomes.push(state_copy);
    }

    // Mantain node
    let mut scores = vec![];
    let mut action_node = DebugActionNode {
        action: action.clone(),
        children: vec![],
        value: 0.0,
    };
    for (prob, outcome) in probabilities.iter().zip(outcomes.iter()) {
        let (score, mut state_node) =
            expectiminimax(rng, outcome, depth, myself, value_function, free_choices);
        scores.push(score);
        state_node.proba = *prob;
        action_node.children.push(state_node);
    }

    let score = probabilities
        .iter()
        .zip(scores.iter())
        .map(|(p, s)| p * s)
        .sum::<f64>();

    action_node.value = score;
    trace!("{indent}E({myself}) action: {action:?} score: {score}");
    (score, action_node)
}

fn expectiminimax(
    rng: &mut StdRng,
    state: &State,
    depth: usize,
    myself: usize,
    value_function: &ValueFunction,
    free_choices: bool,
) -> (f64, DebugStateNode) {
    // A pending choice belongs to the action that asked for it
    let is_free = free_choices && !state.move_generation_stack.is_empty();
    if state.is_game_over() || state.current_player != myself || (depth == 0 && !is_free) {
        let score = value_function(state, myself);
        let state_node = DebugStateNode {
            acting_player: state.current_player,
            children: vec![],
            proba: 1.0,
            value: score,
        };
        return (score, state_node);
    }

    let (actor, actions) = state.generate_possible_actions();
    let depth = depth - usize::from(!is_free);
    if actor == myself {
        // We are in maximing mode.
        let mut scores: Vec<f64> = Vec::with_capacity(actions.len());
        let mut children = vec![];
        for action in actions.iter() {
            let (score, action_node) = expected_value_function(
                rng,
                state,
                action,
                depth,
                myself,
                value_function,
                free_choices,
            );
            scores.push(score);
            children.push(action_node);
        }
        let best_score = scores.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let state_node = DebugStateNode {
            acting_player: actor,
            children,
            proba: 0.0, // this will get set by parent
            value: best_score,
        };
        (best_score, state_node)
    } else {
        // TODO: If minimizing, we can't just generate_possible_actions since
        //  not everything is public information. So we would have to have
        //  our own version of it that only returns the actions that are
        let mut scores: Vec<f64> = Vec::with_capacity(actions.len());
        let mut children: Vec<DebugActionNode> = Vec::new();
        for action in actions.iter() {
            let (score, action_node) = expected_value_function(
                rng,
                state,
                action,
                depth,
                myself,
                value_function,
                free_choices,
            );
            scores.push(score);
            children.push(action_node);
        }
        let best_score = scores.iter().cloned().fold(f64::INFINITY, f64::min);
        let state_node = DebugStateNode {
            acting_player: actor,
            children,
            proba: 0.0, // this will get set by parent
            value: best_score,
        };
        (best_score, state_node)
    }
}

impl Debug for ExpectiMiniMaxPlayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ExpectiMiniMaxPlayer")
    }
}

fn save_tree_as_dot(root: &DebugStateNode, root_state: &State, filename: String) -> io::Result<()> {
    let dot_representation = generate_dot(root, root_state);
    fs::write(filename, dot_representation)
}

fn generate_dot(root: &DebugStateNode, root_state: &State) -> String {
    let mut dot = String::new();
    writeln!(dot, "digraph GameTree {{").unwrap();
    writeln!(dot, "    rankdir=TB;").unwrap();
    writeln!(dot, "    node [shape=box];").unwrap();

    // Add info node with root state debug string
    let debug_str = root_state
        .debug_string()
        .replace('"', "'")
        .replace('\n', "\\l")
        + "\\l";
    writeln!(
        dot,
        "    info [label=\"{}\", shape=box, style=filled, fillcolor=lightyellow, align=left];",
        debug_str
    )
    .unwrap();

    let mut state_counter = 0;
    let mut action_counter = 0;

    generate_dot_recursive(
        root,
        &mut dot,
        &mut state_counter,
        &mut action_counter,
        0,
        root.acting_player,
    );

    writeln!(dot, "}}").unwrap();
    dot
}

fn generate_dot_recursive(
    state: &DebugStateNode,
    dot: &mut String,
    state_counter: &mut usize,
    action_counter: &mut usize,
    current_state_id: usize,
    myself: usize,
) {
    // Define the state node with color based on acting player
    let color = if state.acting_player == myself {
        "lightgreen"
    } else {
        "lightcoral"
    };
    writeln!(
        dot,
        "    s{} [label=\"State\\nPlayer: {}\\nProba: {:.3}\\nValue: {:.3}\", style=filled, fillcolor={}];",
        current_state_id,
        state.acting_player,
        state.proba,
        state.value,
        color
    ).unwrap();

    // Process each action child
    for action_node in &state.children {
        *action_counter += 1;
        let action_id = *action_counter;

        // Define the action node (neutral color)
        writeln!(
            dot,
            "    a{} [label=\"P{} {}\\n{:?}\\nValue: {:.3}\", shape=ellipse, style=filled, fillcolor=lightgrey];",
            action_id,
            action_node.action.actor,
            action_node.action.is_stack,
            action_node.action.action,
            action_node.value
        ).unwrap();

        // Edge from state to action
        writeln!(dot, "    s{} -> a{};", current_state_id, action_id).unwrap();

        // Process each state child of this action
        for child_state in &action_node.children {
            *state_counter += 1;
            let child_state_id = *state_counter;

            // Edge from action to child state
            writeln!(dot, "    a{} -> s{};", action_id, child_state_id).unwrap();

            // Recursively process the child state
            generate_dot_recursive(
                child_state,
                dot,
                state_counter,
                action_counter,
                child_state_id,
                myself,
            );
        }
    }
}
