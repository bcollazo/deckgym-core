use std::sync::Arc;
use std::{cmp, cmp::min};

use log::debug;
use rand::distributions::WeightedIndex;
use rand::prelude::Distribution;
use rand::rngs::StdRng;
use rand::Rng;

use crate::{
    actions::{
        apply_evolve, handle_knockouts,
        professor_sada::generate_professor_sada_assignments,
        shared_mutations::{
            card_search_outcomes_with_filter_multiple, gladion_search_outcomes,
            item_search_outcomes, pokemon_search_outcomes, tool_search_outcomes,
        },
    },
    card_ids::CardId,
    card_logic::{
        acerola_targets, can_rare_candy_evolve, diantha_targets, fishing_net_candidates,
        genome_converter_y_sources, ilima_targets, mallow_targets, psychic_energy_sources,
        quick_grow_extract_candidates, wallace_candidates, water_pokemon_in_discard,
        LT_SURGE_TARGETS,
    },
    combinatorics::generate_combinations,
    effects::{CardEffect, TurnEffect},
    hooks::{get_stage, is_ancient_pokemon, is_future_pokemon, is_ultra_beast, ultra_beast_names},
    models::{Card, EnergyType, StatusCondition, TrainerCard, TrainerType},
    move_generation::{can_evolve_at_position, trainer_move_generation_implementation},
    tools::{enumerate_tool_choices, is_tool_effect_implemented},
    trainer_identity::canonical_trainer_id,
    State,
};

use super::{
    apply_action_helpers::{Mutation, Mutations},
    outcomes::{CoinSeq, Outcomes},
    Action, SimpleAction,
};

// This is a reducer of all actions relating to trainer cards.
pub fn forecast_trainer_action(
    acting_player: usize,
    state: &State,
    trainer_card: &TrainerCard,
) -> Outcomes {
    if trainer_card.trainer_card_type == TrainerType::Tool {
        if is_tool_effect_implemented(trainer_card) {
            return Outcomes::single_fn(attach_tool);
        }
        panic!("Unsupported Trainer Tool");
    }

    // Stadiums: placement is handled in wrap_with_common_logic, no additional effect needed
    if trainer_card.trainer_card_type == TrainerType::Stadium {
        return Outcomes::single_fn(|_, _, _| {});
    }

    // Dispatch on the first printing of this effect text, so every reprint shares one arm.
    let trainer_id =
        canonical_trainer_id(trainer_card).expect("Trainer effect should be in the database");
    match trainer_id {
        CardId::C1130RisingStar => Outcomes::single_fn(skyla_effect),
        // Canari: "Put 2 random Basic [L] Pokémon from your deck into your hand."
        CardId::C2085Canari => {
            card_search_outcomes_with_filter_multiple(acting_player, state, 2, |card| {
                card.is_basic() && card.is_type(EnergyType::Lightning)
            })
        }
        CardId::PC023Alder => Outcomes::single_fn(alder_effect),
        CardId::C2086Grimsley => grimsley_outcomes(),
        CardId::C2087YoungExpeditioner => Outcomes::single_fn(young_expeditioner_effect),
        CardId::C1129PokeMartGuy => {
            card_search_outcomes_with_filter_multiple(acting_player, state, 2, |card| {
                ["Super Potion", "Max Repel", "Full Heal"].contains(&card.get_name().as_str())
            })
        }
        CardId::C1128Rika => Outcomes::single_fn(rika_effect),
        CardId::C1127SerenasChoice => Outcomes::single_fn(serenas_choice_effect),
        CardId::C1126BluesProvocation => Outcomes::single_fn(lana_effect),
        CardId::C1125Lorelei => Outcomes::single_fn(lorelei_effect),
        CardId::PA001Potion => Outcomes::single_fn(potion_effect),
        CardId::PC009GenomeConverterY => Outcomes::single_fn(genome_converter_y_effect),
        CardId::C1122FullHeal => Outcomes::single_fn(full_heal_effect),
        CardId::C1120SuperPotion => Outcomes::single_fn(super_potion_effect),
        CardId::PA002XSpeed => Outcomes::single_fn(x_speed_effect),
        CardId::A2b111PokeBall => pokemon_search_outcomes(acting_player, state, true),
        CardId::PA006RedCard => Outcomes::single_fn(red_card_effect),
        CardId::A4b373ProfessorsResearch => Outcomes::single_fn(professor_oak_effect),
        CardId::A1219Erika => Outcomes::single_fn(erika_effect),
        CardId::A1220Misty => Outcomes::single_fn(misty_effect),
        CardId::C1119SweetHoney => Outcomes::single_fn(sweet_honey_effect),
        CardId::A1221Blaine => Outcomes::single_fn(blaine_effect),
        CardId::A2152Cynthia => Outcomes::single_fn(cynthia_effect),
        CardId::A1224Brock => Outcomes::single_fn(brock_effect),
        CardId::A2a072Irida => Outcomes::single_fn(irida_effect),
        CardId::A2b070PokemonCenterLady => Outcomes::single_fn(pokemon_center_lady_effect),
        CardId::A3155Lillie => Outcomes::single_fn(lillie_effect),
        CardId::A3151Guzma => Outcomes::single_fn(guzma_effect),
        CardId::A1222Koga => Outcomes::single_fn(koga_effect),
        CardId::A1223Giovanni => Outcomes::single_fn(giovanni_effect),
        CardId::A2b071Red => Outcomes::single_fn(red_effect),
        CardId::A1225Sabrina => Outcomes::single_fn(sabrina_effect),
        CardId::A1a065MythicalSlab => Outcomes::single_fn(mythical_slab_effect),
        CardId::A1a068Leaf => Outcomes::single_fn(leaf_effect),
        CardId::A2150Cyrus => Outcomes::single_fn(cyrus_effect),
        CardId::A3152Lana => Outcomes::single_fn(lana_effect),
        CardId::A2155Mars => Outcomes::single_fn(mars_effect),
        CardId::A3144RareCandy => Outcomes::single_fn(rare_candy_effect),
        CardId::A3a064Repel | CardId::C1121MaxRepel => Outcomes::single_fn(repel_effect),
        CardId::A2146PokemonCommunication => Outcomes::single_fn(pokemon_communication_effect),
        CardId::A2154Dawn => Outcomes::single_fn(dawn_effect),
        CardId::A4151ElementalSwitch => Outcomes::single_fn(elemental_switch_effect),
        CardId::A3a067Gladion => gladion_search_outcomes(acting_player, state),
        CardId::A3a069Lusamine => Outcomes::single_fn(lusamine_effect),
        CardId::A3149Ilima => Outcomes::single_fn(ilima_effect),
        CardId::A3154Mallow => Outcomes::single_fn(mallow_effect),
        CardId::A3150Kiawe => Outcomes::single_fn(kiawe_effect),
        CardId::A4157Lyra => Outcomes::single_fn(lyra_effect),
        CardId::A4156Will => Outcomes::single_fn(will_effect),
        CardId::A4160Jasmine => Outcomes::single_fn(jasmine_effect),
        CardId::A4158Silver => Outcomes::single_fn(silver_effect),
        CardId::A3b066EeveeBag => Outcomes::single_fn(eevee_bag_effect),
        CardId::B1217FlamePatch => Outcomes::single_fn(flame_patch_effect),
        CardId::A2153Volkner => Outcomes::single_fn(volkner_effect),
        CardId::C2083SilverFeather => Outcomes::single_fn(silver_feather_effect),
        CardId::B1225Copycat => Outcomes::single_fn(copycat_effect),
        CardId::A2b069Iono => Outcomes::single_fn(iono_effect),
        CardId::B1221Marlon => Outcomes::single_fn(marlon_effect),
        CardId::B1223May => may_effect(acting_player, state),
        CardId::B1224Fantina => Outcomes::single_fn(fantina_effect),
        CardId::B1226Lisia => lisia_effect(acting_player, state),
        CardId::A2a073CelesticTownElder => celestic_town_elder_effect(acting_player, state),
        CardId::A2a074Barry => Outcomes::single_fn(barry_effect),
        CardId::A2a075Adaman => Outcomes::single_fn(adaman_effect),
        CardId::B2149Diantha => Outcomes::single_fn(diantha_effect),
        CardId::B2152Piers => Outcomes::single_fn(piers_effect),
        CardId::B1a066ClemontsBackpack => Outcomes::single_fn(clemonts_backpack_effect),
        CardId::B1a068Clemont => clemont_effect(acting_player, state),
        CardId::B1a067QuickGrowExtract => quick_grow_extract_effect(acting_player, state),
        CardId::B1a069Serena => serena_effect(acting_player, state),
        CardId::B2a090Nemona => Outcomes::single_fn(nemona_effect),
        CardId::B2a091Arven => arven_outcomes(acting_player, state),
        CardId::B2a086ElectricGenerator => electric_generator_outcomes(),
        CardId::B2a088TeamStarGrunt => Outcomes::single_fn(team_effect),
        CardId::B2145LuckyIcePop => lucky_ice_pop_outcomes(state, acting_player),
        CardId::B2b066Maintenance => Outcomes::single_fn(maintenance_effect),
        CardId::B2b067Iris => Outcomes::single_fn(iris_effect),
        CardId::B2b068Calem => Outcomes::single_fn(calem_effect),
        CardId::B2b065NastyNotice => Outcomes::single_fn(nasty_notice_effect),
        CardId::A3b068Hau => Outcomes::single_fn(hau_effect),
        CardId::A3142BigMalasada => Outcomes::single_fn(big_malasada_effect),
        CardId::B2150Sightseer => sightseer_effect(acting_player, state),
        CardId::A2b072TeamRocketGrunt => team_rocket_grunt_outcomes(),
        CardId::B3147FieldBlower => Outcomes::single_fn(field_blower_effect),
        CardId::B3149Korrina => Outcomes::single_fn(korrina_effect),
        CardId::B3151Cheren => Outcomes::single_fn(cheren_effect),
        CardId::B3150Cabbie => card_search_outcomes_with_filter_multiple(
            acting_player,
            state,
            1,
            |card| matches!(card, Card::Trainer(tc) if tc.trainer_card_type == TrainerType::Stadium),
        ),
        CardId::B3152ParasolLady => parasol_lady_effect(acting_player, state),
        CardId::B3a071Juliana => card_search_outcomes_with_filter_multiple(
            acting_player,
            state,
            1,
            |card| matches!(card, Card::Pokemon(p) if p.stage == 2),
        ),
        CardId::B3a072ProfessorSada => Outcomes::single_fn(professor_sada_effect),
        CardId::B3a073ProfessorTuro => professor_turo_effect(acting_player, state),
        CardId::B3b066Elesa => Outcomes::single_fn(elesa_effect),
        CardId::B3b067PuppyLovingGirl => puppy_loving_girl_effect(acting_player, state),
        CardId::B3b068Wallace => wallace_effect(acting_player, state),
        CardId::B4145OrderPad => order_pad_outcomes(acting_player, state),
        CardId::B4152Skyla => Outcomes::single_fn(skyla_effect),
        CardId::B4153Wally => Outcomes::single_fn(wally_effect),
        CardId::B4150Psychic => Outcomes::single_fn(psychic_effect),
        CardId::B4151Drayden => Outcomes::single_fn(drayden_effect),
        CardId::B4a070TeamRocketsMasterPlan => team_rockets_master_plan_outcomes(),
        CardId::B4a067TeamRocketsThievingMachine => {
            team_rockets_thieving_machine_effect(acting_player, state)
        }
        CardId::B4a068TeamRocketsGoozooka => Outcomes::single_fn(team_rockets_goozooka_effect),
        CardId::B4a069TeamRocketsResearcher => team_rockets_researcher_outcomes(),
        CardId::B4a071TeamRocketsBoss => Outcomes::single_fn(team_rockets_boss_effect),
        // Information-only cards: "look at" / "reveal" moves no card between zones, so there is
        // nothing to simulate. Bots in this engine forecast over the full deck distribution rather
        // than a concrete deck order, so revealing information to a player is unobservable.
        //   - Hand Scope / Looker: reveal the opponent's hand / Supporters in their deck.
        //   - Pokédex: look at the top 3 cards of your deck.
        //   - Hiker / Morty: look at N cards from the top of a deck "and put them back in any
        //     order" — the identity ordering is always a legal choice and the engine's bots have
        //     no way to value a deck ordering, so reordering is a no-op here too.
        CardId::PA003HandScope
        | CardId::PA004PokedEx
        | CardId::A3a068Looker
        | CardId::A4161Hiker
        | CardId::A4a071Morty => Outcomes::single_fn(|_, _, _| {}),
        CardId::A3145RotomDEx => Outcomes::single_fn(rotom_dex_effect),
        CardId::A1a067Blue => Outcomes::single_fn(blue_effect),
        CardId::A1226LtSurge => Outcomes::single_fn(lt_surge_effect),
        CardId::A1a064PokemonFlute => Outcomes::single_fn(pokemon_flute_effect),
        CardId::A1a066BuddingExpeditioner => Outcomes::single_fn(budding_expeditioner_effect),
        CardId::A2151TeamGalacticGrunt => team_galactic_grunt_effect(acting_player, state),
        CardId::A3143FishingNet => fishing_net_outcomes(acting_player, state),
        CardId::A3148Acerola => Outcomes::single_fn(acerola_effect),
        CardId::A3153Sophocles => Outcomes::single_fn(sophocles_effect),
        CardId::A3a063BeastWall => Outcomes::single_fn(beast_wall_effect),
        CardId::A4152SquirtBottle => Outcomes::single_fn(squirt_bottle_effect),
        CardId::A4159Fisher => fisher_outcomes(acting_player, state),
        CardId::A4a069Whitney => Outcomes::single_fn(whitney_effect),
        CardId::A4a070TravelingMerchant => traveling_merchant_effect(acting_player, state),
        CardId::B1213PrankSpinner => Outcomes::single_fn(prank_spinner_effect),
        CardId::B1215HittingHammer => hitting_hammer_outcomes(),
        CardId::B1222Hala => Outcomes::single_fn(hala_effect),
        CardId::B2151Juggler => Outcomes::single_fn(juggler_effect),
        CardId::A3b069Penny => Outcomes::single_fn(penny_effect),
        _ => panic!("Unsupported Trainer Card"),
    }
}

/// Grimsley: "Flip a coin. If heads, during this turn, attacks used by your Liepard or Bisharp do
/// +100 damage to your opponent's Active Pokémon."
fn grimsley_outcomes() -> Outcomes {
    Outcomes::binary_coin(
        Box::new(|_, state, _| {
            state.add_turn_effect(
                TurnEffect::IncreasedDamageForSpecificPokemon {
                    amount: 100,
                    pokemon_names: vec!["Liepard".to_string(), "Bisharp".to_string()],
                },
                0,
            );
        }),
        Box::new(|_, _, _| {}),
    )
}

/// Penny: "Look at a random Supporter card that's not Penny from your opponent's deck and shuffle
/// it back into their deck. Use the effect of that card as the effect of this card."
///
/// The copied Supporter is picked with the shared RNG *inside* the mutation rather than branching
/// the forecast over every Supporter in the opponent's deck. Branching would both explode the game
/// tree (each candidate's own outcomes multiply through) and leak the opponent's deck contents to
/// the forecasting bots — the same reason Team Rocket's Researcher resolves its pulls this way.
/// The chosen Supporter's own outcome distribution is then sampled with that RNG, exactly as
/// `apply_action` would have done had the player played it directly.
///
/// Only Supporters this engine actually implements are eligible, so copying can never reach the
/// `panic!` arm above. Penny itself is excluded by name, as the card says, which also rules out
/// unbounded recursion.
fn penny_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    let opponent = (action.actor + 1) % 2;
    let candidates: Vec<Arc<TrainerCard>> = state.decks[opponent]
        .cards
        .iter()
        .filter_map(|card| match card {
            Card::Trainer(trainer_card)
                if trainer_card.trainer_card_type == TrainerType::Supporter
                    && trainer_card.name != "Penny"
                    && trainer_move_generation_implementation(state, trainer_card).is_some() =>
            {
                Some(trainer_card.clone())
            }
            _ => None,
        })
        .collect();

    // "...and shuffle it back into their deck": nothing leaves the deck, but the look-and-shuffle
    // still reorders it.
    state.decks[opponent].shuffle(false, rng);

    if candidates.is_empty() {
        debug!("Penny: No eligible Supporter in the opponent's deck");
        return;
    }
    let chosen = &candidates[rng.gen_range(0..candidates.len())];

    // The copied Supporter is picked before its play condition is checked, exactly as the card
    // reads ("a random Supporter card"). If that Supporter could not legally be played right now
    // — Sabrina with an empty opposing Bench, Erika with no damaged [G] Pokémon — its effect
    // simply fizzles. This is not just a rules nicety: several effects push their choice list onto
    // the move-generation stack unconditionally, so running one with no legal target would leave
    // the game with an empty action list.
    let is_playable = trainer_move_generation_implementation(state, chosen)
        .is_some_and(|actions| !actions.is_empty());
    if !is_playable {
        debug!(
            "Penny: {} has no legal target right now, so nothing happens",
            chosen.name
        );
        return;
    }
    debug!("Penny: Copying the effect of {}", chosen.name);

    let (probabilities, mut mutations) =
        forecast_trainer_action(action.actor, state, chosen).into_branches();
    let chosen_index = if probabilities.len() == 1 {
        0
    } else {
        WeightedIndex::new(&probabilities)
            .expect("Copied Supporter outcomes should form a valid distribution")
            .sample(rng)
    };
    mutations.remove(chosen_index)(rng, state, action);
}

/// Rotom Dex: "Look at the top card of your deck. Then, you may shuffle your deck." The look is
/// unobservable here (see the information-only cards above); the optional shuffle is a real choice.
fn rotom_dex_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    state.move_generation_stack.push((
        action.actor,
        vec![SimpleAction::Noop, SimpleAction::ShuffleOwnDeck],
    ));
}

/// Blue: "During your opponent's next turn, all of your Pokémon take -10 damage from attacks from
/// your opponent's Pokémon."
fn blue_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    state.add_turn_effect(
        TurnEffect::ReducedDamageForAllPokemon {
            amount: 10,
            player: action.actor,
        },
        1,
    );
}

/// Alder: "During this turn, attacks used by your Bouffalant and Volcarona cost 2 less [C]
/// Energy."
fn alder_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    state.add_turn_effect(
        TurnEffect::ReducedAttackCostForSpecificPokemon {
            amount: 2,
            pokemon_names: vec!["Bouffalant".to_string(), "Volcarona".to_string()],
        },
        0,
    );
}

/// Young Expeditioner: "During your opponent's next turn, all of your Basic Pokémon take -20
/// damage from attacks from your opponent's Pokémon."
fn young_expeditioner_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    state.add_turn_effect(
        TurnEffect::ReducedDamageForBasicPokemon {
            amount: 20,
            player: action.actor,
        },
        1,
    );
}

/// Beast Wall: "During your opponent's next turn, all of your Ultra Beasts take -20 damage from
/// attacks from your opponent's Pokémon." The playability condition (opponent has no points) is
/// enforced in move generation.
fn beast_wall_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    state.add_turn_effect(
        TurnEffect::ReducedDamageForSpecificPokemon {
            amount: 20,
            pokemon_names: ultra_beast_names()
                .iter()
                .map(|name| name.to_string())
                .collect(),
            player: action.actor,
            attacker_must_be_ex: false,
        },
        1,
    );
}

/// Hala: "During your opponent's next turn, if your Hariyama or Crabominable would be Knocked Out
/// by damage from an attack, it is not Knocked Out and its remaining HP becomes 10."
fn hala_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    state.add_turn_effect(
        TurnEffect::SurviveKnockOutForSpecificPokemon {
            pokemon_names: vec!["Hariyama".to_string(), "Crabominable".to_string()],
            player: action.actor,
            remaining_hp: 10,
        },
        1,
    );
}

/// Sophocles: "During this turn, attacks used by your Alolan Golem, Vikavolt, or Togedemaru do
/// +30 damage to your opponent's Active Pokémon."
fn sophocles_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    state.add_turn_effect(
        TurnEffect::IncreasedDamageForSpecificPokemon {
            amount: 30,
            pokemon_names: vec![
                "Alolan Golem".to_string(),
                "Vikavolt".to_string(),
                "Togedemaru".to_string(),
            ],
        },
        0,
    );
}

/// Lt. Surge: "Move all [L] Energy from your Benched Pokémon to your Raichu, Electrode, or
/// Electabuzz in the Active Spot." Deterministic — every Lightning Energy on the Bench moves.
fn lt_surge_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let active_matches = state
        .maybe_get_active(player)
        .is_some_and(|p| LT_SURGE_TARGETS.contains(&p.get_name().as_str()));
    if !active_matches {
        return;
    }
    move_all_bench_energy_to_active(state, player, Some(EnergyType::Lightning));
}

/// Juggler: "Move all Energy from each of your Benched Pokémon to your Active Pokémon."
fn juggler_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    if state.maybe_get_active(action.actor).is_none() {
        return;
    }
    move_all_bench_energy_to_active(state, action.actor, None);
}

/// Moves every Energy (or every Energy of `only_type`, when given) from `player`'s Benched Pokémon
/// onto their Active Pokémon. Shared by Lt. Surge and Juggler.
fn move_all_bench_energy_to_active(
    state: &mut State,
    player: usize,
    only_type: Option<EnergyType>,
) {
    let mut moved: Vec<EnergyType> = Vec::new();
    for pokemon in state.in_play_pokemon[player][1..4].iter_mut().flatten() {
        match only_type {
            Some(energy_type) => {
                let (matching, rest): (Vec<_>, Vec<_>) = pokemon
                    .attached_energy
                    .iter()
                    .partition(|e| **e == energy_type);
                pokemon.attached_energy = rest;
                moved.extend(matching);
            }
            None => moved.append(&mut pokemon.attached_energy),
        }
    }
    if moved.is_empty() {
        return;
    }
    debug!(
        "Moving {} Energy from the Bench to the Active Pokemon",
        moved.len()
    );
    if let Some(active) = state.in_play_pokemon[player][0].as_mut() {
        active.attached_energy.extend(moved);
    }
}

/// Budding Expeditioner: "Put your Mew ex in the Active Spot into your hand."
fn budding_expeditioner_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    if state
        .maybe_get_active(player)
        .is_none_or(|p| p.get_name() != "Mew ex")
    {
        return;
    }
    // Mirrors Koga: the whole stack goes back to hand and the attached Energy disappears.
    state.return_from_play_to_hand(player, 0);
    state.trigger_promotion_or_declare_winner(player);
}

/// Pokémon Flute: "Put a Basic Pokémon from your opponent's discard pile onto their Bench."
/// The player who plays the card chooses which Basic to bench.
fn pokemon_flute_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let opponent = (action.actor + 1) % 2;
    let has_bench_space = state.in_play_pokemon[opponent]
        .iter()
        .enumerate()
        .any(|(i, slot)| i > 0 && slot.is_none());
    if !has_bench_space {
        return;
    }
    let mut seen: Vec<Card> = Vec::new();
    let choices: Vec<SimpleAction> = state.discard_piles[opponent]
        .iter()
        .filter(|card| matches!(card, Card::Pokemon(p) if p.stage == 0))
        .filter(|card| {
            // Two copies of the same Basic are the same choice.
            if seen.contains(card) {
                false
            } else {
                seen.push((*card).clone());
                true
            }
        })
        .map(|card| SimpleAction::BenchOpponentPokemonFromDiscard { card: card.clone() })
        .collect();
    if !choices.is_empty() {
        state.move_generation_stack.push((action.actor, choices));
    }
}

/// Acerola: "Choose 1 of your Palossand or Mimikyu that has damage on it, and move 40 of its damage
/// to your opponent's Active Pokémon."
fn acerola_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let choices: Vec<SimpleAction> = acerola_targets(state, action.actor)
        .into_iter()
        .map(
            |from_in_play_idx| SimpleAction::MoveDamageToOpponentActive {
                from_in_play_idx,
                amount: 40,
            },
        )
        .collect();
    if !choices.is_empty() {
        state.move_generation_stack.push((action.actor, choices));
    }
}

/// Whitney: "Heal 60 damage from 1 of your Miltank, and it recovers from being Asleep, Paralyzed,
/// and Confused." Note it does NOT cure Poisoned or Burned, so this cannot reuse
/// `Heal { cure_status: true }`.
fn whitney_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let choices: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, pokemon)| pokemon.get_name() == "Miltank")
        .map(|(in_play_idx, _)| SimpleAction::HealAndCureConditions {
            in_play_idx,
            amount: 60,
            conditions: vec![
                StatusCondition::Asleep,
                StatusCondition::Paralyzed,
                StatusCondition::Confused,
            ],
        })
        .collect();
    if !choices.is_empty() {
        state.move_generation_stack.push((action.actor, choices));
    }
}

/// Squirt Bottle: "Discard a [R] Energy from your opponent's Active Pokémon."
fn squirt_bottle_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let opponent = (action.actor + 1) % 2;
    let has_fire = state
        .maybe_get_active(opponent)
        .is_some_and(|p| p.attached_energy.contains(&EnergyType::Fire));
    if has_fire {
        state.discard_from_active(opponent, &[EnergyType::Fire]);
    }
}

/// Prank Spinner: "A card from among both player's hands is chosen at random, revealed to the
/// other player, and shuffled into its owner's deck."
fn prank_spinner_effect(rng: &mut StdRng, state: &mut State, _: &Action) {
    let total = state.hands[0].len() + state.hands[1].len();
    if total == 0 {
        return;
    }
    let pick = rng.gen_range(0..total);
    let (owner, idx) = if pick < state.hands[0].len() {
        (0, pick)
    } else {
        (1, pick - state.hands[0].len())
    };
    let card = state.hands[owner].remove(idx);
    debug!("Prank Spinner: Shuffling {card} from player {owner}'s hand into their deck");
    state.decks[owner].cards.push(card);
    state.decks[owner].shuffle(false, rng);
}

/// Hitting Hammer: "Flip 2 coins. If both of them are heads, discard a random Energy from your
/// opponent's Active Pokémon."
fn hitting_hammer_outcomes() -> Outcomes {
    Outcomes::binomial_by_heads(2, |heads| {
        Box::new(
            move |rng: &mut StdRng, state: &mut State, action: &Action| {
                if heads < 2 {
                    return;
                }
                let opponent = (action.actor + 1) % 2;
                let energies = state
                    .maybe_get_active(opponent)
                    .map(|p| p.attached_energy.clone())
                    .unwrap_or_default();
                if energies.is_empty() {
                    return;
                }
                let energy = energies[rng.gen_range(0..energies.len())];
                state.discard_from_active(opponent, &[energy]);
            },
        )
    })
}

/// Team Galactic Grunt: "Put 1 random Glameow, Stunky, or Croagunk from your deck into your hand."
fn team_galactic_grunt_effect(acting_player: usize, state: &State) -> Outcomes {
    card_search_outcomes_with_filter_multiple(acting_player, state, 1, |card| {
        matches!(card.get_name().as_str(), "Glameow" | "Stunky" | "Croagunk")
    })
}

/// Traveling Merchant: "Look at the top 4 cards of your deck. Put all Pokémon Tool cards you find
/// there into your hand. Shuffle the other cards back into your deck."
fn traveling_merchant_effect(acting_player: usize, state: &State) -> Outcomes {
    look_at_top_and_take(
        acting_player,
        state,
        4,
        |card| matches!(card, Card::Trainer(tc) if tc.trainer_card_type == TrainerType::Tool),
    )
}

/// Shared "look at the top `look_count` cards of your deck, put the matching ones into your hand,
/// shuffle the rest back" implementation (Sightseer, Puppy-Loving Girl, Traveling Merchant).
fn look_at_top_and_take<F>(
    acting_player: usize,
    state: &State,
    look_count: usize,
    matches_filter: F,
) -> Outcomes
where
    F: Fn(&Card) -> bool + Clone + 'static,
{
    let deck_cards: Vec<Card> = state.decks[acting_player].cards.to_vec();
    let look_count = min(look_count, deck_cards.len());
    if look_count == 0 {
        return Outcomes::single_fn(|_, _, _| {});
    }

    let top_combinations = generate_combinations(&deck_cards, look_count);
    let num_outcomes = top_combinations.len();
    let probabilities = vec![1.0 / num_outcomes as f64; num_outcomes];
    let mut outcomes: Mutations = vec![];
    for top_cards in top_combinations {
        let matches_filter = matches_filter.clone();
        outcomes.push(Box::new(move |rng, state, _action| {
            for card in &top_cards {
                if matches_filter(card) {
                    state.transfer_card_from_deck_to_hand(acting_player, card);
                }
            }
            state.decks[acting_player].shuffle(false, rng);
        }));
    }
    Outcomes::from_parts(probabilities, outcomes)
}

/// Fishing Net: "Put a random Basic [W] Pokémon from your discard pile into your hand."
fn fishing_net_outcomes(acting_player: usize, state: &State) -> Outcomes {
    random_from_discard_to_hand(fishing_net_candidates(state, acting_player))
}

/// One equally-weighted outcome per candidate card in the discard pile, each moving that card
/// into the actor's hand. Returns a no-op when there are no candidates.
fn random_from_discard_to_hand(candidates: Vec<Card>) -> Outcomes {
    if candidates.is_empty() {
        return Outcomes::single_fn(|_, _, _| {});
    }
    let num_outcomes = candidates.len();
    let probabilities = vec![1.0 / (num_outcomes as f64); num_outcomes];
    let mut outcomes: Mutations = vec![];
    for card in candidates {
        outcomes.push(Box::new(move |_, state, action| {
            if let Some(idx) = state.discard_piles[action.actor]
                .iter()
                .position(|c| *c == card)
            {
                state.discard_piles[action.actor].remove(idx);
                state.hands[action.actor].push(card.clone());
            }
        }));
    }
    Outcomes::from_parts(probabilities, outcomes)
}

/// Fisher: "Flip 3 coins. For each heads, a [W] Pokémon is chosen at random from your discard pile
/// and put into your hand."
///
/// Which specific [W] Pokémon each heads pulls is picked at random with the shared RNG rather than
/// branching over every combination, mirroring Team Rocket's Researcher — otherwise the game tree
/// would explode combinatorially for an effect the bots cannot steer.
fn fisher_outcomes(acting_player: usize, state: &State) -> Outcomes {
    let has_candidates = !water_pokemon_in_discard(state, acting_player).is_empty();
    Outcomes::binomial_by_heads(3, move |heads| {
        Box::new(
            move |rng: &mut StdRng, state: &mut State, action: &Action| {
                if !has_candidates {
                    return;
                }
                for _ in 0..heads {
                    let candidates = water_pokemon_in_discard(state, action.actor);
                    if candidates.is_empty() {
                        break;
                    }
                    let card = candidates[rng.gen_range(0..candidates.len())].clone();
                    if let Some(idx) = state.discard_piles[action.actor]
                        .iter()
                        .position(|c| *c == card)
                    {
                        state.discard_piles[action.actor].remove(idx);
                        state.hands[action.actor].push(card);
                    }
                }
            },
        )
    })
}

fn big_malasada_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    // Heal 10 damage and remove a random Special Condition from your Active Pokémon.
    if let Some(active) = state.in_play_pokemon[action.actor][0].as_mut() {
        active.heal(10);
        let conditions: Vec<StatusCondition> = [
            active.is_poisoned().then_some(StatusCondition::Poisoned),
            active.is_paralyzed().then_some(StatusCondition::Paralyzed),
            active.is_asleep().then_some(StatusCondition::Asleep),
            active.is_burned().then_some(StatusCondition::Burned),
            active.is_confused().then_some(StatusCondition::Confused),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !conditions.is_empty() {
            let chosen = conditions[rng.gen_range(0..conditions.len())];
            active.clear_status_condition(chosen);
        }
    }
}

fn iris_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, if your opponent's Active Pokémon is Knocked Out by damage from
    // an attack used by your Haxorus, you get 1 more point.
    state.add_turn_effect(TurnEffect::BonusPointForHaxorusActiveKO, 0);
}

fn maintenance_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let hand_cards = state.hands[action.actor].to_vec();
    let shuffle_choices: Vec<SimpleAction> = generate_combinations(&hand_cards, 2)
        .into_iter()
        .map(|cards| SimpleAction::ShuffleOwnCardsIntoDeck { cards })
        .collect();

    if !shuffle_choices.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, shuffle_choices));
    }
}

fn calem_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Draw a card for each Mega Evolution Pokémon ex in play (both yours and your opponent's).
    let mega_count = state
        .in_play_pokemon
        .iter()
        .flat_map(|player_pokemon| player_pokemon.iter())
        .flatten()
        .filter(|p| p.card.is_mega())
        .count();
    debug!(
        "Calem: {} Mega Evolution Pokemon ex in play, drawing {} cards",
        mega_count, mega_count
    );
    for _ in 0..mega_count {
        state.maybe_draw_card(action.actor);
    }
}

fn nasty_notice_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Your opponent discards cards from their hand until they have 4 cards in their hand.
    let opponent = (action.actor + 1) % 2;
    let excess_cards = state.hands[opponent].len().saturating_sub(4);

    if excess_cards == 0 {
        return;
    }

    let choices = generate_combinations(&state.hands[opponent], excess_cards)
        .into_iter()
        .map(|cards| SimpleAction::DiscardOwnCards { cards })
        .collect::<Vec<_>>();

    state.move_generation_stack.push((opponent, choices));
}

fn erika_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    inner_healing_effect(rng, state, action, 50, Some(EnergyType::Grass));
}

fn marlon_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Heal 70 damage from 1 of your Carracosta or Jellicent.
    let targets = ["Carracosta", "Jellicent"];
    let possible_moves = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, x)| targets.contains(&x.get_name().as_str()))
        .map(|(i, _)| SimpleAction::Heal {
            in_play_idx: i,
            amount: 70,
            cure_status: false,
        })
        .collect::<Vec<_>>();
    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

fn irida_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Heal 40 damage from each of your Pokémon that has any Water Energy attached.
    debug!("Irida: Healing 40 damage from each Pokemon with Water Energy attached");
    for pokemon in state.in_play_pokemon[action.actor].iter_mut().flatten() {
        if pokemon.attached_energy.contains(&EnergyType::Water) {
            pokemon.heal(40);
        }
    }
}

fn pokemon_center_lady_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Heal 30 damage from 1 of your Pokémon, and it recovers from all Special Conditions.
    debug!("Pokemon Center Lady: Healing 30 damage and curing status conditions");
    let possible_moves = state
        .enumerate_in_play_pokemon(action.actor)
        .map(|(i, _)| SimpleAction::Heal {
            in_play_idx: i,
            amount: 30,
            cure_status: true,
        })
        .collect::<Vec<_>>();
    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

fn lillie_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let possible_moves = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, x)| get_stage(x) == 2)
        .map(|(i, _)| SimpleAction::Heal {
            in_play_idx: i,
            amount: 60,
            cure_status: false,
        })
        .collect::<Vec<_>>();
    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

fn field_blower_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // "Discard a Pokémon Tool card from a Pokémon" — one choice per *attached Tool*, not per
    // Pokémon, so a Pokémon holding two (Revavroom's Dual Customization) lets the player pick
    // which one goes.
    let mut choices: Vec<SimpleAction> = (0..2)
        .flat_map(|player| {
            state
                .enumerate_in_play_pokemon(player)
                .flat_map(move |(in_play_idx, pokemon)| {
                    (0..pokemon.attached_tools.len()).map(move |tool_idx| {
                        SimpleAction::DiscardToolFromPokemon {
                            player,
                            in_play_idx,
                            tool_idx,
                        }
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect();
    if state.active_stadium.is_some() {
        choices.push(SimpleAction::DiscardActiveStadium);
    }
    if !choices.is_empty() {
        state.move_generation_stack.push((action.actor, choices));
    }
}

fn korrina_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your [F] Pokémon do +30 damage to your opponent's Active Pokémon ex.
    state.add_turn_effect(
        TurnEffect::IncreasedDamageForTypeAgainstEx {
            amount: 30,
            energy_type: EnergyType::Fighting,
        },
        0,
    );
}

fn parasol_lady_effect(acting_player: usize, state: &State) -> Outcomes {
    // Put 1 of your [W] Pokémon in play, except any Pokémon ex, into your hand.
    let choices: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(acting_player)
        .filter(|(_, pokemon)| pokemon.is_type(EnergyType::Water) && !pokemon.card.is_ex())
        .map(|(in_play_idx, _)| SimpleAction::ReturnPokemonToHand { in_play_idx })
        .collect();

    Outcomes::single_fn(move |_, state, action| {
        if !choices.is_empty() {
            state
                .move_generation_stack
                .push((action.actor, choices.clone()));
        }
    })
}

fn professor_turo_effect(acting_player: usize, state: &State) -> Outcomes {
    // Shuffle 1 of your Future Pokémon in play into your deck.
    let choices: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(acting_player)
        .filter(|(_, pokemon)| is_future_pokemon(&pokemon.get_name()))
        .map(|(in_play_idx, _)| SimpleAction::ShuffleInPlayPokemonIntoDeck { in_play_idx })
        .collect();

    Outcomes::single_fn(move |_, state, action| {
        if !choices.is_empty() {
            state
                .move_generation_stack
                .push((action.actor, choices.clone()));
        }
    })
}

fn guzma_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let opponent = (action.actor + 1) % 2;
    let tool_indices: Vec<usize> = state
        .enumerate_in_play_pokemon(opponent)
        .filter(|(_, pokemon)| pokemon.has_tool_attached())
        .map(|(idx, _)| idx)
        .collect();

    for idx in tool_indices {
        state.discard_all_tools(opponent, idx);
    }

    // Resolve knockouts only after Guzma has discarded every opponent tool.
    handle_knockouts(state, (action.actor, 0), false);
}

fn potion_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    inner_healing_effect(rng, state, action, 20, None);
}

/// Genome Converter Y: move all [P] Energy from 1 of your Benched [P] Pokémon to your Mega Mewtwo
/// Y ex in the Active Spot.
fn genome_converter_y_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let possible_moves = genome_converter_y_sources(state, action.actor)
        .into_iter()
        .map(|(from_in_play_idx, amount)| SimpleAction::MoveEnergy {
            from_in_play_idx,
            to_in_play_idx: 0,
            energy_type: EnergyType::Psychic,
            amount,
        })
        .collect::<Vec<_>>();
    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

/// Full Heal: "Your Active Pokémon recovers from all Special Conditions."
fn full_heal_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    if let Some(active) = state.in_play_pokemon[action.actor][0].as_mut() {
        active.cure_status_conditions();
    }
}

/// Super Potion: heal 40 from 1 of your Pokémon with Energy attached; if damage was healed,
/// discard a random Energy from it. The random Energy is drawn now, per candidate, which is
/// distributed identically to drawing it when the heal resolves.
fn super_potion_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    let possible_moves = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, x)| x.is_damaged() && !x.attached_energy.is_empty())
        .map(|(in_play_idx, x)| SimpleAction::HealAndDiscardEnergy {
            in_play_idx,
            heal_amount: 40,
            discard_energies: vec![x.attached_energy[rng.gen_range(0..x.attached_energy.len())]],
        })
        .collect::<Vec<_>>();
    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

// Coin flip: heads = random Item from deck to hand, tails = random Tool from deck to hand
fn arven_outcomes(acting_player: usize, state: &State) -> Outcomes {
    let (item_probs, item_mutations) = item_search_outcomes(acting_player, state).into_branches();
    let (tool_probs, tool_mutations) = tool_search_outcomes(acting_player, state).into_branches();

    let mut branches = vec![];

    for (p, m) in item_probs.into_iter().zip(item_mutations) {
        branches.push((p * 0.5, m, vec![CoinSeq(vec![true])]));
    }
    for (p, m) in tool_probs.into_iter().zip(tool_mutations) {
        branches.push((p * 0.5, m, vec![CoinSeq(vec![false])]));
    }

    Outcomes::from_coin_branches(branches)
        .expect("arven_outcomes should produce valid coin branches")
}

// Order Pad: "Flip a coin. If heads, put a random Item card from your deck into your hand."
fn order_pad_outcomes(acting_player: usize, state: &State) -> Outcomes {
    let (item_probs, item_mutations) = item_search_outcomes(acting_player, state).into_branches();

    let mut branches: Vec<(f64, Mutation, Vec<CoinSeq>)> = Vec::with_capacity(item_probs.len() + 1);
    for (p, m) in item_probs.into_iter().zip(item_mutations) {
        branches.push((p * 0.5, m, vec![CoinSeq(vec![true])]));
    }
    let tails_mutation: Mutation = Box::new(|_, _, _| debug!("Order Pad: Flipped tails"));
    branches.push((0.5, tails_mutation, vec![CoinSeq(vec![false])]));

    // Not `binary_coin`: heads fans out into many equally-weighted search outcomes (one per
    // distinct Item card in the deck), not a single mutation.
    Outcomes::from_coin_branches(branches).expect("Order Pad coin branches should be valid")
}

fn team_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    // Discard a random Energy from among all Energy attached to opponent Pokémon with an Ability.
    let opponent = (action.actor + 1) % 2;
    let mut eligible_energy: Vec<(usize, EnergyType)> = Vec::new();

    for (in_play_idx, pokemon) in state.enumerate_in_play_pokemon(opponent) {
        if pokemon.ability().is_some() {
            for energy in pokemon.attached_energy.iter().copied() {
                eligible_energy.push((in_play_idx, energy));
            }
        }
    }

    if !eligible_energy.is_empty() {
        let random_idx = rng.gen_range(0..eligible_energy.len());
        let (in_play_idx, energy) = eligible_energy[random_idx];
        state.discard_energy_from_in_play(opponent, in_play_idx, &[energy]);
    }
}

fn lucky_ice_pop_outcomes(_state: &State, _acting_player: usize) -> Outcomes {
    let heads_mutation = Box::new(|_: &mut StdRng, state: &mut State, action: &Action| {
        if let Some(active) = state.in_play_pokemon[action.actor][0].as_mut() {
            active.heal(20);
        }
        // Card was already discarded by wrap_with_common_logic, move it back to hand
        if let SimpleAction::Play { trainer_card } = &action.action {
            let card = Card::Trainer(trainer_card.clone());
            if let Some(pos) = state.discard_piles[action.actor]
                .iter()
                .position(|c| *c == card)
            {
                state.discard_piles[action.actor].remove(pos);
                state.hands[action.actor].push(card);
            }
        }
    });

    let tails_mutation = Box::new(|_: &mut StdRng, state: &mut State, action: &Action| {
        if let Some(active) = state.in_play_pokemon[action.actor][0].as_mut() {
            active.heal(20);
        }
    });

    Outcomes::binary_coin(heads_mutation, tails_mutation)
}

fn will_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    state.set_pending_will_first_heads();
}

fn electric_generator_outcomes() -> Outcomes {
    let heads_mutation = Box::new(|_: &mut StdRng, state: &mut State, action: &Action| {
        let possible_moves = state
            .enumerate_bench_pokemon(action.actor)
            .filter(|(_, pokemon)| pokemon.is_type(EnergyType::Lightning))
            .map(|(in_play_idx, _)| SimpleAction::Attach {
                attachments: vec![(1, EnergyType::Lightning, in_play_idx)],
                is_turn_energy: false,
            })
            .collect::<Vec<_>>();

        if !possible_moves.is_empty() {
            state
                .move_generation_stack
                .push((action.actor, possible_moves));
        }
    });
    let tails_mutation = Box::new(|_: &mut StdRng, _: &mut State, _: &Action| {});

    Outcomes::binary_coin(heads_mutation, tails_mutation)
}

// Queues up the decision of healing an in_play pokemon that matches energy (if None, then any)
fn inner_healing_effect(
    _: &mut StdRng,
    state: &mut State,
    action: &Action,
    amount: u32,
    energy: Option<EnergyType>,
) {
    let possible_moves = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, x)| energy.is_none() || x.is_type(EnergyType::Grass))
        .map(|(i, _)| SimpleAction::Heal {
            in_play_idx: i,
            amount,
            cure_status: false,
        })
        .collect::<Vec<_>>();
    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

/// Sweet Honey: choose 1 of your damaged Pokémon first (the Pokémon Potion could heal); the coins
/// are flipped only after the choice (`SimpleAction::FlipUntilTailsThenHeal`, 20 per heads, at
/// most 8 heads).
fn sweet_honey_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let possible_moves = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, x)| x.is_damaged())
        .map(|(i, _)| SimpleAction::FlipUntilTailsThenHeal {
            in_play_idx: i,
            amount_per_heads: 20,
            max_heads: 8,
        })
        .collect::<Vec<_>>();
    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

/// Misty: choose 1 of your [W] Pokémon first; the coins are flipped only after the choice
/// (`SimpleAction::FlipUntilTailsThenAttach`, at most 5 heads).
fn misty_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let possible_moves = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, x)| x.is_type(EnergyType::Water))
        .map(|(i, _)| SimpleAction::FlipUntilTailsThenAttach {
            in_play_idx: i,
            energy_type: EnergyType::Water,
            max_heads: 5,
        })
        .collect::<Vec<_>>();
    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

// Remember to implement these in the main controller / hooks.
fn x_speed_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    state.add_turn_effect(TurnEffect::ReducedRetreatCost { amount: 1 }, 0);
}
fn leaf_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    state.add_turn_effect(TurnEffect::ReducedRetreatCost { amount: 2 }, 0);
}

fn sabrina_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)
    let opponent_player = (action.actor + 1) % 2;
    let possible_moves = state
        .enumerate_bench_pokemon(opponent_player)
        .map(|(i, _)| SimpleAction::Activate {
            player: opponent_player,
            in_play_idx: i,
        })
        .collect::<Vec<_>>();
    state
        .move_generation_stack
        .push((opponent_player, possible_moves));
}

fn repel_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Repel / Max Repel: switch out your opponent's Active Basic / Stage 2 Pokémon to the Bench.
    // (Your opponent chooses the new Active Pokémon.) Eligibility is checked at move generation.
    let opponent_player = (action.actor + 1) % 2;
    let possible_moves = state
        .enumerate_bench_pokemon(opponent_player)
        .map(|(i, _)| SimpleAction::Activate {
            player: opponent_player,
            in_play_idx: i,
        })
        .collect::<Vec<_>>();
    state
        .move_generation_stack
        .push((opponent_player, possible_moves));
}

fn cyrus_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Switch 1 of your opponent's Pokemon that has damage on it to the Active Spot.
    let opponent_player = (action.actor + 1) % 2;
    let possible_moves = state
        .enumerate_bench_pokemon(opponent_player)
        .filter(|(_, x)| x.is_damaged())
        .map(|(in_play_idx, _)| SimpleAction::Activate {
            player: opponent_player,
            in_play_idx,
        })
        .collect::<Vec<_>>();
    state
        .move_generation_stack
        .push((action.actor, possible_moves));
}

fn lana_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Switch in 1 of your opponent's Benched Pokemon to the Active Spot.
    let opponent_player = (action.actor + 1) % 2;
    let possible_moves = state
        .enumerate_bench_pokemon(opponent_player)
        .map(|(in_play_idx, _)| SimpleAction::Activate {
            player: opponent_player,
            in_play_idx,
        })
        .collect::<Vec<_>>();
    state
        .move_generation_stack
        .push((action.actor, possible_moves));
}

fn mars_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    // Your opponent shuffles their hand into their deck and draws a card for each of their remaining points needed to win.
    let opponent_player = (action.actor + 1) % 2;
    let opponent_points = state.points[opponent_player];
    let cards_to_draw = (3 - opponent_points) as usize;

    debug!(
        "Mars: Opponent has {} points, shuffling hand and drawing {} cards",
        opponent_points, cards_to_draw
    );

    // Shuffle opponent's hand back into deck
    state.decks[opponent_player]
        .cards
        .append(&mut state.hands[opponent_player]);
    state.decks[opponent_player].shuffle(false, rng);

    // Draw cards
    for _ in 0..cards_to_draw {
        if let Some(card) = state.decks[opponent_player].draw() {
            state.hands[opponent_player].push(card);
        }
    }
}

fn giovanni_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your Pokémon do +10 damage to your opponent's Active Pokémon.
    state.add_turn_effect(TurnEffect::IncreasedDamage { amount: 10 }, 0);
}

fn barry_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your Snorlax, Heracross, and Staraptor cost 2 less [C] Energy.
    state.add_turn_effect(
        TurnEffect::ReducedAttackCostForSpecificPokemon {
            amount: 2,
            pokemon_names: vec![
                "Snorlax".to_string(),
                "Heracross".to_string(),
                "Staraptor".to_string(),
            ],
        },
        0,
    );
}

fn adaman_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // During your opponent's next turn, all of your [M] Pokémon take -20 damage from attacks.
    state.add_turn_effect(
        TurnEffect::ReducedDamageForType {
            amount: 20,
            energy_type: EnergyType::Metal,
            player: action.actor,
        },
        1,
    );
}

fn jasmine_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // During your opponent's next turn, all of your Steelix and Skarmory ex take -50 damage from
    // attacks from your opponent's Pokémon.
    state.add_turn_effect(
        TurnEffect::ReducedDamageForSpecificPokemon {
            amount: 50,
            pokemon_names: vec!["Steelix".to_string(), "Skarmory ex".to_string()],
            player: action.actor,
            attacker_must_be_ex: false,
        },
        1,
    );
}

fn cheren_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // During your opponent's next turn, all of your Watchog and Stoutland take -100 damage from
    // attacks from your opponent's Pokémon ex.
    state.add_turn_effect(
        TurnEffect::ReducedDamageForSpecificPokemon {
            amount: 100,
            pokemon_names: vec!["Watchog".to_string(), "Stoutland".to_string()],
            player: action.actor,
            attacker_must_be_ex: true,
        },
        1,
    );
}

fn piers_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Discard 2 random Energy from your opponent's Active Pokémon.
    let opponent = (action.actor + 1) % 2;
    let active = state.get_active(opponent);
    let mut remaining_energy = active.attached_energy.clone();
    let mut to_discard = Vec::new();

    for _ in 0..2 {
        if let Some(energy) = remaining_energy.pop() {
            // NOTE: Using last energy instead of random selection to avoid expanding the game tree.
            to_discard.push(energy);
        } else {
            break;
        }
    }

    if !to_discard.is_empty() {
        state.discard_from_active(opponent, &to_discard);
    }
}

fn diantha_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Heal 90 damage from 1 of your [P] Pokemon with >= 2 [P] Energy. If healed, discard 2 [P].
    let possible_moves = diantha_targets(state, action.actor)
        .into_iter()
        .map(|in_play_idx| SimpleAction::HealAndDiscardEnergy {
            in_play_idx,
            heal_amount: 90,
            discard_energies: vec![EnergyType::Psychic; 2],
        })
        .collect::<Vec<_>>();

    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

fn mallow_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Heal all damage from 1 of your Shiinotic or Tsareena. If you do, discard all Energy from
    // that Pokémon.
    let possible_moves = mallow_targets(state, action.actor)
        .into_iter()
        .map(|in_play_idx| {
            let pokemon = state.in_play_pokemon[action.actor][in_play_idx]
                .as_ref()
                .expect("Mallow target should be in play");
            SimpleAction::HealAndDiscardEnergy {
                in_play_idx,
                heal_amount: pokemon.get_effective_total_hp() - pokemon.get_remaining_hp(),
                discard_energies: pokemon.attached_energy.clone(),
            }
        })
        .collect::<Vec<_>>();

    if !possible_moves.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_moves));
    }
}

fn blaine_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your Ninetales, Rapidash, or Magmar do +30 damage to your opponent's Active Pokémon.
    state.add_turn_effect(
        TurnEffect::IncreasedDamageForSpecificPokemon {
            amount: 30,
            pokemon_names: vec![
                "Ninetales".to_string(),
                "Rapidash".to_string(),
                "Magmar".to_string(),
            ],
        },
        0,
    );
}

fn cynthia_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your Garchomp or Togekiss do +50 damage to your opponent's Active Pokemon.
    state.add_turn_effect(
        TurnEffect::IncreasedDamageForSpecificPokemon {
            amount: 50,
            pokemon_names: vec!["Garchomp".to_string(), "Togekiss".to_string()],
        },
        0,
    );
}

fn hau_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your Decidueye ex, Incineroar ex, or Primarina ex do +30 damage to your opponent's Active Pokémon.
    state.add_turn_effect(
        TurnEffect::IncreasedDamageForSpecificPokemon {
            amount: 30,
            pokemon_names: vec![
                "Decidueye ex".to_string(),
                "Incineroar ex".to_string(),
                "Primarina ex".to_string(),
            ],
        },
        0,
    );
}

fn brock_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Take a [F] Energy from your Energy Zone and attach it to Golem or Onix.
    attach_energy_from_zone_to_specific_pokemon(
        state,
        action.actor,
        EnergyType::Fighting,
        &["Golem", "Onix"],
    );
}

fn kiawe_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Choose 1 of your Alolan Marowak or Turtonator. Take 2 [R] Energy from your Energy Zone and attach it to that Pokémon. Your turn ends.
    let possible_targets: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, pokemon)| {
            matches!(pokemon.get_name().as_str(), "Alolan Marowak" | "Turtonator")
        })
        .map(|(in_play_idx, _)| SimpleAction::Attach {
            attachments: vec![(2, EnergyType::Fire, in_play_idx)],
            is_turn_energy: false,
        })
        .collect();
    if !possible_targets.is_empty() {
        state.end_turn_pending = true;
        state
            .move_generation_stack
            .push((action.actor, possible_targets));
    }
}

/// Generic helper to attach energy from Energy Zone (unlimited) to specific Pokemon by name
/// Used by cards like Brock, Kiawe, etc.
fn attach_energy_from_zone_to_specific_pokemon(
    state: &mut State,
    player: usize,
    energy_type: EnergyType,
    pokemon_names: &[&str],
) {
    // Enumerate all matching Pokemon in play
    let possible_targets: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(player)
        .filter(|(_, pokemon)| {
            let name = pokemon.get_name();
            pokemon_names.iter().any(|&target_name| name == target_name)
        })
        .map(|(in_play_idx, _)| SimpleAction::Attach {
            attachments: vec![(1, energy_type, in_play_idx)],
            is_turn_energy: false,
        })
        .collect();

    if !possible_targets.is_empty() {
        state.move_generation_stack.push((player, possible_targets));
    }
}

/// Attach energy to ALL Pokemon matching the specified names (not a choice)
fn attach_energy_to_all_matching_pokemon(
    state: &mut State,
    player: usize,
    energy_type: EnergyType,
    pokemon_names: &[&str],
) {
    // Collect indices first to avoid borrow checker issues
    let matching_indices: Vec<usize> = state
        .enumerate_in_play_pokemon(player)
        .filter_map(|(in_play_idx, pokemon)| {
            let name = pokemon.get_name();
            if pokemon_names.iter().any(|&target_name| name == target_name) {
                Some(in_play_idx)
            } else {
                None
            }
        })
        .collect();

    // Attach energy to all matching Pokemon
    for in_play_idx in matching_indices {
        debug!(
            "Fantina: Attaching {} Energy to Pokemon at position {}",
            energy_type, in_play_idx
        );
        state.attach_energy_from_zone(player, in_play_idx, energy_type, 1, false);
    }
}

fn fantina_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Take a [P] Energy from your Energy Zone and attach it to each of your Drifblim and Mismagius.
    attach_energy_to_all_matching_pokemon(
        state,
        action.actor,
        EnergyType::Psychic,
        &["Drifblim", "Mismagius"],
    );
}

fn red_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your Pokémon do +20 damage to your opponent's Active Pokémon ex.
    state.add_turn_effect(TurnEffect::IncreasedDamageAgainstEx { amount: 20 }, 0);
}

fn koga_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Put your Muk or Weezing in the Active Spot into your hand.
    let active_pokemon = state.in_play_pokemon[action.actor][0]
        .as_ref()
        .expect("Active Pokemon should be there if Koga is played");
    let mut cards_to_collect = active_pokemon.cards_behind.clone();
    cards_to_collect.push(active_pokemon.card.clone());
    state.hands[action.actor].extend(cards_to_collect);
    // Energy dissapears
    state.in_play_pokemon[action.actor][0] = None;
    state.refresh_double_grass_bonus_for_player(action.actor);

    // if no bench pokemon, finish game as a loss
    state.trigger_promotion_or_declare_winner(action.actor);
}

fn ilima_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Put 1 of your [C] Pokemon that has damage on it into your hand.
    let choices = ilima_targets(state, action.actor)
        .into_iter()
        .map(|in_play_idx| SimpleAction::ReturnPokemonToHand { in_play_idx })
        .collect::<Vec<_>>();

    if !choices.is_empty() {
        state.move_generation_stack.push((action.actor, choices));
    }
}

// TODO: Problem. With doing 1.0, we are basically giving bots the ability to see the cards in deck.
// TODO: In theory this should give a probability distribution over cards in deck.
fn professor_oak_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Draw 2 cards.
    for _ in 0..2 {
        state.maybe_draw_card(action.actor);
    }
}

// TODO: Actually use distribution of possibilities to capture probabilities
// of pulling the different psychic left in deck vs pushing an item to the bottom.
fn mythical_slab_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Look at the top card of your deck. If that card is a [P] Pokémon, put it into your hand.
    // If it is not a [P] Pokémon, put it on the bottom of your deck.
    if let Some(card) = state.decks[action.actor].cards.first() {
        if card.is_type(EnergyType::Psychic) {
            state.hands[action.actor].push(card.clone());
            state.decks[action.actor].cards.remove(0);
        } else {
            let card = state.decks[action.actor].cards.remove(0);
            state.decks[action.actor].cards.push(card);
        }
    } // else do nothing
}

// Here we will simplify the output possibilities, counting with the fact that value functions
// should not use the cards of the enemy as input.
fn red_card_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    // Your opponent shuffles their hand into their deck and draws 3 cards.
    let acting_player = action.actor;
    let opponent = (acting_player + 1) % 2;
    let opponent_hand = &mut state.hands[opponent];
    let opponent_deck = &mut state.decks[opponent];
    opponent_deck.cards.append(opponent_hand);
    opponent_deck.shuffle(false, rng);
    for _ in 0..3 {
        state.maybe_draw_card(opponent);
    }
}

// Give the choice to the player to attach a tool to one of their pokemon.
fn attach_tool(_: &mut StdRng, state: &mut State, action: &Action) {
    if let SimpleAction::Play { trainer_card } = &action.action {
        let tool_card = Card::Trainer(trainer_card.clone());
        let choices = enumerate_tool_choices(trainer_card, state, action.actor)
            .into_iter()
            .map(|(in_play_idx, _)| SimpleAction::AttachTool {
                in_play_idx,
                tool_card: tool_card.clone(),
            })
            .collect::<Vec<_>>();
        state.move_generation_stack.push((action.actor, choices));
    } else {
        panic!("Tool should have been played");
    }
}

/// Makes user select what Stage2-Basic pair to evolve.
fn rare_candy_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let hand = &state.hands[player];

    // Flat-map basic in play with valid stage 2 in hand pairs
    let possible_candy_evolutions: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(player)
        .filter(|(in_play_idx, _)| can_evolve_at_position(state, player, *in_play_idx))
        .flat_map(|(in_play_idx, in_play)| {
            hand.iter()
                .filter(|card| can_rare_candy_evolve(card, in_play))
                .map(move |card| SimpleAction::Evolve {
                    evolution: card.clone(),
                    in_play_idx,
                    from_deck: false, // Rare Candy uses evolution from hand
                })
        })
        .collect();

    if !possible_candy_evolutions.is_empty() {
        state
            .move_generation_stack
            .push((player, possible_candy_evolutions));
    }
}

/// Queue the decision for user to select which Pokemon from hand to swap
fn pokemon_communication_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let possible_swaps: Vec<SimpleAction> = state.hands[player]
        .iter()
        .filter(|card| matches!(card, Card::Pokemon(_)))
        .map(|card| SimpleAction::CommunicatePokemon {
            hand_pokemon: card.clone(),
        })
        .collect();

    if !possible_swaps.is_empty() {
        state.move_generation_stack.push((player, possible_swaps));
    }
}

fn dawn_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    if state.maybe_get_active(player).is_none() {
        return;
    }
    let mut possible_transfers = Vec::new();

    for (from_idx, pokemon) in state.enumerate_bench_pokemon(player) {
        for &energy in &pokemon.attached_energy {
            let move_action = SimpleAction::MoveEnergy {
                from_in_play_idx: from_idx,
                to_in_play_idx: 0,
                energy_type: energy,
                amount: 1,
            };
            if !possible_transfers.contains(&move_action) {
                possible_transfers.push(move_action);
            }
        }
    }

    if !possible_transfers.is_empty() {
        state
            .move_generation_stack
            .push((player, possible_transfers));
    }
}

fn elemental_switch_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    if state.maybe_get_active(player).is_none() {
        return;
    }
    let allowed_types = [EnergyType::Fire, EnergyType::Water, EnergyType::Lightning];
    let mut possible_transfers = Vec::new();

    for (from_idx, pokemon) in state.enumerate_bench_pokemon(player) {
        for &energy in &pokemon.attached_energy {
            if allowed_types.contains(&energy) {
                let move_action = SimpleAction::MoveEnergy {
                    from_in_play_idx: from_idx,
                    to_in_play_idx: 0,
                    energy_type: energy,
                    amount: 1,
                };
                if !possible_transfers.contains(&move_action) {
                    possible_transfers.push(move_action);
                }
            }
        }
    }

    if !possible_transfers.is_empty() {
        state
            .move_generation_stack
            .push((player, possible_transfers));
    }
}

/// Queue the decision for user to select which Supporter from opponent's hand to shuffle
fn silver_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let opponent = (player + 1) % 2;
    let possible_shuffles: Vec<SimpleAction> = state.hands[opponent]
        .iter()
        .filter(|card| card.is_support())
        .map(|card| SimpleAction::ShuffleOpponentSupporter {
            supporter_card: card.clone(),
        })
        .collect();

    if !possible_shuffles.is_empty() {
        state
            .move_generation_stack
            .push((player, possible_shuffles));
    }
}

fn professor_sada_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let ancient_slots: Vec<usize> = state
        .enumerate_in_play_pokemon(player)
        .filter(|(_, pokemon)| is_ancient_pokemon(&pokemon.get_name()))
        .map(|(idx, _)| idx)
        .collect();

    let choices: Vec<SimpleAction> =
        generate_professor_sada_assignments(&ancient_slots, &state.discard_energies[player])
            .into_iter()
            .map(|assignments| SimpleAction::SadaAttach { assignments })
            .collect();

    if !choices.is_empty() {
        state.move_generation_stack.push((player, choices));
    }
}

/// Queue the decision for user to select which Ultra Beast to attach energies to
fn lusamine_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let num_energies_to_attach = min(2, state.discard_energies[player].len());

    let possible_attachments: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(player)
        .filter(|(_, pokemon)| is_ultra_beast(&pokemon.get_name()))
        .map(|(idx, _)| SimpleAction::AttachFromDiscard {
            in_play_idx: idx,
            num_random_energies: num_energies_to_attach,
        })
        .collect();

    if !possible_attachments.is_empty() {
        state
            .move_generation_stack
            .push((player, possible_attachments));
    }
}

/// Queue the decision for user to select Electivire or Luxray to attach Lightning energy to
fn volkner_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let num_lightning_to_attach = cmp::min(
        2,
        state.discard_energies[player]
            .iter()
            .filter(|e| **e == EnergyType::Lightning)
            .count(),
    );

    let possible_attachments: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(player)
        .filter(|(_, pokemon)| matches!(pokemon.get_name().as_str(), "Electivire" | "Luxray"))
        .map(|(idx, _)| SimpleAction::AttachTypedFromDiscard {
            in_play_idx: idx,
            energy_type: EnergyType::Lightning,
            count: num_lightning_to_attach,
        })
        .collect();

    if !possible_attachments.is_empty() {
        state
            .move_generation_stack
            .push((player, possible_attachments));
    }
}

/// Silver Feather: "Attach 2 [W] Energy from your discard pile to your Active Lugia ex."
fn silver_feather_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let is_lugia_ex = state
        .maybe_get_active(player)
        .is_some_and(|active| active.get_name() == "Lugia ex");
    if !is_lugia_ex {
        return;
    }
    let available = state.discard_energies[player]
        .iter()
        .filter(|e| **e == EnergyType::Water)
        .count();
    let energies = vec![EnergyType::Water; cmp::min(2, available)];
    state.attach_energy_from_discard(player, 0, &energies);
}

fn lyra_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let possible_activations = state
        .enumerate_bench_pokemon(action.actor)
        .map(|(idx, _)| SimpleAction::Activate {
            player: action.actor,
            in_play_idx: idx,
        })
        .collect();
    state
        .move_generation_stack
        .push((action.actor, possible_activations))
}

fn skyla_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Switch your Active Stage 1 Pokémon with 1 of your Benched Pokémon.
    let possible_activations = state
        .enumerate_bench_pokemon(action.actor)
        .map(|(in_play_idx, _)| SimpleAction::Activate {
            player: action.actor,
            in_play_idx,
        })
        .collect::<Vec<_>>();
    if !possible_activations.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_activations));
    }
}

fn drayden_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, 1 of your opponent's Pokémon is chosen 1 more time for the Draco Meteor
    // attack used by your Pokémon.
    state.add_turn_effect(
        TurnEffect::ExtraRandomSpreadHits {
            amount: 1,
            attack_name: "Draco Meteor".to_string(),
        },
        0,
    );
}

/// Team Rocket's Master Plan: opponent's Active Pokémon is now Confused. Flip a coin. If tails,
/// your Active Pokémon is now also Confused.
fn team_rockets_master_plan_outcomes() -> Outcomes {
    let heads_mutation = Box::new(|_: &mut StdRng, state: &mut State, action: &Action| {
        let opponent = (action.actor + 1) % 2;
        state.apply_status_condition(opponent, 0, StatusCondition::Confused);
    });
    let tails_mutation = Box::new(|_: &mut StdRng, state: &mut State, action: &Action| {
        let opponent = (action.actor + 1) % 2;
        state.apply_status_condition(opponent, 0, StatusCondition::Confused);
        state.apply_status_condition(action.actor, 0, StatusCondition::Confused);
    });
    Outcomes::binary_coin(heads_mutation, tails_mutation)
}

fn psychic_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Choose 1 of your opponent's Benched Pokémon and move a random Energy from it to your
    // opponent's Active Pokémon.
    let opponent = (action.actor + 1) % 2;
    let choices = psychic_energy_sources(state, opponent)
        .into_iter()
        .map(|from_in_play_idx| SimpleAction::MoveRandomOpponentEnergyToActive { from_in_play_idx })
        .collect::<Vec<_>>();
    if !choices.is_empty() {
        state.move_generation_stack.push((action.actor, choices));
    }
}

fn wally_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    // Take a [C] Energy from your Energy Zone and attach it to 1 of your Stage 2 Pokémon.
    let possible_targets = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, pokemon)| get_stage(pokemon) == 2)
        .map(|(in_play_idx, _)| SimpleAction::Attach {
            attachments: vec![(1, EnergyType::Colorless, in_play_idx)],
            is_turn_energy: false,
        })
        .collect::<Vec<_>>();
    if !possible_targets.is_empty() {
        state
            .move_generation_stack
            .push((action.actor, possible_targets));
    }
}

fn eevee_bag_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let choices = vec![
        SimpleAction::ApplyEeveeBagDamageBoost,
        SimpleAction::HealAllEeveeEvolutions,
    ];
    state.move_generation_stack.push((action.actor, choices));
}

fn flame_patch_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    state.attach_energy_from_discard(action.actor, 0, &[EnergyType::Fire]);
}

fn copycat_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    // Shuffle your hand into your deck. Draw a card for each card in your opponent's hand.
    let player = action.actor;
    let opponent = (player + 1) % 2;

    // Count opponent's hand size before shuffling
    let opponent_hand_size = state.hands[opponent].len();

    debug!(
        "Copycat: Shuffling hand into deck and drawing {} cards (opponent's hand size)",
        opponent_hand_size
    );

    // Shuffle player's hand into their deck
    state.decks[player].cards.append(&mut state.hands[player]);
    state.decks[player].shuffle(false, rng);

    // Draw cards equal to opponent's hand size
    for _ in 0..opponent_hand_size {
        state.maybe_draw_card(player);
    }
}

fn iono_effect(rng: &mut StdRng, state: &mut State, action: &Action) {
    // Each player shuffles the cards in their hand into their deck, then draws that many cards.
    let player = action.actor;
    let opponent = (player + 1) % 2;

    // Count each player's hand size before shuffling
    let player_hand_size = state.hands[player].len();
    let opponent_hand_size = state.hands[opponent].len();

    debug!(
        "Iono: Player {} shuffling {} cards, opponent shuffling {} cards",
        player, player_hand_size, opponent_hand_size
    );

    // Shuffle player's hand into their deck
    state.decks[player].cards.append(&mut state.hands[player]);
    state.decks[player].shuffle(false, rng);

    // Shuffle opponent's hand into their deck
    state.decks[opponent]
        .cards
        .append(&mut state.hands[opponent]);
    state.decks[opponent].shuffle(false, rng);

    // Each player draws the same number of cards they had
    for _ in 0..player_hand_size {
        state.maybe_draw_card(player);
    }
    for _ in 0..opponent_hand_size {
        state.maybe_draw_card(opponent);
    }
}

pub fn may_effect(acting_player: usize, state: &State) -> Outcomes {
    // Put 2 random Pokémon from your deck into your hand.
    // For each Pokémon you put into your hand in this way, choose a Pokémon to shuffle from your hand into your deck.
    let deck_pokemon: Vec<Card> = state.iter_deck_pokemon(acting_player).cloned().collect();
    let num_pokemon = deck_pokemon.len();
    if num_pokemon == 0 {
        // No Pokemon in deck, just shuffle
        return Outcomes::single_fn(|rng, state, action| {
            state.decks[action.actor].shuffle(false, rng);
        });
    }

    // For drawing 2 Pokemon, we need to generate all possible pairs
    // Each outcome draws 2 different Pokemon (or fewer if not enough in deck)
    let num_to_draw = min(2, num_pokemon);
    if num_to_draw == 1 {
        // Only 1 Pokemon in deck - simple case
        let probabilities = vec![1.0];
        let mut outcomes: Mutations = vec![];
        outcomes.push(Box::new(move |_rng, state, action| {
            let pokemon = state
                .iter_deck_pokemon(action.actor)
                .next()
                .cloned()
                .expect("Pokemon should be in deck");
            state.transfer_card_from_deck_to_hand(action.actor, &pokemon);
            // Queue shuffling that Pokemon back into deck
            state.move_generation_stack.push((
                action.actor,
                vec![SimpleAction::ShufflePokemonIntoDeck {
                    hand_pokemon: vec![pokemon],
                }],
            ));
        }));
        return Outcomes::from_parts(probabilities, outcomes);
    }

    // Drawing 2 Pokemon - generate all possible unordered combinations
    let draw_combinations = generate_combinations(&deck_pokemon, num_to_draw);
    let num_outcomes = draw_combinations.len();
    let probabilities = vec![1.0 / (num_outcomes as f64); num_outcomes];
    let mut outcomes: Mutations = vec![];
    for combo in draw_combinations {
        outcomes.push(Box::new(move |_rng, state, action| {
            // Transfer each Pokemon from the combination to hand
            for pokemon in &combo {
                state.transfer_card_from_deck_to_hand(action.actor, pokemon);
            }

            // Generate all possible 2-combinations of Pokemon in hand to shuffle back
            let hand_pokemon: Vec<Card> = state.iter_hand_pokemon(action.actor).cloned().collect();
            let combinations = generate_combinations(&hand_pokemon, num_to_draw);
            let shuffle_choices: Vec<SimpleAction> = combinations
                .into_iter()
                .map(|combo| SimpleAction::ShufflePokemonIntoDeck {
                    hand_pokemon: combo,
                })
                .collect();
            state
                .move_generation_stack
                .push((action.actor, shuffle_choices));
        }));
    }

    Outcomes::from_parts(probabilities, outcomes)
}

fn lisia_effect(acting_player: usize, state: &State) -> Outcomes {
    // Put 2 random Basic Pokémon with 50 HP or less from your deck into your hand.
    card_search_outcomes_with_filter_multiple(acting_player, state, 2, |card| {
        if let Card::Pokemon(pokemon_card) = card {
            pokemon_card.stage == 0 && pokemon_card.hp <= 50
        } else {
            false
        }
    })
}

fn celestic_town_elder_effect(acting_player: usize, state: &State) -> Outcomes {
    // Put 1 random Basic Pokémon from your discard pile into your hand.
    let basic_pokemon: Vec<Card> = state.discard_piles[acting_player]
        .iter()
        .filter(|card| card.is_basic())
        .cloned()
        .collect();

    if basic_pokemon.is_empty() {
        // No basic Pokemon in discard, nothing to do
        return Outcomes::single_fn(|_, _, _| {});
    }

    // Create one outcome for each possible basic Pokemon that could be selected
    let num_outcomes = basic_pokemon.len();
    let probabilities = vec![1.0 / (num_outcomes as f64); num_outcomes];
    let mut outcomes: Mutations = vec![];

    for pokemon in basic_pokemon {
        outcomes.push(Box::new(move |_, state, action| {
            // Find and remove this specific Pokemon from discard pile
            if let Some(idx) = state.discard_piles[action.actor]
                .iter()
                .position(|card| card == &pokemon)
            {
                state.discard_piles[action.actor].remove(idx);
                state.hands[action.actor].push(pokemon.clone());
            }
        }));
    }

    Outcomes::from_parts(probabilities, outcomes)
}

/// Team Rocket's Thieving Machine: put a random Item card, except any Team Rocket's Thieving
/// Machine, from your opponent's discard pile into your hand.
fn team_rockets_thieving_machine_effect(acting_player: usize, state: &State) -> Outcomes {
    let opponent = (acting_player + 1) % 2;
    let eligible_items: Vec<Card> = state.discard_piles[opponent]
        .iter()
        .filter(|card| {
            matches!(card, Card::Trainer(t) if t.trainer_card_type == TrainerType::Item && t.name != "Team Rocket's Thieving Machine")
        })
        .cloned()
        .collect();

    if eligible_items.is_empty() {
        // No eligible Item in the opponent's discard pile, nothing to do
        return Outcomes::single_fn(|_, _, _| {});
    }

    let num_outcomes = eligible_items.len();
    let probabilities = vec![1.0 / (num_outcomes as f64); num_outcomes];
    let mut outcomes: Mutations = vec![];

    for item in eligible_items {
        outcomes.push(Box::new(move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            if let Some(idx) = state.discard_piles[opponent]
                .iter()
                .position(|card| card == &item)
            {
                state.discard_piles[opponent].remove(idx);
                state.hands[action.actor].push(item.clone());
            }
        }));
    }

    Outcomes::from_parts(probabilities, outcomes)
}

/// Team Rocket's Goo-zooka: until the end of your opponent's next turn, your opponent's Active
/// Pokémon's Retreat Cost is 1 more.
fn team_rockets_goozooka_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let opponent = (action.actor + 1) % 2;
    state
        .get_active_mut(opponent)
        .add_effect(CardEffect::IncreasedRetreatCost { amount: 1 }, 1);
}

/// Team Rocket's Boss: look at your opponent's hand and put any number of Basic Pokémon you find
/// there onto your opponent's Bench.
fn team_rockets_boss_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let player = action.actor;
    let opponent = (player + 1) % 2;
    let eligible: Vec<Card> = state.hands[opponent]
        .iter()
        .filter(|card| card.is_basic())
        .cloned()
        .collect();
    let free_bench_slots = state.in_play_pokemon[opponent]
        .iter()
        .filter(|slot| slot.is_none())
        .count();
    let max_to_bench = min(eligible.len(), free_bench_slots);

    if max_to_bench == 0 {
        return;
    }

    let choices: Vec<SimpleAction> = (0..=max_to_bench)
        .flat_map(|k| generate_combinations(&eligible, k))
        .map(|cards| SimpleAction::BenchOpponentPokemonFromHand { cards })
        .collect();
    state.move_generation_stack.push((player, choices));
}

/// Team Rocket's Researcher: flip a coin until you get tails. For each heads, put a random
/// Pokémon that has "Team Rocket" in its name from your deck into your hand.
fn team_rockets_researcher_outcomes() -> Outcomes {
    // Flip coins until tails - capped at 5 heads for practicality (mirrors Vaporeon's Hyper
    // Whirlpool). Which specific matching card is pulled for each heads is picked deterministically
    // (instead of branching over every combination) to avoid exploding the game tree; the deck is
    // reshuffled afterwards so this doesn't leak deck order.
    Outcomes::geometric_until_tails(5, move |heads| {
        Box::new(move |rng, state, action| {
            let player = action.actor;
            let mut eligible: Vec<Card> = state.decks[player]
                .cards
                .iter()
                .filter(|card| card.get_name().contains("Team Rocket"))
                .cloned()
                .collect();
            for _ in 0..heads {
                let Some(card) = eligible.pop() else {
                    break;
                };
                state.transfer_card_from_deck_to_hand(player, &card);
            }
            state.decks[player].shuffle(false, rng);
        })
    })
}

fn nemona_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your Pawmot do +80 damage to your opponent's Active Pokémon ex.
    state.add_turn_effect(
        TurnEffect::IncreasedDamageForSpecificPokemonAgainstEx {
            amount: 80,
            pokemon_names: vec!["Pawmot".to_string()],
        },
        0,
    );
}

fn clemonts_backpack_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // During this turn, attacks used by your Magneton or Heliolisk do +20 damage to your opponent's Pokémon.
    state.add_turn_effect(
        TurnEffect::IncreasedDamageForSpecificPokemonToAnyOpponentPokemon {
            amount: 20,
            pokemon_names: vec!["Magneton".to_string(), "Heliolisk".to_string()],
        },
        0,
    );
}

fn clemont_effect(acting_player: usize, state: &State) -> Outcomes {
    // Put 2 random cards from among Magneton, Heliolisk, and Clemont's Backpack from your deck into your hand.
    card_search_outcomes_with_filter_multiple(acting_player, state, 2, |card| {
        let name = card.get_name();
        name == "Magneton" || name == "Heliolisk" || name == "Clemont's Backpack"
    })
}

fn serena_effect(acting_player: usize, state: &State) -> Outcomes {
    // Put a random Mega Evolution Pokémon ex from your deck into your hand.
    // All Mega evolutions are ex by definition
    card_search_outcomes_with_filter_multiple(acting_player, state, 1, |card| card.is_mega())
}

fn sightseer_effect(acting_player: usize, state: &State) -> Outcomes {
    // Look at the top 4 cards of your deck. Put all Stage 1 Pokémon you find there into your
    // hand. Shuffle the other cards back into your deck.
    let deck_cards: Vec<Card> = state.decks[acting_player].cards.to_vec();
    let look_count = min(4, deck_cards.len());

    if look_count == 0 {
        return Outcomes::single_fn(|_, _, _| {});
    }

    let top_combinations = generate_combinations(&deck_cards, look_count);
    let num_outcomes = top_combinations.len();
    let probabilities = vec![1.0 / num_outcomes as f64; num_outcomes];
    let mut outcomes: Mutations = vec![];

    for top_cards in top_combinations {
        outcomes.push(Box::new(move |rng, state, _action| {
            for card in &top_cards {
                if matches!(card, Card::Pokemon(p) if p.stage == 1) {
                    state.transfer_card_from_deck_to_hand(acting_player, card);
                }
            }
            state.decks[acting_player].shuffle(false, rng);
        }));
    }

    Outcomes::from_parts(probabilities, outcomes)
}

fn elesa_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    // Return all Pokémon Tools attached to each Pokémon (both yours and your opponent's) to
    // their owner's hand.
    for player in 0..2 {
        for pokemon in state.in_play_pokemon[player].iter_mut().flatten() {
            state.hands[player].extend(pokemon.take_tools());
        }
    }
}

fn puppy_loving_girl_effect(acting_player: usize, state: &State) -> Outcomes {
    // Look at the top 4 cards of your deck. Put all Pokémon you find there that have the
    // Puppy Pile attack into your hand. Shuffle the other cards back into your deck.
    let deck_cards: Vec<Card> = state.decks[acting_player].cards.to_vec();
    let look_count = min(4, deck_cards.len());

    if look_count == 0 {
        return Outcomes::single_fn(|_, _, _| {});
    }

    let top_combinations = generate_combinations(&deck_cards, look_count);
    let num_outcomes = top_combinations.len();
    let probabilities = vec![1.0 / num_outcomes as f64; num_outcomes];
    let mut outcomes: Mutations = vec![];

    for top_cards in top_combinations {
        outcomes.push(Box::new(move |rng, state, _action| {
            for card in &top_cards {
                if matches!(card, Card::Pokemon(p) if p.attacks.iter().any(|a| a.title == "Puppy Pile"))
                {
                    state.transfer_card_from_deck_to_hand(acting_player, card);
                }
            }
            state.decks[acting_player].shuffle(false, rng);
        }));
    }

    Outcomes::from_parts(probabilities, outcomes)
}

fn quick_grow_extract_effect(acting_player: usize, state: &State) -> Outcomes {
    // Choose 1 of your [G] Pokémon in play. Put a random [G] Pokémon from your deck
    // that evolves from that Pokémon onto that Pokémon to evolve it.
    evolve_chosen_into_random_from_deck(
        quick_grow_extract_candidates(state, acting_player),
        EnergyType::Grass,
    )
}

fn wallace_effect(acting_player: usize, state: &State) -> Outcomes {
    // Choose 1 of your [W] Pokémon in play with a maximum HP of 50 or less. Put a random [W]
    // Pokémon from your deck that evolves from that Pokémon onto that Pokémon to evolve it.
    evolve_chosen_into_random_from_deck(wallace_candidates(state, acting_player), EnergyType::Water)
}

/// "Choose 1 of your [type] Pokémon in play. Put a random [type] Pokémon from your deck that
/// evolves from that Pokémon onto that Pokémon" (Quick-Grow Extract, Wallace). `candidates` are
/// the (in-play index, evolution card) pairs the card allows. The Pokémon is the player's choice
/// and only the evolution is random: with a single Pokémon to choose it evolves at once into a
/// random one of its evolutions; with more, the player picks it (`EvolveIntoRandomFromDeck`) and
/// the evolution is drawn then. Drawing over every pair would pick the Pokémon at random too,
/// weighted by how many evolutions of it are left in the deck.
fn evolve_chosen_into_random_from_deck(
    candidates: Vec<(usize, Card)>,
    energy: EnergyType,
) -> Outcomes {
    let mut targets: Vec<usize> = candidates
        .iter()
        .map(|(in_play_idx, _)| *in_play_idx)
        .collect();
    targets.dedup();
    match targets.as_slice() {
        [] => Outcomes::single_fn(|rng, state, action| {
            state.decks[action.actor].shuffle(false, rng);
        }),
        [_] => random_evolution_outcomes(candidates),
        _ => Outcomes::single_fn(move |_, state, action| {
            let choices = targets
                .iter()
                .map(|&in_play_idx| SimpleAction::EvolveIntoRandomFromDeck {
                    in_play_idx,
                    energy,
                })
                .collect();
            state.move_generation_stack.push((action.actor, choices));
        }),
    }
}

/// One outcome per evolution card, each as likely: the card goes from the deck onto its Pokémon,
/// then the deck is shuffled.
fn random_evolution_outcomes(candidates: Vec<(usize, Card)>) -> Outcomes {
    let probabilities = vec![1.0 / (candidates.len() as f64); candidates.len()];
    let mut outcomes: Mutations = vec![];
    for (in_play_idx, evolution_card) in candidates {
        outcomes.push(Box::new(move |rng, state, action| {
            apply_evolve(action.actor, state, &evolution_card, in_play_idx, true);
            state.decks[action.actor].shuffle(false, rng);
        }));
    }
    Outcomes::from_parts(probabilities, outcomes)
}

/// `EvolveIntoRandomFromDeck`: the chosen Pokémon evolves into a random `energy` Pokémon from the
/// deck that evolves from it (nothing left to evolve into: the deck is only shuffled).
pub(crate) fn forecast_evolve_into_random_from_deck(
    actor: usize,
    state: &State,
    in_play_idx: usize,
    energy: EnergyType,
) -> Outcomes {
    let candidates: Vec<(usize, Card)> = match state.in_play_pokemon[actor][in_play_idx].as_ref() {
        Some(target) => state.decks[actor]
            .cards
            .iter()
            .filter(|card| {
                matches!(card, Card::Pokemon(pokemon) if pokemon.is_type(energy))
                    && target.card.can_evolve_into(card)
            })
            .map(|card| (in_play_idx, card.clone()))
            .collect(),
        None => vec![],
    };
    if candidates.is_empty() {
        return Outcomes::single_fn(|rng, state, action| {
            state.decks[action.actor].shuffle(false, rng);
        });
    }
    random_evolution_outcomes(candidates)
}

fn team_rocket_grunt_outcomes() -> Outcomes {
    // Flip a coin until you get tails. For each heads, discard a random Energy from your opponent's Active Pokémon.
    Outcomes::geometric_until_tails(5, move |heads| {
        Box::new(
            move |rng: &mut StdRng, state: &mut State, action: &Action| {
                let opponent = (action.actor + 1) % 2;
                for _ in 0..heads {
                    let energy_len = state.in_play_pokemon[opponent][0]
                        .as_ref()
                        .map(|p| p.attached_energy.len())
                        .unwrap_or(0);
                    if energy_len == 0 {
                        break;
                    }
                    let random_idx = rng.gen_range(0..energy_len);
                    let energy = state.in_play_pokemon[opponent][0]
                        .as_ref()
                        .unwrap()
                        .attached_energy[random_idx];
                    state.discard_from_active(opponent, &[energy]);
                }
            },
        )
    })
}

fn lorelei_effect(_: &mut StdRng, state: &mut State, _: &Action) {
    state.add_turn_effect(
        TurnEffect::IncreasedDamageForSpecificPokemonToAnyOpponentPokemon {
            amount: 30,
            pokemon_names: vec![
                "Dewgong".to_string(),
                "Cloyster".to_string(),
                "Lapras".to_string(),
            ],
        },
        0,
    );
}

fn serenas_choice_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let mut choices = Vec::new();
    for card in state.decks[action.actor].cards.iter().take(3) {
        let choice = SimpleAction::TakeTopDeckCardAndShuffle {
            card: card.clone(),
            look_count: 3,
        };
        if !choices.contains(&choice) {
            choices.push(choice);
        }
    }
    if !choices.is_empty() {
        state.move_generation_stack.push((action.actor, choices));
    }
}

fn rika_effect(_: &mut StdRng, state: &mut State, action: &Action) {
    let choices = state
        .enumerate_in_play_pokemon(action.actor)
        .filter(|(_, p)| ["Whiscash", "Paldean Clodsire"].contains(&p.get_name().as_str()))
        .map(|(idx, _)| SimpleAction::Attach {
            attachments: vec![(2, EnergyType::Fighting, idx)],
            is_turn_energy: false,
        })
        .collect::<Vec<_>>();
    if !choices.is_empty() {
        state.move_generation_stack.push((action.actor, choices));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use rand::{rngs::StdRng, SeedableRng};

    use super::*;
    use crate::{card_ids::CardId, database::get_card_by_enum, hooks::to_playable_card};

    fn make_action() -> Action {
        Action {
            actor: 0,
            action: SimpleAction::Noop,
            is_stack: false,
        }
    }

    fn make_state_with_damaged_active() -> State {
        let mut state = State::default();
        let bulbasaur = get_card_by_enum(CardId::A1001Bulbasaur);
        let mut played = to_playable_card(&bulbasaur, false);
        played.apply_damage(30);
        state.in_play_pokemon[0][0] = Some(played);
        state
    }

    #[test]
    fn test_big_malasada_heals_10_damage() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = make_state_with_damaged_active();
        let hp_before = state.get_active(0).get_remaining_hp();

        big_malasada_effect(&mut rng, &mut state, &make_action());

        assert_eq!(state.get_active(0).get_remaining_hp(), hp_before + 10);
    }

    #[test]
    fn test_big_malasada_cures_poisoned() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = make_state_with_damaged_active();
        state.apply_status_condition(0, 0, StatusCondition::Poisoned);

        big_malasada_effect(&mut rng, &mut state, &make_action());

        assert!(!state.get_active(0).is_poisoned());
    }

    #[test]
    fn test_big_malasada_cures_paralyzed() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = make_state_with_damaged_active();
        state.apply_status_condition(0, 0, StatusCondition::Paralyzed);

        big_malasada_effect(&mut rng, &mut state, &make_action());

        assert!(!state.get_active(0).is_paralyzed());
    }

    #[test]
    fn test_big_malasada_cures_asleep() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = make_state_with_damaged_active();
        state.apply_status_condition(0, 0, StatusCondition::Asleep);

        big_malasada_effect(&mut rng, &mut state, &make_action());

        assert!(!state.get_active(0).is_asleep());
    }

    #[test]
    fn test_big_malasada_cures_burned() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = make_state_with_damaged_active();
        state.apply_status_condition(0, 0, StatusCondition::Burned);

        big_malasada_effect(&mut rng, &mut state, &make_action());

        assert!(!state.get_active(0).is_burned());
    }

    #[test]
    fn test_nasty_notice_queues_opponent_discard_choices() {
        let mut state = State::default();
        state.hands[1] = vec![
            get_card_by_enum(CardId::A1001Bulbasaur),
            get_card_by_enum(CardId::A1033Charmander),
            get_card_by_enum(CardId::A1053Squirtle),
            get_card_by_enum(CardId::A1a025Pikachu),
            get_card_by_enum(CardId::PA001Potion),
        ];

        nasty_notice_effect(&mut StdRng::seed_from_u64(0), &mut state, &make_action());

        let (actor, choices) = state
            .move_generation_stack
            .pop()
            .expect("Nasty Notice should queue discard choices");

        assert_eq!(actor, 1);
        assert_eq!(choices.len(), 5);

        let actual_discards = choices
            .into_iter()
            .map(|choice| match choice {
                SimpleAction::DiscardOwnCards { cards } => {
                    assert_eq!(cards.len(), 1);
                    cards[0].get_name()
                }
                other => panic!("Unexpected action: {other:?}"),
            })
            .collect::<BTreeSet<_>>();

        let expected_discards = ["Bulbasaur", "Charmander", "Pikachu", "Potion", "Squirtle"]
            .into_iter()
            .map(str::to_string)
            .collect::<BTreeSet<_>>();

        assert_eq!(actual_discards, expected_discards);
    }

    #[test]
    fn test_nasty_notice_does_nothing_at_four_cards() {
        let mut state = State::default();
        state.hands[1] = vec![
            get_card_by_enum(CardId::A1001Bulbasaur),
            get_card_by_enum(CardId::A1033Charmander),
            get_card_by_enum(CardId::A1053Squirtle),
            get_card_by_enum(CardId::A1a025Pikachu),
        ];

        nasty_notice_effect(&mut StdRng::seed_from_u64(0), &mut state, &make_action());

        assert!(state.move_generation_stack.is_empty());
    }

    #[test]
    fn test_big_malasada_cures_confused() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = make_state_with_damaged_active();
        state.apply_status_condition(0, 0, StatusCondition::Confused);

        big_malasada_effect(&mut rng, &mut state, &make_action());

        assert!(!state.get_active(0).is_confused());
    }

    #[test]
    fn test_maintenance_effect_creates_two_card_shuffle_choices() {
        let mut state = State::default();
        state.hands[0] = vec![
            get_card_by_enum(CardId::PA005PokeBall),
            get_card_by_enum(CardId::PA006RedCard),
            get_card_by_enum(CardId::PA007ProfessorsResearch),
        ];

        maintenance_effect(&mut StdRng::seed_from_u64(0), &mut state, &make_action());

        let (_, choices) = state
            .move_generation_stack
            .last()
            .expect("Maintenance should push choices onto the stack");
        assert_eq!(choices.len(), 3);
        assert!(choices.iter().all(|choice| matches!(
            choice,
            SimpleAction::ShuffleOwnCardsIntoDeck { cards } if cards.len() == 2
        )));
    }
}
