use core::panic;
use std::{iter, vec};

use log::debug;

use crate::{
    actions::{
        abilities::AbilityMechanic, ability_mechanic_from_effect, get_ability_mechanic,
        handle_damage_only, handle_knockouts, AttackCostCondition, Mechanic, SimpleAction,
        EFFECT_MECHANIC_MAP,
    },
    card_ids::CardId,
    effects::{CardEffect, TurnEffect},
    hooks::retreat::get_retreat_cost,
    models::{
        Attack, Card, EnergyType, PlayedCard, StatusCondition, TrainerCard, TrainerType,
        BASIC_STAGE,
    },
    stadiums::{
        get_arena_of_antiquity_damage_bonus, get_training_area_damage_bonus,
        is_bounded_field_active, is_hiking_trail_active, is_soothing_shore_active,
        is_sunken_temple_active,
    },
    tools::has_tool,
    State,
};

fn is_fossil(trainer_card: &TrainerCard) -> bool {
    trainer_card.trainer_card_type == TrainerType::Fossil
}

const ANCIENT_POKEMON_NAMES: [&str; 11] = [
    "Brute Bonnet",
    "Slither Wing",
    "Scream Tail",
    "Flutter Mane ex",
    "Great Tusk",
    "Sandy Shocks",
    "Koraidon ex",
    "Roaring Moon",
    "Walking Wake",
    "Gouging Fire",
    "Raging Bolt",
];

pub fn is_ancient_pokemon(pokemon_name: &str) -> bool {
    ANCIENT_POKEMON_NAMES.contains(&pokemon_name)
}

const FUTURE_POKEMON_NAMES: [&str; 11] = [
    "Iron Moth",
    "Iron Bundle ex",
    "Iron Hands",
    "Iron Thorns",
    "Miraidon ex",
    "Iron Valiant",
    "Iron Leaves",
    "Iron Boulder",
    "Iron Crown",
    "Iron Jugulis",
    "Iron Treads",
];

pub fn is_future_pokemon(pokemon_name: &str) -> bool {
    FUTURE_POKEMON_NAMES.contains(&pokemon_name)
}

// Ultra Beasts
// TODO: Move this to a field in PokemonCard and database in the future
const ULTRA_BEAST_NAMES: [&str; 14] = [
    "Buzzwole ex",
    "Blacephalon",
    "Kartana",
    "Pheromosa",
    "Xurkitree",
    "Nihilego",
    "Guzzlord ex",
    "Poipole",
    "Naganadel",
    "Stakataka",
    "Celesteela",
    "Dawn Wings Necrozma",
    "Dusk Mane Necrozma",
    "Ultra Necrozma",
];

pub fn is_ultra_beast(pokemon_name: &str) -> bool {
    ULTRA_BEAST_NAMES.contains(&pokemon_name)
}

/// Every Ultra Beast name, for cards that phrase an effect as "all of your Ultra Beasts"
/// (e.g. Beast Wall) and need to feed a name list into a `TurnEffect`.
pub fn ultra_beast_names() -> &'static [&'static str] {
    &ULTRA_BEAST_NAMES
}

pub fn to_playable_card(card: &Card, played_this_turn: bool) -> PlayedCard {
    let base_hp = match card {
        Card::Pokemon(pokemon_card) => pokemon_card.hp,
        Card::Trainer(trainer_card) => {
            if is_fossil(trainer_card) {
                40
            } else {
                panic!("Unplayable Trainer Card: {:?}", trainer_card);
            }
        }
    };
    PlayedCard::new(card.clone(), 0, base_hp, vec![], played_this_turn, vec![])
}

pub(crate) fn get_stage(played_card: &PlayedCard) -> u8 {
    match &played_card.card {
        Card::Pokemon(pokemon_card) => pokemon_card.stage,
        Card::Trainer(trainer_card) => {
            if is_fossil(trainer_card) {
                BASIC_STAGE // Fossils are considered basic for stage purposes
            } else {
                panic!("Trainer cards do not have a stage")
            }
        }
    }
}

// TODO: Deprecated. Use PokemonCard::can_evolve_into instead.
pub(crate) fn can_evolve_into(evolution_card: &Card, base_pokemon: &PlayedCard) -> bool {
    base_pokemon.card.can_evolve_into(evolution_card)
}

/// Called when a Pokémon evolves.
///
/// Reads the Ability off the card rather than the board on purpose: `to_card` is by definition an
/// Evolution (Stage 1 or 2), so Alolan Muk's Power of Alchemy — which only removes the Abilities
/// of *Basic* Pokémon — can never apply to it.
pub(crate) fn on_evolve(
    actor: usize,
    state: &mut State,
    to_card: &Card,
    in_play_idx: usize,
    from_hand: bool,
) {
    if !from_hand {
        return;
    }

    match get_ability_mechanic(to_card) {
        Some(AbilityMechanic::DrawCardsOnEvolve { amount }) => {
            state.move_generation_stack.push((
                actor,
                vec![
                    SimpleAction::DrawCard {
                        amount: *amount as u8,
                    },
                    SimpleAction::Noop,
                ],
            ));
        }
        Some(AbilityMechanic::HealTypedPokemonOnEvolve {
            energy_type,
            amount,
        }) => {
            let possible_moves: Vec<SimpleAction> = state
                .enumerate_in_play_pokemon(actor)
                .filter(|(_, pokemon)| pokemon.is_damaged() && pokemon.is_type(*energy_type))
                .map(|(in_play_idx, _)| SimpleAction::Heal {
                    in_play_idx,
                    amount: *amount,
                    cure_status: false,
                })
                .chain(iter::once(SimpleAction::Noop))
                .collect();

            if possible_moves.len() > 1 {
                state.move_generation_stack.push((actor, possible_moves));
            }
        }
        Some(AbilityMechanic::AttachEnergyFromZoneToActiveTypedOnEvolve { energy_type }) => {
            state.move_generation_stack.push((
                actor,
                vec![
                    SimpleAction::Attach {
                        attachments: vec![(1, *energy_type, 0)],
                        is_turn_energy: false,
                    },
                    SimpleAction::Noop,
                ],
            ));
        }
        Some(AbilityMechanic::DamageOpponentActiveOnEvolve { amount }) => {
            state.move_generation_stack.push((
                actor,
                vec![
                    SimpleAction::ApplyDamage {
                        attacking_ref: (actor, 0),
                        targets: vec![(*amount, (actor + 1) % 2, 0)],
                        is_from_active_attack: false,
                    },
                    SimpleAction::Noop,
                ],
            ));
        }
        Some(AbilityMechanic::CoinFlipParalyzeOpponentActiveOnEvolve)
        | Some(AbilityMechanic::PutRandomToolsFromDiscardToHandOnEvolve { .. })
        | Some(AbilityMechanic::TakeItemsFromTopOfDeckOnEvolve { .. })
        | Some(AbilityMechanic::PutSupporterFromDiscardToHandOnEvolve)
        | Some(AbilityMechanic::OpponentShuffleHandAndDrawPerRemainingPointOnEvolve)
        | Some(AbilityMechanic::PreventAllDamageAndEffectsOnEvolve) => {
            offer_on_evolve_ability(actor, state, in_play_idx);
        }
        Some(AbilityMechanic::PutRandomNamedFromDeckOnBenchOnEvolve { name }) => {
            let has_target = state.decks[actor]
                .cards
                .iter()
                .any(|card| card.get_name() == *name);
            let has_space = state.in_play_pokemon[actor]
                .iter()
                .any(|slot| slot.is_none());
            if has_target && has_space {
                offer_on_evolve_ability(actor, state, in_play_idx);
            }
        }
        Some(AbilityMechanic::DiscardRandomEnergyFromOpponentActiveOnEvolve) => {
            let opponent = (actor + 1) % 2;
            let has_energy = state
                .maybe_get_active(opponent)
                .is_some_and(|active| !active.attached_energy.is_empty());
            if has_energy {
                state.move_generation_stack.push((
                    actor,
                    vec![
                        SimpleAction::DiscardRandomOpponentActiveEnergy,
                        SimpleAction::Noop,
                    ],
                ));
            }
        }
        Some(AbilityMechanic::PoisonAndBurnOpponentActiveOnEvolve) => {
            state.move_generation_stack.push((
                actor,
                vec![
                    SimpleAction::ApplyStatusesToOpponentActive {
                        conditions: vec![StatusCondition::Poisoned, StatusCondition::Burned],
                    },
                    SimpleAction::Noop,
                ],
            ));
        }
        Some(AbilityMechanic::MoveRandomEnergyFromOpponentActiveToSelfOnEvolve) => {
            let opponent = (actor + 1) % 2;
            let has_energy = state
                .maybe_get_active(opponent)
                .is_some_and(|active| !active.attached_energy.is_empty());
            if has_energy {
                state.move_generation_stack.push((
                    actor,
                    vec![
                        SimpleAction::MoveOpponentActiveEnergyToSelf {
                            to_in_play_idx: in_play_idx,
                        },
                        SimpleAction::Noop,
                    ],
                ));
            }
        }
        _ => {}
    }
}

/// Offers an optional on-evolve ability as a `UseAbility` / `Noop` choice. The ability's own
/// logic (including any coin flip) then runs through the regular `forecast_ability` pathway.
fn offer_on_evolve_ability(actor: usize, state: &mut State, in_play_idx: usize) {
    state.move_generation_stack.push((
        actor,
        vec![SimpleAction::UseAbility { in_play_idx }, SimpleAction::Noop],
    ));
}

/// Called when a basic Pokémon is placed from hand onto the bench (index > 0). The Pokémon is
/// already in play at `bench_idx`, so its Ability is read off the board: every Pokémon reaching
/// this hook is a Basic, and Alolan Muk's Power of Alchemy can have removed its Ability.
pub(crate) fn on_bench_from_hand(actor: usize, state: &mut State, bench_idx: usize) {
    // These optional on-play abilities require the owner's turn. Setup is
    // before any turn; queuing them there can leave stale slot references
    // after another setup effect switches Pokemon.
    if state.turn_count == 0 || actor != state.current_player {
        return;
    }
    let mechanic = state.in_play_pokemon[actor][bench_idx]
        .as_ref()
        .and_then(|pokemon| pokemon.ability_mechanic());
    match mechanic {
        Some(AbilityMechanic::LegendaryDrive) => {
            if state.maybe_get_active(actor).is_none() {
                return;
            }
            debug!("Legendary Drive: offering switch to active");
            state.move_generation_stack.push((
                actor,
                vec![
                    SimpleAction::UseAbility {
                        in_play_idx: bench_idx,
                    },
                    SimpleAction::Noop,
                ],
            ));
        }
        Some(AbilityMechanic::HealActiveTypedOnBench { energy_type, .. }) => {
            let heals_anyone = state
                .maybe_get_active(actor)
                .is_some_and(|active| active.is_damaged() && active.is_type(*energy_type));
            if !heals_anyone {
                return;
            }
            debug!("Hospitality: offering to heal the Active Pokemon");
            state.move_generation_stack.push((
                actor,
                vec![
                    SimpleAction::UseAbility {
                        in_play_idx: bench_idx,
                    },
                    SimpleAction::Noop,
                ],
            ));
        }
        Some(AbilityMechanic::AncientRoar) => {
            let opponent = (actor + 1) % 2;
            if state.enumerate_bench_pokemon(opponent).next().is_none() {
                return;
            }
            debug!("Ancient Roar: offering force-switch of opponent's active");
            state.move_generation_stack.push((
                actor,
                vec![
                    SimpleAction::UseAbility {
                        in_play_idx: bench_idx,
                    },
                    SimpleAction::Noop,
                ],
            ));
        }
        _ => {}
    }
}

/// Called when a basic Pokémon is played to the bench from hand
pub(crate) fn on_end_turn(player_ending_turn: usize, state: &mut State) {
    // Check if active Pokémon has an end-of-turn ability
    let active = state.get_active(player_ending_turn);
    if let Some(mechanic) = active.ability_mechanic() {
        if matches!(
            mechanic,
            AbilityMechanic::EndTurnDrawCardIfActive { amount: 1 }
        ) {
            debug!("Legendary Pulse: Drawing a card");
            state.maybe_draw_card(player_ending_turn);
        }
        if let AbilityMechanic::EndTurnHealSelfIfActive { amount } = mechanic {
            debug!("Full-Mouth Manner: Healing 20 damage from active");
            let active = state.get_active_mut(player_ending_turn);
            active.heal(*amount);
        }
    }

    // Process delayed damage effects on active Pokemon
    // Delayed damage triggers at the end of the opponent's turn (when their turn ends, the effect expires)
    let total_delayed_damage: u32 = state
        .get_active(player_ending_turn)
        .get_effects()
        .iter()
        .filter_map(|(effect, _)| {
            if let CardEffect::DelayedDamage { amount } = effect {
                Some(*amount)
            } else {
                None
            }
        })
        .sum();

    if total_delayed_damage > 0 {
        debug!(
            "Delayed damage: Applying {} damage to active Pokemon",
            total_delayed_damage
        );
        // The opponent is the source of the delayed damage (they used the attack that caused it)
        let opponent = (player_ending_turn + 1) % 2;
        // Deferred knockout check — see the comment on `apply_deceptive_needle_damage` below.
        handle_damage_only(
            state,
            (opponent, 0), // Opponent's active Pokemon as the source
            &[(total_delayed_damage, player_ending_turn, 0)], // Target is current player's active
            false,         // Not from an active attack (it's a delayed effect)
            DamageModifierContext::default(),
        );
    }

    // Process delayed spot damage effects from turn effects (e.g. Meowscarada ex's Flower Trick).
    // These target a board position, so they hit whichever Pokémon occupies the spot at trigger time.
    let triggered_spot_damages: Vec<(usize, usize, usize, u32)> = state
        .get_current_turn_effects()
        .into_iter()
        .filter_map(|effect| match effect {
            TurnEffect::DelayedSpotDamage {
                source_player,
                target_player,
                target_in_play_idx,
                amount,
            } if target_player == player_ending_turn => {
                Some((source_player, target_player, target_in_play_idx, amount))
            }
            _ => None,
        })
        .collect();

    for (source_player, target_player, target_in_play_idx, amount) in triggered_spot_damages {
        if state.in_play_pokemon[target_player][target_in_play_idx].is_none() {
            continue;
        }

        debug!(
            "Delayed spot damage: Applying {} damage to player {} slot {}",
            amount, target_player, target_in_play_idx
        );
        // Deferred knockout check — see the comment on `apply_deceptive_needle_damage` below.
        handle_damage_only(
            state,
            (source_player, 0),
            &[(amount, target_player, target_in_play_idx)],
            false,
            DamageModifierContext::default(),
        );
    }

    // Process delayed spot KNOCK OUTS (Armaldo's Abyssal Drop). Like the spot damage above these
    // target a board position, but they are not damage: whatever occupies the spot is Knocked Out
    // regardless of damage reduction or prevention.
    let mut triggered_knock_outs: Vec<(usize, usize, usize)> = state
        .get_current_turn_effects()
        .into_iter()
        .filter_map(|effect| match effect {
            TurnEffect::DelayedSpotKnockOut {
                source_player,
                target_player,
                target_in_play_idx,
            } if target_player == player_ending_turn => {
                Some((source_player, target_player, target_in_play_idx))
            }
            _ => None,
        })
        .collect();

    // Jirachi's Doom Desire knocks out the marked Pokémon itself, which is still Active: leaving
    // the Active Spot would have removed the mark.
    if state
        .get_active(player_ending_turn)
        .has_effect(&CardEffect::DelayedKnockOut)
    {
        let opponent = (player_ending_turn + 1) % 2;
        triggered_knock_outs.push((opponent, player_ending_turn, 0));
    }

    for (source_player, target_player, target_in_play_idx) in triggered_knock_outs {
        let Some(target) = state.in_play_pokemon[target_player][target_in_play_idx].as_mut() else {
            continue;
        };
        debug!(
            "Delayed knock out: Knocking out player {} slot {}",
            target_player, target_in_play_idx
        );
        let remaining_hp = target.get_remaining_hp();
        target.apply_damage(remaining_hp);
        handle_knockouts(state, (source_player, 0), false);
    }

    // Discard self-discarding Tools from the opponent's Pokémon at the end of this player's turn.
    // ("discard it at the end of your opponent's turn" — the tool owner is the other player)
    let tool_owner = (player_ending_turn + 1) % 2;
    for tool_id in [CardId::B2148MetalCoreBarrier, CardId::C2084GiantBomb] {
        let tool_indices: Vec<usize> = state.in_play_pokemon[tool_owner]
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.as_ref().is_some_and(|p| has_tool(p, tool_id)))
            .map(|(i, _)| i)
            .collect();
        for idx in tool_indices {
            debug!("{tool_id:?}: Discarding at end of opponent's turn");
            state.discard_tool_by_id(tool_owner, idx, tool_id);
        }
    }

    // Check for Zeraora's Thunderclap Flash ability (on first turn only)
    // Turn 1 is player 0's first turn, turn 2 is player 1's first turn
    if state.turn_count == 1 || state.turn_count == 2 {
        // Collect indices first to avoid borrow checker issues
        let zeraora_indices: Vec<usize> = state
            .enumerate_in_play_pokemon(player_ending_turn)
            .filter_map(|(in_play_idx, pokemon)| {
                if matches!(
                    pokemon.ability_mechanic(),
                    Some(AbilityMechanic::EndFirstTurnAttachEnergyToSelf {
                        energy_type: EnergyType::Lightning
                    })
                ) {
                    return Some(in_play_idx);
                }
                None
            })
            .collect();

        // Now attach energy to all Zeraora pokemon
        for in_play_idx in zeraora_indices {
            // At the end of your first turn, take a Lightning Energy from your Energy Zone and attach it to this Pokémon.
            debug!("Zeraora's Thunderclap Flash: Attaching 1 Lightning Energy");
            state.attach_energy_from_zone(
                player_ending_turn,
                in_play_idx,
                EnergyType::Lightning,
                1,
                false,
            );
        }
    }

    // Hiking Trail: At the end of each player's turn, draw cards until they have 3 in hand.
    if is_hiking_trail_active(state) {
        let hand_size = state.hands[player_ending_turn].len();
        if hand_size < 3 {
            let amount = 3 - hand_size;
            debug!(
                "Hiking Trail: Player {} drawing {} card(s) to reach 3 in hand",
                player_ending_turn, amount
            );
            for _ in 0..amount {
                state.maybe_draw_card(player_ending_turn);
            }
        }
    }

    apply_soothing_shore_healing(player_ending_turn, state);

    apply_leftovers_healing(player_ending_turn, state);

    apply_deceptive_needle_damage(player_ending_turn, state);

    // Berries and Bad Dreams say "at the end of each turn", so they belong to both players, but
    // the effects of the player whose turn is ending resolve first. So when Darkrai's owner ends
    // the turn, Bad Dreams hits an Asleep Pokémon before its Lum Berry cures it; when the berry
    // holder's owner ends the turn, the berry resolves first and Bad Dreams finds nothing.
    let other_player = (player_ending_turn + 1) % 2;
    for player in [player_ending_turn, other_player] {
        apply_berry_tools(player, state);
        apply_bad_dreams_damage(player, state);
    }
}

/// Leftovers: At the end of your turn, if the Pokémon this card is attached to is in the Active
/// Spot, heal 10 damage from that Pokémon.
fn apply_leftovers_healing(player_ending_turn: usize, state: &mut State) {
    let Some(active) = state.in_play_pokemon[player_ending_turn][0].as_mut() else {
        return;
    };
    if !has_tool(active, CardId::A3b067Leftovers) {
        return;
    }
    debug!("Leftovers: Healing 10 damage from the Active Pokémon");
    active.heal(10);
}

/// Lum Berry and Sitrus Berry both trigger "at the end of each turn" — that is, at the end of
/// *either* player's turn and for Pokémon belonging to either player, not just the player whose
/// turn is ending. Both discard themselves when they fire, so each is checked once per end of
/// turn across every Pokémon of `player`.
fn apply_berry_tools(player: usize, state: &mut State) {
    // The berry discards *itself*, so the slot is recorded by card id: a Pokémon with two Tool
    // slots (Revavroom) must keep its other Tool.
    let mut to_discard: Vec<(usize, usize, CardId)> = Vec::new();
    for (in_play_idx, slot) in state.in_play_pokemon[player].iter_mut().enumerate() {
        let Some(pokemon) = slot.as_mut() else {
            continue;
        };
        // Lum Berry: "...if the Pokémon this card is attached to is affected by any Special
        // Conditions, it recovers from all of them, and discard this card."
        if has_tool(pokemon, CardId::A2149LumBerry) && pokemon.has_status_condition() {
            debug!("Lum Berry: Curing all Special Conditions and discarding the tool");
            pokemon.cure_status_conditions();
            to_discard.push((player, in_play_idx, CardId::A2149LumBerry));
            continue;
        }
        // Sitrus Berry: "...if the Pokémon this card is attached to has half of its maximum HP
        // or less remaining, heal 30 damage from it. If you do, discard this card."
        if has_tool(pokemon, CardId::B1218SitrusBerry)
            && pokemon.get_remaining_hp() * 2 <= pokemon.get_effective_total_hp()
        {
            debug!("Sitrus Berry: Healing 30 damage and discarding the tool");
            pokemon.heal(30);
            to_discard.push((player, in_play_idx, CardId::B1218SitrusBerry));
        }
    }
    for (player, in_play_idx, berry_id) in to_discard {
        state.discard_tool_by_id(player, in_play_idx, berry_id);
    }
}

/// Deceptive Needle: At the end of your turn, if the [D] Pokémon this card is attached to is in
/// the Active Spot, do 10 damage to your opponent's Active Pokémon.
///
/// The knockout check for this damage is deliberately deferred (see
/// `crate::actions::handle_damage_only` vs. `handle_damage`): the opponent's Active Pokémon may
/// have an ability like Caterpie's Quick Growth that also triggers "at the end of your
/// opponent's turn" and evolves it before the between-turns knockout check runs. If the
/// evolution raises its max HP above the damage already taken, it survives — even if the damage
/// dealt here would otherwise have been lethal. The caller is responsible for running the
/// deferred knockout check (`crate::actions::handle_knockouts`) after such abilities resolve.
fn apply_deceptive_needle_damage(player_ending_turn: usize, state: &mut State) {
    let Some(active) = state.maybe_get_active(player_ending_turn) else {
        return;
    };
    if !has_tool(active, CardId::B4148DeceptiveNeedle) || !active.is_type(EnergyType::Darkness) {
        return;
    }
    let opponent = (player_ending_turn + 1) % 2;
    if state.in_play_pokemon[opponent][0].is_none() {
        return;
    }
    debug!("Deceptive Needle: Doing 10 damage to opponent's Active Pokémon");
    handle_damage_only(
        state,
        (player_ending_turn, 0),
        &[(10, opponent, 0)],
        false,
        DamageModifierContext::default(),
    );
}

/// Soothing Shore: At the end of each player's turn, that player heals 20 damage from each of
/// their Pokémon that has any [W] Energy attached.
fn apply_soothing_shore_healing(player_ending_turn: usize, state: &mut State) {
    if !is_soothing_shore_active(state) {
        return;
    }
    for pokemon in state.in_play_pokemon[player_ending_turn]
        .iter_mut()
        .flatten()
    {
        if pokemon.attached_energy.contains(&EnergyType::Water) {
            debug!("Soothing Shore: Healing 20 from {}", pokemon.get_name());
            pokemon.heal(20);
        }
    }
}

/// Apply Bad Dreams ability damage for each of `darkrai_owner`'s Darkrai in play: if their
/// opponent has an Asleep Active Pokémon, deal 20 damage to it.
fn apply_bad_dreams_damage(darkrai_owner: usize, state: &mut State) {
    let sources: Vec<(usize, u32)> = state
        .enumerate_in_play_pokemon(darkrai_owner)
        .filter_map(|(idx, pokemon)| {
            if pokemon.is_knocked_out() {
                return None;
            }
            pokemon.ability_mechanic().and_then(|m| match m {
                AbilityMechanic::BadDreamsEndOfTurn { amount } => Some((idx, *amount)),
                _ => None,
            })
        })
        .collect();

    for (darkrai_idx, amount) in sources {
        if state.in_play_pokemon[darkrai_owner][darkrai_idx].is_none() {
            continue;
        }
        let opponent = (darkrai_owner + 1) % 2;
        let Some(opponent_active) = state.in_play_pokemon[opponent][0].as_ref() else {
            continue;
        };
        if !opponent_active.is_asleep() {
            continue;
        }
        debug!(
            "Bad Dreams: Player {}'s Darkrai deals {} damage to opponent's Asleep active",
            darkrai_owner, amount
        );
        // Deferred knockout check — see the comment on `apply_deceptive_needle_damage` below.
        handle_damage_only(
            state,
            (darkrai_owner, darkrai_idx),
            &[(amount, opponent, 0)],
            false,
            DamageModifierContext::default(),
        );
    }
}

pub(crate) fn can_play_support(state: &State) -> bool {
    let has_modifiers = state
        .get_current_turn_effects()
        .iter()
        .any(|x| matches!(x, TurnEffect::NoSupportCards));

    // Check if opponent has Gengar ex with Shadowy Spellbind in active spot
    let opponent = (state.current_player + 1) % 2;
    let blocked_by_gengar =
        state.in_play_pokemon[opponent][0]
            .as_ref()
            .is_some_and(|opponent_active| {
                matches!(
                    opponent_active.ability_mechanic(),
                    Some(AbilityMechanic::NoOpponentSupportInActive)
                )
            });

    !state.has_played_support && !has_modifiers && !blocked_by_gengar
}

pub(crate) fn can_play_item(state: &State) -> bool {
    let has_modifiers = state
        .get_current_turn_effects()
        .iter()
        .any(|x| matches!(x, TurnEffect::NoItemCards));

    !has_modifiers
}

fn get_heavy_helmet_reduction(
    state: &State,
    attacking_player: usize,
    (target_player, target_idx): (usize, usize),
    is_from_active_attack: bool,
) -> u32 {
    if !is_from_active_attack || attacking_player == target_player {
        return 0;
    }

    let defending_pokemon = &state.in_play_pokemon[target_player][target_idx]
        .as_ref()
        .expect("Defending Pokemon should be there when checking Heavy Helmet");
    // Heavy Helmet: "...it takes -20 damage from attacks from your opponent's Pokémon."
    if has_tool(defending_pokemon, CardId::B1219HeavyHelmet) {
        // "has a Retreat Cost" is the current cost, where the holder sits.
        let retreat_cost =
            get_retreat_cost(state, target_player, defending_pokemon, target_idx == 0);
        if retreat_cost.len() >= 3 {
            debug!("Heavy Helmet: Reducing damage by 20");
            return 20;
        }
    }
    0
}

fn get_metal_core_barrier_reduction(
    state: &State,
    (target_player, target_idx): (usize, usize),
    is_from_active_attack: bool,
) -> u32 {
    if !is_from_active_attack {
        return 0;
    }

    let defending_pokemon = &state.in_play_pokemon[target_player][target_idx]
        .as_ref()
        .expect("Defending Pokemon should be there when checking Metal Core Barrier");
    // Metal Core Barrier: "The [M] Pokémon this card is attached to takes -50 damage..."
    if has_tool(defending_pokemon, CardId::B2148MetalCoreBarrier)
        && defending_pokemon.is_type(EnergyType::Metal)
    {
        debug!("Metal Core Barrier: Reducing damage by 50");
        return 50;
    }
    0
}

fn get_steel_apron_reduction(
    state: &State,
    attacking_player: usize,
    (target_player, target_idx): (usize, usize),
    is_from_active_attack: bool,
) -> u32 {
    if !is_from_active_attack || attacking_player == target_player {
        return 0;
    }

    let defending_pokemon = &state.in_play_pokemon[target_player][target_idx]
        .as_ref()
        .expect("Defending Pokemon should be there when checking Steel Apron");
    // Steel Apron: "The [M] Pokémon this card is attached to takes -10 damage..."
    if has_tool(defending_pokemon, CardId::A4153SteelApron)
        && defending_pokemon.is_type(EnergyType::Metal)
    {
        debug!("Steel Apron: Reducing damage by 10");
        return 10;
    }
    0
}

fn get_eviolite_reduction(
    state: &State,
    attacking_player: usize,
    (target_player, target_idx): (usize, usize),
    is_from_active_attack: bool,
) -> u32 {
    if !is_from_active_attack || attacking_player == target_player {
        return 0;
    }

    let defending_pokemon = &state.in_play_pokemon[target_player][target_idx]
        .as_ref()
        .expect("Defending Pokemon should be there when checking Eviolite");
    // Eviolite: "The Basic Pokémon this card is attached to takes -20 damage..."
    if has_tool(defending_pokemon, CardId::C1123Eviolite) && defending_pokemon.is_basic_in_play() {
        debug!("Eviolite: Reducing damage by 20");
        return 20;
    }
    0
}

/// Light Ball: "Attacks used by the Pikachu ex this card is attached to do +30 damage to your
/// opponent's Active Pokémon."
fn get_light_ball_damage_bonus(attacking_pokemon: &PlayedCard) -> u32 {
    if has_tool(attacking_pokemon, CardId::C1124LightBall)
        && attacking_pokemon.get_name() == "Pikachu ex"
    {
        debug!("Light Ball: Increasing damage by 30");
        return 30;
    }
    0
}

fn get_intimidating_fang_reduction(
    state: &State,
    (attacking_player, attacking_idx): (usize, usize),
    target_player: usize,
    is_from_active_attack: bool,
) -> u32 {
    if attacking_player == target_player || attacking_idx != 0 || !is_from_active_attack {
        return 0;
    }

    // Invariant: the defending player always has an active Pokemon while any other
    // action can be processed. If a knockout empties the active spot,
    // `trigger_promotion_or_declare_winner` immediately queues an `Activate` choice
    // at the top of `move_generation_stack` (or ends the game), which
    // `generate_possible_actions` short-circuits to. So no further action - including
    // this `ApplyDamage` - can run until the active spot is refilled (or the game ends).
    let defenders_active = state.in_play_pokemon[target_player][0]
        .as_ref()
        .expect("Defending Pokemon should be there when checking Intimidating Fang");
    // Reads the unified effect list: Intimidating Fang (a passive ability) presents as a
    // `ReduceOpponentActiveDamage` effect on the Active defender.
    defenders_active
        .get_effective_card_effects()
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::ReduceOpponentActiveDamage { amount } => Some(*amount),
            _ => None,
        })
        .sum()
}

fn get_ability_damage_reduction(
    state: &State,
    attacking_player: usize,
    target_player: usize,
    receiving_pokemon: &PlayedCard,
    attacking_pokemon: &PlayedCard,
    is_from_active_attack: bool,
) -> u32 {
    if !is_from_active_attack {
        return 0;
    }
    // Reads the unified effect list, so Cloyster's Shell Armor (a passive ability) is handled the
    // same way as any stored effect.
    let effect_reduction: u32 = receiving_pokemon
        .get_effective_card_effects()
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::ReduceDamageFromAttacks { amount } => Some(*amount),
            _ => None,
        })
        .sum();

    // Magnezone's Resilience Link depends on the rest of the board, so it can't be derived as a
    // CardEffect from the card alone.
    let arceus_reduction = match receiving_pokemon.ability_mechanic() {
        Some(AbilityMechanic::ReduceDamageFromAttacksIfArceusInPlay { amount })
            if has_arceus_in_play(state, target_player) =>
        {
            debug!("Resilience Link: Reducing damage by {}", amount);
            *amount
        }
        _ => 0,
    };

    // Mamoswine's Thick Fat depends on the attacker's type, so it can't be derived as a
    // CardEffect from the card alone.
    let attacker_type_reduction = match receiving_pokemon.ability_mechanic() {
        Some(AbilityMechanic::ReduceDamageFromAttacksByAttackerType {
            amount,
            attacker_types,
        }) if attacker_types.iter().any(|t| attacking_pokemon.is_type(*t)) => {
            debug!("Thick Fat: Reducing damage by {}", amount);
            *amount
        }
        _ => 0,
    };

    // Ice Face, Coordinated Unit and Unown GUARD only cut "attacks from your opponent's
    // Pokémon", so they don't apply to damage from the holder's own side.
    let from_opponent = attacking_player != target_player;

    // Eiscue's Ice Face: only while the defender is at full HP.
    let full_hp_reduction = match receiving_pokemon.ability_mechanic() {
        Some(AbilityMechanic::ReduceDamageFromAttacksIfFullHp { amount })
            if from_opponent && receiving_pokemon.get_damage_counters() == 0 =>
        {
            debug!("Ice Face: Reducing damage by {}", amount);
            *amount
        }
        _ => 0,
    };

    // Falinks's Coordinated Unit: only while another Pokémon with the same name is in play.
    let same_name_reduction = match receiving_pokemon.ability_mechanic() {
        Some(AbilityMechanic::BuffIfAnotherSameNameInPlay {
            damage_reduction, ..
        }) if from_opponent
            && count_in_play_by_name(state, target_player, &receiving_pokemon.get_name()) > 1 =>
        {
            debug!("Coordinated Unit: Reducing damage by {}", damage_reduction);
            *damage_reduction
        }
        _ => 0,
    };

    // Unown GUARD: an aura over all of the owner's Pokémon, active only while they also have an
    // Unown in play with a different Ability.
    let unown_guard_reduction: u32 = state
        .enumerate_in_play_pokemon(target_player)
        .filter_map(|(_, pokemon)| match pokemon.ability_mechanic() {
            Some(AbilityMechanic::ReduceDamageToAllYourPokemonWithOtherUnown { amount })
                if from_opponent
                    && has_other_unown_ability(state, target_player, &pokemon.card) =>
            {
                Some(*amount)
            }
            _ => None,
        })
        .sum();

    // Melmetal's Metal Scrum: an aura over the owner's [M] Pokémon that doesn't stack, so the
    // largest cut among the Melmetal in play applies once.
    let type_aura_reduction: u32 = state
        .enumerate_in_play_pokemon(target_player)
        .filter_map(|(_, pokemon)| match pokemon.ability_mechanic() {
            Some(AbilityMechanic::ReduceDamageToYourTypeWhileInPlay {
                amount,
                energy_type,
            }) if from_opponent && receiving_pokemon.is_type(*energy_type) => Some(*amount),
            _ => None,
        })
        .max()
        .unwrap_or(0);

    effect_reduction
        + arceus_reduction
        + attacker_type_reduction
        + full_hp_reduction
        + same_name_reduction
        + unown_guard_reduction
        + type_aura_reduction
}

/// How many of `player`'s in-play Pokémon share `name`.
fn count_in_play_by_name(state: &State, player: usize, name: &str) -> usize {
    state
        .enumerate_in_play_pokemon(player)
        .filter(|(_, pokemon)| pokemon.get_name() == name)
        .count()
}

/// Unown GUARD/POWER: "This Ability works if you have any Unown in play with an Ability other than
/// GUARD/POWER." True when `player` has an Unown in play whose ability differs from `card`'s.
fn has_other_unown_ability(state: &State, player: usize, card: &Card) -> bool {
    let own_ability = card.get_ability().map(|ability| ability.title.clone());
    state
        .enumerate_in_play_pokemon(player)
        .any(|(_, pokemon)| match &pokemon.card {
            Card::Pokemon(other) if other.name == "Unown" => other
                .ability
                .as_ref()
                .is_some_and(|ability| Some(&ability.title) != own_ability.as_ref()),
            _ => false,
        })
}

/// Whether `player` has Arceus or Arceus ex in play (Active or Benched).
fn has_arceus_in_play(state: &State, player: usize) -> bool {
    state.enumerate_in_play_pokemon(player).any(|(_, pokemon)| {
        let name = pokemon.get_name();
        name == "Arceus" || name == "Arceus ex"
    })
}

fn get_ability_damage_increase(
    state: &State,
    attacking_player: usize,
    attacking_pokemon: &PlayedCard,
) -> u32 {
    let Some(ability) = attacking_pokemon.ability() else {
        return 0;
    };

    if let Some(AbilityMechanic::IncreaseDamageWhenRemainingHpAtMost {
        amount,
        hp_threshold,
    }) = ability_mechanic_from_effect(&ability.effect)
    {
        if attacking_pokemon.get_remaining_hp() <= *hp_threshold {
            debug!(
                "IncreaseDamageWhenRemainingHpAtMost: Increasing damage by {}",
                amount
            );
            return *amount;
        }
    }

    if let Some(AbilityMechanic::IncreaseDamageIfArceusInPlay { amount }) =
        ability_mechanic_from_effect(&ability.effect)
    {
        if has_arceus_in_play(state, attacking_player) {
            debug!(
                "IncreaseDamageIfArceusInPlay: Increasing damage by {}",
                amount
            );
            return *amount;
        }
    }

    // Falinks's Coordinated Unit: +damage while another Falinks is in play.
    if let Some(AbilityMechanic::BuffIfAnotherSameNameInPlay { damage_bonus, .. }) =
        ability_mechanic_from_effect(&ability.effect)
    {
        if count_in_play_by_name(state, attacking_player, &attacking_pokemon.get_name()) > 1 {
            debug!("Coordinated Unit: Increasing damage by {}", damage_bonus);
            return *damage_bonus;
        }
    }

    0
}

/// Board-wide damage bonuses granted to the attacker by *other* Pokémon its owner has in play:
/// Unown POWER (any Unown in play with a different Ability) and Politoed's Lordly Cheering
/// (attacks used by your Pokémon that evolve from Poliwhirl). Only applies active-to-active.
fn get_board_ability_damage_increase(
    state: &State,
    attacking_player: usize,
    attacking_pokemon: &PlayedCard,
) -> u32 {
    state
        .enumerate_in_play_pokemon(attacking_player)
        .filter_map(|(idx, pokemon)| match pokemon.ability_mechanic() {
            Some(AbilityMechanic::IncreaseDamageOfYourPokemonWithOtherUnown { amount })
                if has_other_unown_ability(state, attacking_player, &pokemon.card) =>
            {
                Some(*amount)
            }
            Some(AbilityMechanic::IncreaseDamageForEvolvesFromWhileBenched {
                evolves_from,
                amount,
            }) if idx != 0 && attacking_pokemon.evolved_from(evolves_from) => Some(*amount),
            _ => None,
        })
        .sum()
}

fn get_increased_turn_effect_modifiers(
    state: &State,
    is_active_to_active: bool,
    target_is_ex: bool,
    attacker_is_eevee_evolution: bool,
    attacking_pokemon: &PlayedCard,
) -> u32 {
    if !is_active_to_active {
        return 0;
    }
    state
        .get_current_turn_effects()
        .iter()
        .map(|effect| match effect {
            TurnEffect::IncreasedDamage { amount } => *amount,
            TurnEffect::IncreasedDamageForType {
                amount,
                energy_type,
            } if attacking_pokemon.is_type(*energy_type) => *amount,
            TurnEffect::IncreasedDamageAgainstEx { amount } if target_is_ex => *amount,
            TurnEffect::IncreasedDamageForEeveeEvolutions { amount }
                if attacker_is_eevee_evolution =>
            {
                *amount
            }
            TurnEffect::IncreasedDamageForSpecificPokemon {
                amount,
                pokemon_names,
            } => {
                let attacker_name = attacking_pokemon.get_name();
                if pokemon_names
                    .iter()
                    .any(|name| name.as_str() == attacker_name)
                {
                    *amount
                } else {
                    0
                }
            }
            TurnEffect::IncreasedDamageForSpecificPokemonAgainstEx {
                amount,
                pokemon_names,
            } if target_is_ex => {
                let attacker_name = attacking_pokemon.get_name();
                if pokemon_names
                    .iter()
                    .any(|name| name.as_str() == attacker_name)
                {
                    *amount
                } else {
                    0
                }
            }
            TurnEffect::IncreasedDamageForTypeAgainstEx {
                amount,
                energy_type,
            } if target_is_ex && attacking_pokemon.is_type(*energy_type) => *amount,
            _ => 0,
        })
        .sum::<u32>()
}

/// Turn effects whose bonus reaches every opponent's Pokémon the attack damages, Benched ones
/// included (Clemont's Backpack: "to your opponent's Pokémon"). The Active-to-Active case is
/// deliberately not handled by `get_increased_turn_effect_modifiers`, so nothing is counted twice.
fn get_increased_any_opponent_pokemon_modifiers(
    state: &State,
    attacking_pokemon: &PlayedCard,
    is_from_active_attack: bool,
    attacking_player: usize,
    target_player: usize,
) -> u32 {
    if !is_from_active_attack || attacking_player == target_player {
        return 0;
    }
    let attacker_name = attacking_pokemon.get_name();
    state
        .get_current_turn_effects()
        .iter()
        .map(|effect| match effect {
            TurnEffect::IncreasedDamageForSpecificPokemonToAnyOpponentPokemon {
                amount,
                pokemon_names,
            } if pokemon_names
                .iter()
                .any(|name| name.as_str() == attacker_name) =>
            {
                *amount
            }
            _ => 0,
        })
        .sum::<u32>()
}

fn get_increased_attack_specific_modifiers(
    attacking_pokemon: &PlayedCard,
    is_active_to_active: bool,
    attack_name: Option<&str>,
) -> u32 {
    if !is_active_to_active {
        return 0;
    }
    attacking_pokemon
        .get_active_effects()
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::IncreasedDamageForAttack {
                attack_name: effect_attack_name,
                amount,
            } => {
                if let Some(current_attack_name) = attack_name {
                    if current_attack_name == effect_attack_name {
                        Some(*amount)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            _ => None,
        })
        .sum::<u32>()
}

fn get_reduced_card_effect_modifiers(
    state: &State,
    is_active_to_active: bool,
    target_player: usize,
) -> u32 {
    if !is_active_to_active {
        return 0;
    }
    state
        .get_active(target_player)
        .get_active_effects()
        .iter()
        .filter(|effect| matches!(effect, CardEffect::ReducedDamage { .. }))
        .map(|effect| match effect {
            CardEffect::ReducedDamage { amount } => *amount,
            _ => 0,
        })
        .sum::<u32>()
}

/// Aegislash's Superb Shield: like `get_reduced_card_effect_modifiers`, but the reduction only
/// counts when the attack comes from one of the opponent's Pokémon ex.
fn get_reduced_from_ex_card_effect_modifiers(
    state: &State,
    is_active_to_active: bool,
    target_player: usize,
    attacking_pokemon: &PlayedCard,
) -> u32 {
    if !is_active_to_active || !attacking_pokemon.card.is_ex() {
        return 0;
    }
    state
        .get_active(target_player)
        .get_active_effects()
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::ReducedDamageFromEx { amount } => Some(*amount),
            _ => None,
        })
        .sum::<u32>()
}

/// Growl-type cuts ("attacks used by the Defending Pokémon do -N damage"): an effect on the
/// *Attacking* Pokémon, so it reduces every opposing target of its attacks, Benched ones included,
/// and is applied before Weakness. Ability and status damage is not an attack and is not cut.
/// Also covers a named-attack cut on its own user (`ReducedDamageForAttack`, Deoxys's Psycho Boost).
fn get_attacker_reduced_attack_damage(
    attacking_pokemon: &PlayedCard,
    is_from_active_attack: bool,
    is_against_opponent: bool,
    attack_name: Option<&str>,
) -> u32 {
    if !is_from_active_attack || !is_against_opponent {
        return 0;
    }
    attacking_pokemon
        .get_active_effects()
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::ReducedAttackDamage { amount } => Some(*amount),
            CardEffect::ReducedDamageForAttack {
                attack_name: effect_attack_name,
                amount,
            } if Some(effect_attack_name.as_str()) == attack_name => Some(*amount),
            _ => None,
        })
        .sum::<u32>()
}

fn get_increased_vulnerability_modifiers(
    state: &State,
    is_active_to_active: bool,
    target_player: usize,
) -> u32 {
    if !is_active_to_active {
        return 0;
    }
    state
        .get_active(target_player)
        .get_active_effects()
        .iter()
        .filter(|effect| matches!(effect, CardEffect::IncreasedVulnerability { .. }))
        .map(|effect| match effect {
            CardEffect::IncreasedVulnerability { amount } => *amount,
            _ => 0,
        })
        .sum::<u32>()
}

fn get_turn_effect_damage_reduction(
    state: &State,
    target_player: usize,
    target_pokemon: &PlayedCard,
    attacking_ref: (usize, &PlayedCard),
    is_from_active_attack: bool,
) -> u32 {
    let (attacking_player, attacking_pokemon) = attacking_ref;
    if !is_from_active_attack || attacking_player == target_player {
        return 0;
    }
    let attacker_is_ex = attacking_pokemon.card.is_ex();
    let target_name = target_pokemon.get_name();
    state
        .get_current_turn_effects()
        .iter()
        .filter_map(|effect| match effect {
            TurnEffect::ReducedDamageForType {
                amount,
                energy_type,
                player,
            } if *player == target_player && target_pokemon.is_type(*energy_type) => Some(*amount),
            TurnEffect::ReducedDamageForSpecificPokemon {
                amount,
                pokemon_names,
                player,
                attacker_must_be_ex,
            } if *player == target_player
                && pokemon_names.contains(&target_name)
                && (!attacker_must_be_ex || attacker_is_ex) =>
            {
                Some(*amount)
            }
            TurnEffect::ReducedDamageForAllPokemon { amount, player }
                if *player == target_player =>
            {
                Some(*amount)
            }
            TurnEffect::ReducedDamageForBasicPokemon { amount, player }
                if *player == target_player && target_pokemon.is_basic_in_play() =>
            {
                Some(*amount)
            }
            _ => None,
        })
        .sum::<u32>()
}

enum WeaknessApplication {
    None,
    Flat(u32),
    Double,
}

/// The Weakness-bypass clause. Matched as a substring so that attacks combining it with another
/// clause share the bypass — e.g. Swift's "This attack's damage isn't affected by Weakness **or by
/// any effects on your opponent's Active Pokémon**." (Ledian, Staryu, Starmie).
const DAMAGE_UNAFFECTED_BY_WEAKNESS_CLAUSE: &str =
    "This attack's damage isn't affected by Weakness";

/// Sawk's Brick Break (and any card sharing this clause): the attack's damage ignores every effect
/// on the opponent's Active Pokémon — ability-derived reductions/preventions, stored CardEffects,
/// and damage-reducing Tools alike. See `attack_ignores_opponent_active_effects`.
///
/// Kept as the bare clause so it also matches sentences that lead with something else — Sawk's
/// "This attack's damage isn't affected by ...", Mega Medicham ex's Chakra Fist (after its Energy
/// bonus), and Swift's "... isn't affected by Weakness **or** by any effects on ...".
const DAMAGE_UNAFFECTED_BY_OPPONENT_ACTIVE_EFFECTS_CLAUSE: &str =
    "by any effects on your opponent's Active Pokémon";

/// Whether an attack's effect text carries the "isn't affected by any effects on your opponent's
/// Active Pokémon" clause. This is a substring match (not equality) so attacks that combine it with
/// another clause — e.g. Mega Medicham ex's "Chakra Fist" (the [P]-Energy damage bonus plus this
/// clause) or Swift (the Weakness bypass plus this clause) — share Sawk's bypass behavior.
pub(crate) fn attack_effect_ignores_opponent_active_effects(effect: Option<&str>) -> bool {
    effect.is_some_and(|e| e.contains(DAMAGE_UNAFFECTED_BY_OPPONENT_ACTIVE_EFFECTS_CLAUSE))
}

#[derive(Clone, Copy, Default)]
pub(crate) struct DamageModifierContext<'a> {
    pub(crate) attack_name: Option<&'a str>,
    pub(crate) attack_effect: Option<&'a str>,
}

fn attack_effect_ignores_weakness(context: DamageModifierContext<'_>) -> bool {
    // TODO: If more attack text needs to alter damage-modifier stages, replace this
    // effect-string check with a typed attack metadata/damage-modifier capability.
    context
        .attack_effect
        .is_some_and(|e| e.contains(DAMAGE_UNAFFECTED_BY_WEAKNESS_CLAUSE))
}

fn attack_ignores_opponent_active_effects(context: DamageModifierContext<'_>) -> bool {
    attack_effect_ignores_opponent_active_effects(context.attack_effect)
}

/// Weakness applies **only** to attack damage dealt to the opponent's Active Pokémon.
///
/// In-app Tips, "Use your Pokémon's attacks": "Don't apply Weakness for Benched Pokémon."
/// That is what the `is_active_to_active` gate below enforces, and it also settles Bounded
/// Field (the ×2-Weakness Stadium): it only ever amplifies a Weakness that already applies,
/// so it is Active-only for the same reason. Damage from a spread attack's Bench portion, and
/// damage that is not from an attack at all, are unmodified.
fn get_weakness_application(
    state: &State,
    is_active_to_active: bool,
    target_player: usize,
    attacking_pokemon: &PlayedCard,
    context: DamageModifierContext<'_>,
) -> WeaknessApplication {
    if !is_active_to_active || attack_effect_ignores_weakness(context) {
        return WeaknessApplication::None;
    }
    weakness_application_against(state, state.get_active(target_player), attacking_pokemon)
}

/// The Weakness rule itself: +20 when `receiving`'s Weakness is one of the attacker's types,
/// or ×2 of the total under Bounded Field for an attacker that isn't a Mega ex.
fn weakness_application_against(
    state: &State,
    receiving: &PlayedCard,
    attacking_pokemon: &PlayedCard,
) -> WeaknessApplication {
    if receiving
        .get_active_effects()
        .iter()
        .any(|effect| matches!(effect, CardEffect::NoWeakness))
    {
        debug!("NoWeakness: Ignoring weakness damage");
        return WeaknessApplication::None;
    }

    if let Card::Pokemon(pokemon_card) = &receiving.card {
        // Weakness names a single type, and the attacker is *all* of its in-play types at once,
        // so a dual-type attacker triggers it when either of its types matches. At most one type
        // can match a single Weakness, so the bonus is never doubled.
        if pokemon_card
            .weakness
            .is_some_and(|weakness| attacking_pokemon.is_type(weakness))
        {
            debug!(
                "Weakness! {:?} is weak to {:?}",
                pokemon_card, pokemon_card.weakness
            );
            // Bounded Field: ×2 all damage (including other modifiers) for non-Mega-ex attackers
            if is_bounded_field_active(state)
                && !(attacking_pokemon.card.is_mega() && attacking_pokemon.card.is_ex())
            {
                debug!("Bounded Field: Applying weakness as ×2 of total damage");
                return WeaknessApplication::Double;
            }
            return WeaknessApplication::Flat(20);
        }
    }
    WeaknessApplication::None
}

/// Damage done by the hit back an attack left ("During your opponent's next turn, if this Pokémon
/// is damaged by an attack, do X damage to the Attacking Pokémon"): `amount` is the printed X, the
/// holder is `holder_player`'s Active Pokémon and the Attacking Pokémon is `receiver_player`'s.
/// The hit back is part of that attack, so it is worked out in the same order as the attack's own
/// damage (see `modify_damage`):
/// - the lasting bonuses of the holder's side (recorded in game: with one Togekiss in play, Mega
///   Sableye ex's Cursed Jewel hit back for 40 + 30 = 70);
/// - Weakness: +20, or doubled under Bounded Field (recorded in game: Alolan Sandslash's Spike
///   Armor did 40 x 2 = 80 to a Water-weak Heatran);
/// - the lasting cuts of the Attacking Pokémon (recorded in game: Heavy Helmet cut a Bristling
///   Spikes hit back from 30 to 10, and Eviolite a Cursed Jewel one from 40 to 20).
///
/// Safeguard (recorded in game) and Samurott's Stance prevent it. Not read here: Disguise and the
/// coin-flip Abilities. Rocky Helmet and hit-back Abilities don't go through here.
pub(crate) fn get_attack_hit_back_damage(
    state: &State,
    holder_player: usize,
    receiver_player: usize,
    amount: u32,
) -> u32 {
    let holder = state.get_active(holder_player);
    let receiver = state.get_active(receiver_player);
    let is_prevented = receiver
        .get_effective_card_effects()
        .iter()
        .any(|effect| match effect {
            CardEffect::PreventAllDamageFromEx => holder.card.is_ex(),
            CardEffect::PreventAllDamageAndEffects => true,
            _ => false,
        });
    if is_prevented {
        debug!("Preventing all damage of the hit back");
        return 0;
    }
    let boosted =
        amount + get_lasting_damage_bonuses(state, holder_player, holder, receiver.card.is_ex());
    let after_weakness = match weakness_application_against(state, receiver, holder) {
        WeaknessApplication::None => boosted,
        WeaknessApplication::Flat(extra) => boosted + extra,
        WeaknessApplication::Double => boosted * 2,
    };
    after_weakness.saturating_sub(get_lasting_damage_cuts(
        state,
        (holder_player, 0),
        (receiver_player, 0),
        true,
    ))
}

/// Cuts to an attack's damage that come from the Tools and Abilities on the target's side. Shared by
/// `modify_damage` and the hit back an attack left.
fn get_lasting_damage_cuts(
    state: &State,
    (attacking_player, attacking_idx): (usize, usize),
    (target_player, target_idx): (usize, usize),
    is_from_active_attack: bool,
) -> u32 {
    let attacking_pokemon = state.in_play_pokemon[attacking_player][attacking_idx]
        .as_ref()
        .expect("Attacking Pokemon should be there when reducing damage");
    let receiving_pokemon = state.in_play_pokemon[target_player][target_idx]
        .as_ref()
        .expect("Receiving Pokemon should be there when reducing damage");
    let target_ref = (target_player, target_idx);
    get_intimidating_fang_reduction(
        state,
        (attacking_player, attacking_idx),
        target_player,
        is_from_active_attack,
    ) + get_heavy_helmet_reduction(state, attacking_player, target_ref, is_from_active_attack)
        + get_metal_core_barrier_reduction(state, target_ref, is_from_active_attack)
        + get_steel_apron_reduction(state, attacking_player, target_ref, is_from_active_attack)
        + get_eviolite_reduction(state, attacking_player, target_ref, is_from_active_attack)
        + get_ability_damage_reduction(
            state,
            attacking_player,
            target_player,
            receiving_pokemon,
            attacking_pokemon,
            is_from_active_attack,
        )
}

/// Bonuses to the damage attacks do to the opponent's Active Pokémon that come from what is in play
/// on the attacker's side. Shared by `modify_damage` and the hit back an attack left. Turn effects
/// (Giovanni, Red, ...) are not among them: a hit back happens on the opponent's turn.
fn get_lasting_damage_bonuses(
    state: &State,
    attacking_player: usize,
    attacking_pokemon: &PlayedCard,
    target_is_ex: bool,
) -> u32 {
    get_ability_damage_increase(state, attacking_player, attacking_pokemon)
        + get_board_ability_damage_increase(state, attacking_player, attacking_pokemon)
        // Type-specific boosts (e.g., Lucario's Fighting Coach, Aegislash's Royal Command)
        + calculate_type_boost_bonus(state, attacking_player, attacking_pokemon)
        + get_future_booster_damage_bonus(attacking_pokemon)
        + get_beastite_damage_bonus(state, attacking_player, attacking_pokemon)
        + get_light_ball_damage_bonus(attacking_pokemon)
        + get_training_area_damage_bonus(state, get_stage(attacking_pokemon))
        + get_arena_of_antiquity_damage_bonus(
            state,
            attacking_pokemon.is_type(EnergyType::Fighting),
            target_is_ex,
        )
}

fn get_future_booster_damage_bonus(attacking_pokemon: &PlayedCard) -> u32 {
    if has_tool(attacking_pokemon, CardId::B3a070FutureBoosterEnergyCapsule)
        && is_future_pokemon(&attacking_pokemon.get_name())
    {
        debug!("Future Booster Energy Capsule: Increasing damage by 20");
        return 20;
    }
    0
}

/// Extra times a random-spread attack (e.g. Draco Meteor) chooses a Pokémon this turn, granted
/// by cards like Drayden.
pub(crate) fn get_extra_random_spread_hits(state: &State, attack_name: &str) -> usize {
    state
        .get_current_turn_effects()
        .iter()
        .filter_map(|effect| match effect {
            TurnEffect::ExtraRandomSpreadHits {
                amount,
                attack_name: effect_attack_name,
            } if effect_attack_name == attack_name => Some(*amount),
            _ => None,
        })
        .sum()
}

// TODO: Confirm is_from_attack and goes to enemy active
pub(crate) fn modify_damage(
    state: &State,
    attacking_ref: (usize, usize),
    target_ref: (u32, usize, usize),
    is_from_active_attack: bool,
    context: DamageModifierContext<'_>,
) -> u32 {
    // If attack is 0, not even Giovanni takes it to 10.
    let (attacking_player, attacking_idx) = attacking_ref;
    let (base_damage, target_player, target_idx) = target_ref;
    if base_damage == 0 {
        debug!("Attack is 0, returning 0");
        return base_damage;
    }

    let attacking_pokemon = state.in_play_pokemon[attacking_player][attacking_idx]
        .as_ref()
        .expect("Attacking Pokemon should be there when modifying damage");
    let receiving_pokemon = state.in_play_pokemon[target_player][target_idx]
        .as_ref()
        .expect("Receiving Pokemon should be there when modifying damage");

    // "Effects on the opponent's Active Pokémon" (Sawk's Brick Break) — when this attack ignores
    // them, treat the receiver's effect list as empty for every defensive stage below, and also
    // bypass its damage-reducing Tools. Only the opponent's Active is targeted by such attacks.
    let skip_target_effects = attack_ignores_opponent_active_effects(context)
        && is_from_active_attack
        && target_idx == 0
        && attacking_player != target_player;

    // The unified "effects on this Pokémon" list: stored CardEffects plus any derived from the
    // receiver's passive ability (Cloyster's Shell Armor, Oricorio's Safeguard, Meowth's Carefree
    // Steps, ...). Damage code checks this single list instead of scanning the board for abilities.
    let target_effects: Vec<CardEffect> = if skip_target_effects {
        Vec::new()
    } else {
        receiving_pokemon.get_effective_card_effects()
    };

    // Safeguard (Oricorio): prevent all damage from the opponent's Pokémon ex.
    if target_effects
        .iter()
        .any(|e| matches!(e, CardEffect::PreventAllDamageFromEx))
        && is_from_active_attack
        && attacking_pokemon.card.is_ex()
    {
        debug!("Safeguard: Preventing all damage from opponent's Pokémon ex");
        return 0;
    }
    // Shell Shield (Wartortle): prevent all damage while benched.
    if target_effects
        .iter()
        .any(|e| matches!(e, CardEffect::PreventDamageWhileBenched))
        && is_from_active_attack
        && target_idx != 0
    {
        debug!("Shell Shield: Preventing all damage to benched Wartortle");
        return 0;
    }

    // Protective Poncho: prevent all damage to benched Pokémon with this tool attached, but only
    // "by your opponent's attacks and Abilities"
    if target_idx != 0
        && attacking_player != target_player
        && !skip_target_effects
        && has_tool(receiving_pokemon, CardId::B2147ProtectivePoncho)
    {
        debug!("Protective Poncho: Preventing all damage to benched Pokémon");
        return 0;
    }

    // Sunken Temple: prevent all damage to Benched Pokémon of either player, but only "by the
    // opponent's attacks and Abilities" (the damage source belongs to the other player).
    if target_idx != 0 && attacking_player != target_player && is_sunken_temple_active(state) {
        debug!("Sunken Temple: Preventing all damage to benched Pokémon");
        return 0;
    }

    // Check for PreventAllDamageAndEffects (Shinx's Hide): only "damage from—and effects of—
    // attacks", so Poison, Burn and Ability damage still go through.
    if target_effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::PreventAllDamageAndEffects))
        && is_from_active_attack
    {
        debug!("PreventAllDamageAndEffects: Preventing all damage and effects");
        return 0;
    }

    // Check for PreventDamageFromBasic (Carracosta's Blocking Shell): only "by attacks from Basic
    // Pokémon", so a Basic's Ability damage (e.g. Darkrai's Bad Dreams) still goes through.
    if is_from_active_attack
        && attacking_pokemon.card.is_basic()
        && target_effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::PreventDamageFromBasic))
    {
        debug!("PreventDamageFromBasic: Preventing all damage from a Basic Pokémon");
        return 0;
    }

    // Calculate all modifiers
    let is_active_to_active = target_idx == 0 && attacking_idx == 0 && is_from_active_attack;
    let target_is_ex = receiving_pokemon.card.is_ex();
    let attacker_is_eevee_evolution = attacking_pokemon.evolved_from("Eevee");

    // Every damage-reducing effect/tool below sits on the *target*, so an attack that ignores
    // effects on the opponent's Active Pokémon (Sawk) zeroes all of them.
    let lasting_damage_cuts = if skip_target_effects {
        0
    } else {
        get_lasting_damage_cuts(
            state,
            attacking_ref,
            (target_player, target_idx),
            is_from_active_attack,
        )
    };
    let lasting_damage_bonuses = if is_active_to_active {
        get_lasting_damage_bonuses(state, attacking_player, attacking_pokemon, target_is_ex)
    } else {
        0
    };
    let increased_turn_effect_modifiers = get_increased_turn_effect_modifiers(
        state,
        is_active_to_active,
        target_is_ex,
        attacker_is_eevee_evolution,
        attacking_pokemon,
    ) + get_increased_any_opponent_pokemon_modifiers(
        state,
        attacking_pokemon,
        is_from_active_attack,
        attacking_player,
        target_player,
    );
    let increased_attack_specific_modifiers = get_increased_attack_specific_modifiers(
        attacking_pokemon,
        is_active_to_active,
        context.attack_name,
    );
    // Reductions and vulnerability are both "effects on the target"; ignore *any* of them (whether
    // they help or hurt the attacker) when the attack bypasses opponent-active effects.
    let reduced_card_effect_modifiers = if skip_target_effects {
        0
    } else {
        get_reduced_card_effect_modifiers(state, is_active_to_active, target_player)
            + get_reduced_from_ex_card_effect_modifiers(
                state,
                is_active_to_active,
                target_player,
                attacking_pokemon,
            )
    };
    let increased_vulnerability_modifiers = if skip_target_effects {
        0
    } else {
        get_increased_vulnerability_modifiers(state, is_active_to_active, target_player)
    };
    let reduced_turn_effect_modifiers = if skip_target_effects {
        0
    } else {
        get_turn_effect_damage_reduction(
            state,
            target_player,
            receiving_pokemon,
            (attacking_player, attacking_pokemon),
            is_from_active_attack,
        )
    };
    let weakness_application = get_weakness_application(
        state,
        is_active_to_active,
        target_player,
        attacking_pokemon,
        context,
    );

    debug!(
        "Attack: {:?}, IncreasedDamage: {}, IncreasedAttackSpecific: {}, IncreasedVulnerability: {}, ReducedDamage: {}, TurnEffectReduction: {}, LastingCuts: {}, LastingBonuses: {}",
        base_damage,
        increased_turn_effect_modifiers,
        increased_attack_specific_modifiers,
        increased_vulnerability_modifiers,
        reduced_card_effect_modifiers,
        reduced_turn_effect_modifiers,
        lasting_damage_cuts,
        lasting_damage_bonuses
    );
    // Official Detailed battle FAQ, "How do I calculate damage for Pokémon that have Weakness or
    // effects applied?":
    //   1. Start with the attack's damage.
    //   2. Apply any effects that affect the Attacking Pokémon.
    //   3. Apply Weakness.
    //   4. Apply any effects that affect the Defending Pokémon.
    // Its worked example is `50 × 2 - 20 = 80`, so Weakness multiplies the attacker-side total
    // and the defender's reductions come off afterwards — and the 0 floor is applied once, at the
    // very end, never before Weakness.

    // Step 2: everything that lives on the attacking side — the attacker's own Ability, its
    // owner's board Abilities and type boosts, Tools attached to it, Stadium attack bonuses, and
    // the turn effects its owner played (Giovanni, Red, ...).
    let attacker_side_damage = base_damage
        + lasting_damage_bonuses
        + increased_turn_effect_modifiers
        + increased_attack_specific_modifiers;
    let attacker_side_damage =
        attacker_side_damage.saturating_sub(get_attacker_reduced_attack_damage(
            attacking_pokemon,
            is_from_active_attack,
            attacking_player != target_player,
            context.attack_name,
        ));
    // An attack cut to 0 (or below) here does no damage, so Weakness has nothing to add to: it is
    // treated like an attack whose own damage is 0. Not yet recorded in game; see #426.
    if attacker_side_damage == 0 {
        return 0;
    }

    // Step 3.
    let after_weakness = match weakness_application {
        WeaknessApplication::None => attacker_side_damage,
        WeaknessApplication::Flat(amount) => attacker_side_damage + amount,
        WeaknessApplication::Double => attacker_side_damage * 2,
    };

    // Step 4: every effect that lives on the Defending Pokémon, whether it helps the attacker
    // (IncreasedVulnerability) or the defender (reductions from effects, Abilities and Tools).
    let final_damage = (after_weakness + increased_vulnerability_modifiers).saturating_sub(
        reduced_card_effect_modifiers + reduced_turn_effect_modifiers + lasting_damage_cuts,
    );

    // Threshold-based prevention (e.g. Cascoon's Harden): prevent all damage by attacks if it is
    // low enough. Poison, Burn and Ability damage are not damage by attacks.
    let prevented_by_threshold = target_effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::PreventDamageIfLessOrEqual { threshold } if final_damage <= *threshold));
    if prevented_by_threshold && is_from_active_attack {
        debug!("PreventDamageIfLessOrEqual: Preventing {final_damage} damage");
        return 0;
    }

    final_damage
}

/// Beastite: "Attacks used by the Ultra Beast this card is attached to do +10 damage to your
/// opponent's Active Pokémon for each point you have gotten."
fn get_beastite_damage_bonus(
    state: &State,
    attacking_player: usize,
    attacking_pokemon: &PlayedCard,
) -> u32 {
    if !has_tool(attacking_pokemon, CardId::A3a066Beastite)
        || !is_ultra_beast(&attacking_pokemon.get_name())
    {
        return 0;
    }
    let bonus = 10 * state.points[attacking_player] as u32;
    if bonus > 0 {
        debug!("Beastite: Increasing damage by {}", bonus);
    }
    bonus
}

/// Calculate type-specific damage boost from abilities like Lucario's Fighting Coach or Aegislash's Royal Command
/// Returns the bonus damage amount based on attacking Pokemon's energy type and abilities in play
fn calculate_type_boost_bonus(
    state: &State,
    attacking_player: usize,
    attacking_pokemon: &PlayedCard,
) -> u32 {
    let mut bonus = 0;

    // Check each Pokemon in play for type-boosting abilities
    for (_, pokemon) in state.enumerate_in_play_pokemon(attacking_player) {
        if let Some(mechanic) = pokemon.ability_mechanic() {
            match mechanic {
                AbilityMechanic::IncreaseDamageForTypeInPlay {
                    energy_type,
                    amount,
                } if attacking_pokemon.is_type(*energy_type) => {
                    debug!("Type damage bonus: Increasing damage by {}", amount);
                    bonus += amount;
                }
                // A dual-type attacker that matches *both* listed types still gets the bonus
                // once — the ability grants one boost, not one per matching type.
                AbilityMechanic::IncreaseDamageForTwoTypesInPlay {
                    energy_type_a,
                    energy_type_b,
                    amount,
                } if attacking_pokemon.is_type(*energy_type_a)
                    || attacking_pokemon.is_type(*energy_type_b) =>
                {
                    debug!("Type damage bonus: Increasing damage by {}", amount);
                    bonus += amount;
                }
                AbilityMechanic::IncreaseDamageForBasicInPlay { amount }
                    if attacking_pokemon.is_basic_in_play() =>
                {
                    debug!("Basic damage bonus: Increasing damage by {}", amount);
                    bonus += amount;
                }
                _ => {}
            }
        }
    }

    bonus
}

// Get the attack cost, considering abilities and active card effects that modify attack costs.
/// The Energy cost `player` must pay to use `attack`, including any "this attack can be used
/// for <cheaper cost>" substitution (Boltund's Defiant Spark, Veluza's Shedding Spiral) before
/// the usual `get_attack_cost` modifiers are applied. Move generation and the copied-attack
/// affordability check both go through this.
pub(crate) fn get_effective_attack_cost(
    attack: &Attack,
    state: &State,
    attacking_player: usize,
) -> Vec<EnergyType> {
    let base_cost = alternate_attack_cost(attack, state, attacking_player)
        .unwrap_or_else(|| attack.energy_required.clone());
    get_attack_cost(&base_cost, state, attacking_player)
}

/// The cheaper cost an attack may be used for right now, when its effect grants one and the
/// condition currently holds.
fn alternate_attack_cost(
    attack: &Attack,
    state: &State,
    attacking_player: usize,
) -> Option<Vec<EnergyType>> {
    let effect_text = attack.effect.as_deref()?;
    let Some(Mechanic::AlternateAttackCost { condition, cost }) =
        EFFECT_MECHANIC_MAP.get(effect_text)
    else {
        return None;
    };
    let holds = match condition {
        AttackCostCondition::SelfHasDamage => state.in_play_pokemon[attacking_player][0]
            .as_ref()
            .is_some_and(|active| active.is_damaged()),
        AttackCostCondition::EmptyDeck => state.decks[attacking_player].cards.is_empty(),
    };
    holds.then(|| cost.clone())
}

pub(crate) fn get_attack_cost(
    base_cost: &[EnergyType],
    state: &State,
    attacking_player: usize,
) -> Vec<EnergyType> {
    let mut modified_cost = base_cost.to_vec();

    // Check if opponent has Goomy with Sticky Membrane in the active spot
    let opponent = (attacking_player + 1) % 2;
    if let Some(opponent_active) = &state.in_play_pokemon[opponent][0] {
        if matches!(
            opponent_active.ability_mechanic(),
            Some(AbilityMechanic::IncreaseAttackCostForOpponentActive { amount: 1 })
        ) {
            modified_cost.push(EnergyType::Colorless);
        }
    }

    // Check if attacking active has an effect that increases attack cost
    let extra_colorless = state.in_play_pokemon[attacking_player][0]
        .as_ref()
        .map(|active| {
            active
                .get_active_effects()
                .into_iter()
                .map(|effect| match effect {
                    CardEffect::IncreasedAttackCost { amount } => amount as usize,
                    _ => 0,
                })
                .sum::<usize>()
        })
        .unwrap_or_default();
    modified_cost.extend(vec![EnergyType::Colorless; extra_colorless]);

    // Check for Barry-style turn effects that reduce colorless cost for specific pokemon
    if let Some(active) = &state.in_play_pokemon[attacking_player][0] {
        let active_name = active.get_name();
        let reduction: usize = state
            .get_current_turn_effects()
            .iter()
            .filter_map(|e| {
                if let TurnEffect::ReducedAttackCostForSpecificPokemon {
                    amount,
                    pokemon_names,
                } = e
                {
                    if pokemon_names.contains(&active_name) {
                        return Some(*amount as usize);
                    }
                }
                None
            })
            .sum();
        for _ in 0..reduction {
            if let Some(pos) = modified_cost
                .iter()
                .position(|e| *e == EnergyType::Colorless)
            {
                modified_cost.remove(pos);
            }
        }
    }

    modified_cost = future_system_cost(modified_cost, state, attacking_player);
    modified_cost = vigor_link_cost(modified_cost, state, attacking_player);
    modified_cost = tool_typed_discount_cost(modified_cost, state, attacking_player);

    modified_cost
}

/// Cherubi's En-fruits-iastic: "If this Pokémon has a Pokémon Tool attached, attacks used by this
/// Pokémon cost 1 less [G] Energy."
fn tool_typed_discount_cost(
    mut cost: Vec<EnergyType>,
    state: &State,
    player: usize,
) -> Vec<EnergyType> {
    let Some(active) = state.in_play_pokemon[player][0].as_ref() else {
        return cost;
    };
    if !active.has_tool_attached() {
        return cost;
    }
    let Some(AbilityMechanic::ReduceTypedAttackCostIfHasTool {
        energy_type,
        amount,
    }) = active.ability_mechanic()
    else {
        return cost;
    };
    for _ in 0..*amount {
        if let Some(pos) = cost.iter().position(|e| e == energy_type) {
            debug!("En-fruits-iastic: Reducing attack cost by 1 {energy_type:?}");
            cost.remove(pos);
        }
    }
    cost
}

/// Abomasnow's Vigor Link: "If you have Arceus or Arceus ex in play, attacks used by this
/// Pokémon cost 1 less [C] Energy."
fn vigor_link_cost(mut cost: Vec<EnergyType>, state: &State, player: usize) -> Vec<EnergyType> {
    let Some(active) = state.in_play_pokemon[player][0].as_ref() else {
        return cost;
    };
    let reduction = match active.ability_mechanic() {
        Some(AbilityMechanic::ReduceAttackCostIfArceusInPlay { amount })
            if has_arceus_in_play(state, player) =>
        {
            *amount
        }
        _ => 0,
    };
    for _ in 0..reduction {
        if let Some(pos) = cost.iter().position(|e| *e == EnergyType::Colorless) {
            cost.remove(pos);
        }
    }
    cost
}

fn future_system_cost(mut cost: Vec<EnergyType>, state: &State, player: usize) -> Vec<EnergyType> {
    let attacker_is_future = state.in_play_pokemon[player][0]
        .as_ref()
        .is_some_and(|active| is_future_pokemon(&active.get_name()));
    let has_future_system = attacker_is_future
        && state.in_play_pokemon[player]
            .iter()
            .flatten()
            .any(|p| matches!(p.ability_mechanic(), Some(AbilityMechanic::FutureSystem)));
    if has_future_system {
        if let Some(pos) = cost.iter().position(|e| *e == EnergyType::Colorless) {
            debug!("Future System: Reducing attack cost by 1 Colorless");
            cost.remove(pos);
        }
    }
    cost
}

// Check if attached satisfies cost (considering Colorless and Serperior's ability)
pub(crate) fn contains_energy(
    pokemon: &PlayedCard,
    cost: &[EnergyType],
    state: &State,
    player: usize,
) -> bool {
    energy_missing(pokemon, cost, state, player).is_empty()
}

pub(crate) fn energy_missing(
    pokemon: &PlayedCard,
    cost: &[EnergyType],
    state: &State,
    player: usize,
) -> Vec<EnergyType> {
    let mut energy_missing = vec![];
    let mut effective_attached = pokemon.get_effective_attached_energy(state, player);

    // First try to match the non-colorless energy
    let non_colorless_cost = cost.iter().filter(|x| **x != EnergyType::Colorless);
    for energy in non_colorless_cost {
        let index = effective_attached.iter().position(|x| *x == *energy);
        if let Some(i) = index {
            effective_attached.remove(i);
        } else {
            energy_missing.push(*energy);
        }
    }
    // If all non-colorless energy is satisfied, check if there are enough colorless energy
    // with what is left
    let colorless_cost = cost.iter().filter(|x| **x == EnergyType::Colorless);
    let colorless_missing = colorless_cost
        .count()
        .saturating_sub(effective_attached.len());
    energy_missing.extend(vec![EnergyType::Colorless; colorless_missing]);
    energy_missing
}

/// Called when a Pokémon is knocked out
/// This is called before the Pokémon is discarded from play
pub(crate) fn on_knockout(
    state: &mut State,
    knocked_out_player: usize,
    knocked_out_idx: usize,
    attacking_ref: (usize, usize),
    is_from_active_attack: bool,
) {
    // A genuine opponent KO: an active attack that knocked out a Pokémon belonging to a
    // different player than the attacker (not a self/recoil KO).
    let is_opponent_attack = is_from_active_attack && attacking_ref.0 != knocked_out_player;
    apply_lucky_egg(
        state,
        knocked_out_player,
        knocked_out_idx,
        is_opponent_attack,
    );
    apply_electrical_cord(
        state,
        knocked_out_player,
        knocked_out_idx,
        is_from_active_attack,
    );
    apply_offload_pass(
        state,
        knocked_out_player,
        knocked_out_idx,
        is_opponent_attack,
    );
}

/// Lucky Egg: when the holder is Knocked Out by an opponent's attack, draw until hand has 5.
/// Position-agnostic — triggers whether the holder was KO'd in the Active Spot or on the Bench.
fn apply_lucky_egg(
    state: &mut State,
    knocked_out_player: usize,
    knocked_out_idx: usize,
    is_opponent_attack: bool,
) {
    let has_lucky_egg = {
        let knocked_out_pokemon = state.in_play_pokemon[knocked_out_player][knocked_out_idx]
            .as_ref()
            .expect("Pokemon should be there if knocked out");
        has_tool(knocked_out_pokemon, CardId::B3148LuckyEgg)
    };
    if !has_lucky_egg || !is_opponent_attack {
        return;
    }

    debug!("Lucky Egg: Drawing cards until hand has 5");
    let draws_needed = 5usize.saturating_sub(state.hands[knocked_out_player].len());
    for _ in 0..draws_needed {
        if state.decks[knocked_out_player].cards.is_empty() {
            break;
        }
        state.maybe_draw_card(knocked_out_player);
    }
}

/// Electrical Cord: "If the [L] Pokémon this card is attached to is in the Active Spot and is
/// Knocked Out by damage from an attack..." move up to 2 of its Lightning Energy to Benched
/// Pokémon (1 each to the two lowest-index Benched Pokémon). Note this uses the raw
/// `is_from_active_attack` flag, so it fires even on a self-KO from one's own active attack.
///
/// The early returns below only exit this helper (not `on_knockout`), letting control fall
/// through to `apply_offload_pass`. That is behavior-preserving because every return path here
/// is gated on the holder being a Lightning Pokémon, and no Lightning Pokémon carries the
/// `MoveAllTypedEnergyToBenchOnKnockout` ability that Offload Pass requires — so Offload Pass
/// would be a no-op in these cases regardless.
fn apply_electrical_cord(
    state: &mut State,
    knocked_out_player: usize,
    knocked_out_idx: usize,
    is_from_active_attack: bool,
) {
    let has_electrical_cord = {
        let knocked_out_pokemon = state.in_play_pokemon[knocked_out_player][knocked_out_idx]
            .as_ref()
            .expect("Pokemon should be there if knocked out");
        has_tool(knocked_out_pokemon, CardId::A3a065ElectricalCord)
            && knocked_out_pokemon.is_type(EnergyType::Lightning)
    };
    if !has_electrical_cord {
        return;
    }
    // Only triggers if knocked out in active spot from an active attack
    if knocked_out_idx != 0 || !is_from_active_attack {
        return;
    }

    // Only Energy that a Benched Pokémon can take is moved; the rest stays on the knocked out
    // Pokémon and is discarded with it.
    let bench_indices: Vec<_> = state
        .enumerate_bench_pokemon(knocked_out_player)
        .map(|(idx, _)| idx)
        .take(2)
        .collect();

    // Collect up to 2 Lightning energies from the knocked out Pokemon
    let mut lightning_energies = vec![];
    let knocked_out_pokemon_mut = state.in_play_pokemon[knocked_out_player][knocked_out_idx]
        .as_mut()
        .expect("Pokemon should be there if knocked out");
    for _ in 0..bench_indices.len() {
        if let Some(pos) = knocked_out_pokemon_mut
            .attached_energy
            .iter()
            .position(|e| *e == EnergyType::Lightning)
        {
            // Remove from pokemon so it doesn't end up in discard pile
            lightning_energies.push(knocked_out_pokemon_mut.attached_energy.swap_remove(pos));
        }
    }
    if lightning_energies.is_empty() {
        return;
    }

    // Distribute energies to benched Pokemon (1 each to up to 2 Pokemon)
    debug!(
        "Electrical Cord: Moving {} Lightning Energy from knocked out Pokemon",
        lightning_energies.len()
    );
    for (energy, bench_idx) in lightning_energies.into_iter().zip(bench_indices) {
        if let Some(pokemon) = state.in_play_pokemon[knocked_out_player][bench_idx].as_mut() {
            pokemon.attached_energy.push(energy);
            debug!(
                "Electrical Cord: Attached Lightning Energy to benched Pokemon at position {}",
                bench_idx
            );
        }
    }
}

/// Passimian ex's Offload Pass: if this Pokémon is Knocked Out in the Active Spot by an
/// opponent's attack, move all of its typed Energy to 1 of your Benched Pokémon (your choice).
fn apply_offload_pass(
    state: &mut State,
    knocked_out_player: usize,
    knocked_out_idx: usize,
    is_opponent_attack: bool,
) {
    if !is_opponent_attack || knocked_out_idx != 0 {
        return;
    }

    let offload_energy = state.in_play_pokemon[knocked_out_player][knocked_out_idx]
        .as_ref()
        .and_then(|pokemon| match pokemon.ability_mechanic() {
            Some(AbilityMechanic::MoveAllTypedEnergyToBenchOnKnockout { energy_type }) => {
                Some(*energy_type)
            }
            _ => None,
        });
    let Some(energy_type) = offload_energy else {
        return;
    };

    let bench_indices: Vec<usize> = state
        .enumerate_bench_pokemon(knocked_out_player)
        .map(|(idx, _)| idx)
        .collect();
    // With no Benched Pokémon there is nowhere to move the Energy (and the game is about to
    // end), so leave it to be discarded with this Pokémon.
    if bench_indices.is_empty() {
        return;
    }

    // Remove the Energy from the KO'd Pokémon first so it isn't sent to the discard
    // pile; the chosen Attach below re-attaches it to a Benched Pokémon.
    let moved = {
        let ko_pokemon = state.in_play_pokemon[knocked_out_player][knocked_out_idx]
            .as_mut()
            .expect("Pokemon should be there if knocked out");
        let before = ko_pokemon.attached_energy.len();
        ko_pokemon.attached_energy.retain(|&e| e != energy_type);
        (before - ko_pokemon.attached_energy.len()) as u32
    };
    if moved == 0 {
        return;
    }

    // One choice per Benched Pokémon; all of the Energy goes to the chosen one.
    // Pushed here (before promotion, which is inserted at the bottom of the stack)
    // so it resolves while the Bench is still intact.
    let choices = bench_indices
        .into_iter()
        .map(|idx| SimpleAction::Attach {
            attachments: vec![(moved, energy_type, idx)],
            is_turn_energy: false,
        })
        .collect::<Vec<_>>();
    state
        .move_generation_stack
        .push((knocked_out_player, choices));
}

pub(crate) fn on_attack_knockout(
    state: &mut State,
    attacking_ref: (usize, usize),
    knocked_out_player: usize,
    is_from_active_attack: bool,
) {
    if !is_from_active_attack || knocked_out_player == attacking_ref.0 {
        return;
    }

    let Some(attacking_pokemon) = state.in_play_pokemon[attacking_ref.0][attacking_ref.1].as_mut()
    else {
        return;
    };
    if matches!(
        attacking_pokemon.ability_mechanic(),
        Some(AbilityMechanic::ProtectSelfNextTurnAfterAttackKnockout)
    ) {
        attacking_pokemon.add_effect(CardEffect::PreventAllDamageAndEffects, 1);
    }

    // Lucky Mittens: "Whenever your opponent's Pokémon is Knocked Out by damage from an attack
    // used by the Pokémon this card is attached to, draw a card."
    if has_tool(attacking_pokemon, CardId::B1220LuckyMittens) {
        debug!("Lucky Mittens: Drawing a card after knocking out an opponent's Pokemon");
        state.maybe_draw_card(attacking_ref.0);
    }
}

// Test Colorless is wildcard when counting energy
#[cfg(test)]
mod tests {

    use crate::{card_ids::CardId, database::get_card_by_enum, effects::CardEffect};

    use super::*;

    #[test]
    fn test_contains_energy() {
        let state = State::default();
        let fire_card = get_card_by_enum(CardId::A1033Charmander);
        let mut pokemon = to_playable_card(&fire_card, false);
        pokemon.attached_energy = vec![EnergyType::Fire, EnergyType::Fire, EnergyType::Fire];
        let cost = vec![EnergyType::Colorless, EnergyType::Fire];
        assert!(contains_energy(&pokemon, &cost, &state, 0));
    }

    #[test]
    fn test_get_attack_cost_with_increased_attack_cost_effect() {
        let mut state = State::default();
        let mut attacker = to_playable_card(&get_card_by_enum(CardId::A1001Bulbasaur), false);
        attacker.add_effect(CardEffect::IncreasedAttackCost { amount: 2 }, 1);
        state.in_play_pokemon[0][0] = Some(attacker);
        state.in_play_pokemon[1][0] = Some(to_playable_card(
            &get_card_by_enum(CardId::A1005Caterpie),
            false,
        ));

        let base_cost = vec![EnergyType::Grass];
        let modified = get_attack_cost(&base_cost, &state, 0);
        assert_eq!(
            modified,
            vec![
                EnergyType::Grass,
                EnergyType::Colorless,
                EnergyType::Colorless
            ]
        );
    }

    #[test]
    fn test_contains_energy_colorless() {
        let state = State::default();
        let fire_card = get_card_by_enum(CardId::A1033Charmander);
        let mut pokemon = to_playable_card(&fire_card, false);
        pokemon.attached_energy = vec![EnergyType::Fire, EnergyType::Fire, EnergyType::Water];
        let cost = vec![EnergyType::Colorless, EnergyType::Fire, EnergyType::Fire];
        assert!(contains_energy(&pokemon, &cost, &state, 0));
    }

    #[test]
    fn test_contains_energy_false_missing() {
        let state = State::default();
        let grass_card = get_card_by_enum(CardId::A1001Bulbasaur);
        let mut pokemon = to_playable_card(&grass_card, false);
        pokemon.attached_energy = vec![EnergyType::Grass, EnergyType::Grass, EnergyType::Fire];
        let cost = vec![EnergyType::Colorless, EnergyType::Fire, EnergyType::Water];
        assert!(!contains_energy(&pokemon, &cost, &state, 0));
    }

    #[test]
    fn test_contains_energy_double_colorless() {
        let state = State::default();
        let water_card = get_card_by_enum(CardId::A1053Squirtle);
        let mut pokemon = to_playable_card(&water_card, false);
        pokemon.attached_energy = vec![EnergyType::Water, EnergyType::Water, EnergyType::Fire];
        let cost = vec![EnergyType::Colorless, EnergyType::Colorless];
        assert!(contains_energy(&pokemon, &cost, &state, 0));
    }

    #[test]
    fn test_baby_pokemon_contain_energy() {
        let state = State::default();
        let baby_card = get_card_by_enum(CardId::A4032Magby);
        let mut pokemon = to_playable_card(&baby_card, false);
        pokemon.attached_energy = vec![];
        let cost = vec![];
        assert!(contains_energy(&pokemon, &cost, &state, 0));
    }

    #[test]
    fn test_can_play_support() {
        // Normal state should allow support cards
        let mut state = State::default();
        assert!(can_play_support(&state));

        // After playing a support, it should disallow
        state.has_played_support = true;
        assert!(!can_play_support(&state));

        // Reset state
        state.has_played_support = false;
        assert!(can_play_support(&state));

        // With Psyduck headache effect, it should disallow
        state.add_turn_effect(TurnEffect::NoSupportCards, 1);
        assert!(!can_play_support(&state));
    }

    #[test]
    fn test_giovanni_modifier() {
        // Create a basic state with attacking and defending Pokémon
        let mut state = State::default();

        // Set up attacker with a fixed damage attack
        let attacker = get_card_by_enum(CardId::A1001Bulbasaur);
        let played_attacker = to_playable_card(&attacker, false);
        state.in_play_pokemon[0][0] = Some(played_attacker);

        // Set up defender
        let defender = get_card_by_enum(CardId::A1033Charmander);
        let played_defender = to_playable_card(&defender, false);
        state.in_play_pokemon[1][0] = Some(played_defender);

        // Get base damage without Giovanni effect
        let attack = attacker.get_attacks()[0].clone();
        let base_damage = modify_damage(
            &state,
            (0, 0),
            (attack.fixed_damage, 1, 0),
            true,
            DamageModifierContext::default(),
        );

        // Add Giovanni effect
        state.add_turn_effect(TurnEffect::IncreasedDamage { amount: 10 }, 0);

        // Get damage with Giovanni effect
        let damage_with_giovanni = modify_damage(
            &state,
            (0, 0),
            (attack.fixed_damage, 1, 0),
            true,
            DamageModifierContext::default(),
        );

        // Verify Giovanni adds exactly 10 damage
        assert_eq!(
            damage_with_giovanni,
            base_damage + 10,
            "Giovanni should add exactly 10 damage to attacks"
        );
    }

    #[test]
    fn test_red_modifier_only_affects_ex() {
        let attacker_card = get_card_by_enum(CardId::A1001Bulbasaur);

        // Non-EX opponent should not receive extra damage
        let mut non_ex_state = State::default();
        non_ex_state.in_play_pokemon[0][0] = Some(to_playable_card(&attacker_card, false));
        let non_ex_defender = get_card_by_enum(CardId::A1033Charmander);
        non_ex_state.in_play_pokemon[1][0] = Some(to_playable_card(&non_ex_defender, false));
        let base_damage_non_ex = modify_damage(
            &non_ex_state,
            (0, 0),
            (40, 1, 0),
            true,
            DamageModifierContext::default(),
        );
        non_ex_state.add_turn_effect(TurnEffect::IncreasedDamageAgainstEx { amount: 20 }, 0);
        let damage_with_red_vs_non_ex = modify_damage(
            &non_ex_state,
            (0, 0),
            (40, 1, 0),
            true,
            DamageModifierContext::default(),
        );
        assert_eq!(
            damage_with_red_vs_non_ex, base_damage_non_ex,
            "Red should not increase damage against non-EX Pokémon"
        );

        // EX opponent should receive the bonus damage
        let mut ex_state = State::default();
        ex_state.in_play_pokemon[0][0] = Some(to_playable_card(&attacker_card, false));
        let ex_defender = get_card_by_enum(CardId::A3122SolgaleoEx);
        ex_state.in_play_pokemon[1][0] = Some(to_playable_card(&ex_defender, false));
        let base_damage_ex = modify_damage(
            &ex_state,
            (0, 0),
            (40, 1, 0),
            true,
            DamageModifierContext::default(),
        );
        ex_state.add_turn_effect(TurnEffect::IncreasedDamageAgainstEx { amount: 20 }, 0);
        let damage_with_red_vs_ex = modify_damage(
            &ex_state,
            (0, 0),
            (40, 1, 0),
            true,
            DamageModifierContext::default(),
        );
        assert_eq!(
            damage_with_red_vs_ex,
            base_damage_ex + 20,
            "Red should add 20 damage against Pokémon ex"
        );
    }

    #[test]
    fn test_cosmoem_reduced_damage() {
        // Arrange
        let mut state = State::default();
        let attacker = get_card_by_enum(CardId::A3122SolgaleoEx);
        let played_attacker = to_playable_card(&attacker, false);
        state.in_play_pokemon[0][0] = Some(played_attacker);
        let defender = get_card_by_enum(CardId::A3086Cosmoem);
        let played_defender = to_playable_card(&defender, false);
        state.in_play_pokemon[1][0] = Some(played_defender);
        state.in_play_pokemon[1][0]
            .as_mut()
            .unwrap()
            .add_effect(CardEffect::ReducedDamage { amount: 50 }, 1);

        // Act
        let damage_with_stiffen = modify_damage(
            &state,
            (0, 0),
            (120, 1, 0),
            true,
            DamageModifierContext::default(),
        );

        // Assert
        assert_eq!(
            damage_with_stiffen, 70,
            "Cosmoem's Stiffen should reduce damage by exactly 50"
        );
    }

    #[test]
    fn test_normal_evolution_works() {
        // Ivysaur evolves from Bulbasaur
        let ivysaur = get_card_by_enum(CardId::A1002Ivysaur);
        let bulbasaur = to_playable_card(&get_card_by_enum(CardId::A1001Bulbasaur), false);

        assert!(
            can_evolve_into(&ivysaur, &bulbasaur),
            "Ivysaur should be able to evolve from Bulbasaur"
        );
    }

    #[test]
    fn test_normal_evolution_fails_wrong_pokemon() {
        // Charizard cannot evolve from Bulbasaur
        let charizard = get_card_by_enum(CardId::A1035Charizard);
        let bulbasaur = to_playable_card(&get_card_by_enum(CardId::A1001Bulbasaur), false);

        assert!(
            !can_evolve_into(&charizard, &bulbasaur),
            "Charizard should not be able to evolve from Bulbasaur"
        );
    }

    #[test]
    fn test_normal_eevee_can_evolve_into_vaporeon() {
        // Regular Eevee (not Eevee ex) should only evolve normally
        let vaporeon = get_card_by_enum(CardId::A1080Vaporeon);
        let normal_eevee = to_playable_card(&get_card_by_enum(CardId::A1206Eevee), false);

        // Normal Eevee CAN evolve into Vaporeon (normal evolution)
        assert!(
            can_evolve_into(&vaporeon, &normal_eevee),
            "Normal Eevee should be able to evolve into Vaporeon normally"
        );
    }

    #[test]
    fn test_eevee_ex_can_evolve_into_vaporeon() {
        // Eevee ex should be able to evolve into Vaporeon (which evolves from "Eevee")
        let vaporeon = get_card_by_enum(CardId::A1080Vaporeon);
        let eevee_ex = to_playable_card(&get_card_by_enum(CardId::A3b056EeveeEx), false);

        assert!(
            can_evolve_into(&vaporeon, &eevee_ex),
            "Eevee ex should be able to evolve into Vaporeon via Veevee 'volve ability"
        );
    }

    #[test]
    fn test_eevee_ex_cannot_evolve_into_charizard() {
        // Eevee ex should NOT be able to evolve into Charizard (doesn't evolve from "Eevee")
        let charizard = get_card_by_enum(CardId::A1035Charizard);
        let eevee_ex = to_playable_card(&get_card_by_enum(CardId::A3b056EeveeEx), false);

        assert!(
            !can_evolve_into(&charizard, &eevee_ex),
            "Eevee ex should not be able to evolve into Charizard"
        );
    }

    #[test]
    fn test_aerodactyl_can_evolve_from_old_amber() {
        // Aerodactyl (regular) should be able to evolve from Old Amber fossil
        let aerodactyl = get_card_by_enum(CardId::A1210Aerodactyl);
        let old_amber = to_playable_card(&get_card_by_enum(CardId::A1218OldAmber), false);

        assert!(
            can_evolve_into(&aerodactyl, &old_amber),
            "Aerodactyl should be able to evolve from Old Amber fossil"
        );
    }

    #[test]
    fn test_aerodactyl_ex_can_evolve_from_old_amber() {
        // Aerodactyl ex should be able to evolve from Old Amber fossil
        let aerodactyl_ex = get_card_by_enum(CardId::A1a046AerodactylEx);
        let old_amber = to_playable_card(&get_card_by_enum(CardId::A1218OldAmber), false);

        assert!(
            can_evolve_into(&aerodactyl_ex, &old_amber),
            "Aerodactyl ex should be able to evolve from Old Amber fossil"
        );
    }

    #[test]
    fn test_omanyte_can_evolve_from_helix_fossil() {
        // Omanyte should be able to evolve from Helix Fossil
        let omanyte = get_card_by_enum(CardId::A1081Omanyte);
        let helix_fossil = to_playable_card(&get_card_by_enum(CardId::A1216HelixFossil), false);

        assert!(
            can_evolve_into(&omanyte, &helix_fossil),
            "Omanyte should be able to evolve from Helix Fossil"
        );
    }

    #[test]
    fn test_kabuto_can_evolve_from_dome_fossil() {
        // Kabuto should be able to evolve from Dome Fossil
        let kabuto = get_card_by_enum(CardId::A1158Kabuto);
        let dome_fossil = to_playable_card(&get_card_by_enum(CardId::A1217DomeFossil), false);

        assert!(
            can_evolve_into(&kabuto, &dome_fossil),
            "Kabuto should be able to evolve from Dome Fossil"
        );
    }

    #[test]
    fn test_aerodactyl_cannot_evolve_from_wrong_fossil() {
        // Aerodactyl should NOT be able to evolve from Helix Fossil (only Old Amber)
        let aerodactyl = get_card_by_enum(CardId::A1210Aerodactyl);
        let helix_fossil = to_playable_card(&get_card_by_enum(CardId::A1216HelixFossil), false);

        assert!(
            !can_evolve_into(&aerodactyl, &helix_fossil),
            "Aerodactyl should not be able to evolve from Helix Fossil"
        );
    }
}
