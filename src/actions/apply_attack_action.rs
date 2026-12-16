use std::{
    collections::{BTreeMap, HashSet},
    iter, mem,
};

use log::trace;
use rand::{rngs::StdRng, Rng};

use crate::{
    actions::{
        abilities::AbilityMechanic,
        apply_action_helpers::{
            coin_flip_damage_reduction, handle_knockouts,
            shuffle_in_play_pokemon_and_attachments_into_deck,
        },
        apply_evolve,
        attack_helpers::{
            active_energy_to_bench_choices, collect_in_play_indices_by_type,
            energy_any_way_choices, energy_blender_choices, generate_distributions,
            total_attached_energy,
        },
        attacks::{BenchSide, CopyAttackSource, Mechanic, RevealCriterion},
        effect_mechanic_map::EFFECT_MECHANIC_MAP,
        Action,
    },
    card_ids::CardId,
    combinatorics::generate_combinations,
    effects::{CardEffect, TurnEffect},
    hooks::{
        attack_effect_ignores_opponent_active_effects, can_evolve_into, contains_energy,
        get_effective_attack_cost, get_extra_random_spread_hits, get_retreat_cost, get_stage,
        to_playable_card,
    },
    models::{Attack, Card, EnergyType, PlayedCard, StatusCondition, TrainerType, BASIC_STAGE},
    tools::has_tool,
    State,
};

use super::{
    attack_outcome::{AttackOutcome, AttackOutcomes, DamageTarget, KnockoutCoinEffect},
    mutations::{
        active_damage_doutcome, active_damage_effect_doutcome, active_damage_effect_outcome,
        active_damage_outcome, build_status_effect, damage_effect_doutcome,
    },
    outcomes::{CoinSeq, Outcomes},
    shared_mutations::{
        pokemon_search_outcomes, pokemon_search_outcomes_by_type, search_and_bench_basic,
        search_and_bench_by_name, search_and_bench_multiple_by_names,
        search_to_hand_by_evolves_from, supporter_search_outcomes,
    },
    SimpleAction,
};

use std::cell::Cell;
use std::rc::Rc;

// This is a reducer of all actions relating to attacks.
//
// `is_sub_attack` is true when this attack is being resolved as a sub-action off the
// move-generation stack (e.g. the attack chosen by Mew ex's Genome Hacking). Such attacks must
// not re-roll confusion/block coin flips, since those were already resolved when the originating
// attack was used. Primary attacks (the active's own attacks, or attacks granted by Celebi's
// Time Recall) go through the common modifiers.
pub(crate) fn forecast_attack(
    acting_player: usize,
    state: &State,
    attack: &Attack,
    is_sub_attack: bool,
) -> Outcomes {
    trace!("Forecasting attack: {attack:?} (is_sub_attack={is_sub_attack})");

    let base_outcomes = forecast_attack_inner(state, attack);

    if is_sub_attack {
        apply_copied_attack_modifiers(acting_player, state, attack, base_outcomes).into_outcomes()
    } else {
        apply_attack_common_modifiers(acting_player, state, attack, base_outcomes).into_outcomes()
    }
}

fn apply_attack_common_modifiers(
    acting_player: usize,
    state: &State,
    attack: &Attack,
    base_outcomes: AttackOutcomes,
) -> AttackOutcomes {
    let active = state.get_active(acting_player);
    let has_block_effect = active
        .get_active_effects()
        .iter()
        .any(|effect| matches!(effect, CardEffect::CoinFlipToBlockAttack));

    let mut outcomes = base_outcomes;

    // Handle confusion: 50% chance the attack fails (coin flip)
    if active.is_confused() {
        outcomes = apply_confusion_coin_flip(outcomes);
    }

    // Handle CoinFlipToBlockAttack: 50% chance attack is blocked
    if has_block_effect {
        outcomes = apply_block_attack_coin_flip(outcomes);
    }

    outcomes = apply_defender_damage_prevention_if_needed(acting_player, state, attack, outcomes);
    outcomes = apply_defender_guts_if_needed(acting_player, state, attack, outcomes);
    apply_defender_knockout_coin_flips(acting_player, state, attack, outcomes)
}

fn apply_copied_attack_modifiers(
    acting_player: usize,
    state: &State,
    attack: &Attack,
    base_outcomes: AttackOutcomes,
) -> AttackOutcomes {
    let outcomes =
        apply_defender_damage_prevention_if_needed(acting_player, state, attack, base_outcomes);
    let outcomes = apply_defender_guts_if_needed(acting_player, state, attack, outcomes);
    apply_defender_knockout_coin_flips(acting_player, state, attack, outcomes)
}

fn apply_defender_damage_prevention_if_needed(
    acting_player: usize,
    state: &State,
    attack: &Attack,
    outcomes: AttackOutcomes,
) -> AttackOutcomes {
    // Attacks like Sawk's Brick Break ignore any effect on the opponent's Active Pokémon, so the
    // Active never gets a Carefree-Steps prevention flip (it only ever damages the Active).
    let ignores_active_effects =
        attack_effect_ignores_opponent_active_effects(attack.effect.as_deref());

    // Collect every opponent in-play Pokémon (Active and Benched) presenting the
    // CoinFlipToPreventIncomingDamage effect (e.g. Meowth's Carefree Steps) or the
    // CoinFlipToReduceIncomingDamage effect (e.g. Hisuian Goodra's Securely Sheltered), paired
    // with the heads-flip damage reduction (u32::MAX = full prevention). It applies independently
    // to each such Pokémon, and the split only adds a coin flip for the ones that actually take
    // damage.
    let opponent = (acting_player + 1) % 2;
    let reductions: Vec<(usize, u32)> = state
        .enumerate_in_play_pokemon(opponent)
        .filter(|(idx, _)| !(ignores_active_effects && *idx == 0))
        .filter_map(|(idx, pokemon)| {
            coin_flip_damage_reduction(pokemon).map(|reduction| (idx, reduction))
        })
        .collect();

    if reductions.is_empty() {
        return outcomes;
    }
    outcomes.split_with_damage_prevention(&reductions)
}

/// Apply the defender's Guts ability (e.g. Ursaluna): each opponent in-play Pokémon with the
/// ability flips a coin when this attack's damage would knock it out; on heads it survives
/// with its remaining HP set to 10.
fn apply_defender_guts_if_needed(
    acting_player: usize,
    state: &State,
    attack: &Attack,
    outcomes: AttackOutcomes,
) -> AttackOutcomes {
    let opponent = (acting_player + 1) % 2;
    let any_guts = state
        .enumerate_in_play_pokemon(opponent)
        .any(|(_, pokemon)| {
            pokemon
                .ability_mechanic()
                .map(|m| matches!(m, AbilityMechanic::CoinFlipToSurviveKnockOut))
                .unwrap_or(false)
        });

    if !any_guts {
        return outcomes;
    }
    outcomes.split_with_guts_survival(
        state,
        acting_player,
        Some(&attack.title),
        attack.effect.as_deref(),
    )
}

/// Defender abilities that flip a coin when this attack would Knock the defender Out:
/// Galarian Cursola's Perish Body (heads knocks out the Attacking Pokémon) and Dusknoir's Fade
/// into Darkness / Glimmora's Shattering Crystal (heads denies the opponent the points).
///
/// Perish Body is restricted to the Active Spot by its card text; the points-denial abilities
/// have no positional restriction, so every in-play slot is eligible.
fn apply_defender_knockout_coin_flips(
    acting_player: usize,
    state: &State,
    attack: &Attack,
    outcomes: AttackOutcomes,
) -> AttackOutcomes {
    let opponent = (acting_player + 1) % 2;
    let mut perish_body_indices: Vec<usize> = Vec::new();
    let mut deny_points_indices: Vec<usize> = Vec::new();
    for (idx, pokemon) in state.enumerate_in_play_pokemon(opponent) {
        match pokemon.ability_mechanic() {
            Some(AbilityMechanic::CoinFlipKnockOutAttackerOnKnockout) if idx == 0 => {
                perish_body_indices.push(idx)
            }
            Some(AbilityMechanic::CoinFlipDenyPointsOnKnockout) => deny_points_indices.push(idx),
            _ => {}
        }
    }

    let mut outcomes = outcomes;
    if !perish_body_indices.is_empty() {
        outcomes = outcomes.split_with_knockout_coin_flip(
            state,
            acting_player,
            Some(&attack.title),
            attack.effect.as_deref(),
            &perish_body_indices,
            KnockoutCoinEffect::KnockOutAttacker,
        );
    }
    if !deny_points_indices.is_empty() {
        outcomes = outcomes.split_with_knockout_coin_flip(
            state,
            acting_player,
            Some(&attack.title),
            attack.effect.as_deref(),
            &deny_points_indices,
            KnockoutCoinEffect::DenyPoints,
        );
    }
    outcomes
}

fn forecast_attack_inner(state: &State, attack: &Attack) -> AttackOutcomes {
    let Some(effect_text) = &attack.effect else {
        return active_damage_doutcome(attack.fixed_damage);
    };
    let mechanic = EFFECT_MECHANIC_MAP.get(&effect_text[..]);
    let Some(mechanic) = mechanic else {
        panic!(
            "No implementation found for attack effect: {:?} on attack {:?}",
            effect_text, attack
        );
    };
    forecast_effect_attack_by_mechanic(state, attack, mechanic)
}

/// Applies confusion coin flip: 50% chance the attack fails (does nothing)
fn apply_confusion_coin_flip(base_outcomes: AttackOutcomes) -> AttackOutcomes {
    base_outcomes.prepend_nullifying_coin_gate()
}

/// Applies CoinFlipToBlockAttack effect: 50% chance the attack is blocked (tails)
fn apply_block_attack_coin_flip(base_outcomes: AttackOutcomes) -> AttackOutcomes {
    base_outcomes.prepend_nullifying_coin_gate()
}

// Handles attacks that have effects.
fn forecast_effect_attack_by_mechanic(
    state: &State,
    attack: &Attack,
    mechanic: &Mechanic,
) -> AttackOutcomes {
    match mechanic {
        Mechanic::CelebiExPowerfulBloom => celebi_powerful_bloom(state),
        Mechanic::CoinFlipPerSpecificEnergyType {
            energy_type,
            include_fixed_damage,
            damage_per_heads,
        } => coin_flip_per_specific_energy_type(
            state,
            attack.fixed_damage,
            *energy_type,
            *include_fixed_damage,
            *damage_per_heads,
        ),
        Mechanic::SelfHeal { amount } => self_heal_attack(*amount, attack),
        Mechanic::SelfHealAndCardEffect {
            heal_amount,
            opponent,
            effect,
            duration,
        } => self_heal_and_card_effect_attack(
            attack.fixed_damage,
            *heal_amount,
            *opponent,
            effect.clone(),
            *duration,
        ),
        Mechanic::HealOneYourPokemon { amount } => heal_one_your_pokemon_attack(*amount),
        Mechanic::HealOneYourBenchedPokemon { amount } => {
            heal_one_your_benched_pokemon_attack(*amount)
        }
        Mechanic::HealAllYourPokemon {
            amount,
            energy_type,
        } => heal_all_your_pokemon_attack(attack.fixed_damage, *amount, *energy_type),
        Mechanic::HealAllBenchedPokemon { amount, only_basic } => {
            heal_all_benched_pokemon_attack(attack.fixed_damage, *amount, *only_basic)
        }
        Mechanic::CoinFlipSelfHeal { amount } => {
            coin_flip_self_heal_attack(attack.fixed_damage, *amount)
        }
        Mechanic::SelfChargeActive { energies } => {
            self_charge_active_from_energies(attack.fixed_damage, energies.clone())
        }
        Mechanic::CoinFlipSelfChargeActive { energies } => {
            coin_flip_self_charge_active(attack.fixed_damage, energies.clone())
        }
        Mechanic::ChargeYourTypeAnyWay { energy_type, count } => {
            charge_energy_any_way_to_type(attack.fixed_damage, *energy_type, *count)
        }
        Mechanic::AttachEnergyFromZoneToTwoBenched { energy_type } => {
            attach_energy_to_two_benched(*energy_type)
        }
        Mechanic::PalkiaExDimensionalStorm => palkia_dimensional_storm(state),
        Mechanic::MegaKangaskhanExDoublePunchingFamily => {
            mega_kangaskhan_ex_double_punching_family(attack)
        }
        Mechanic::MoltresExInfernoDance => {
            coin_flips_attach_energy_to_typed_bench(3, EnergyType::Fire)
        }
        Mechanic::CoinFlipsAttachEnergyToTypedBench {
            num_coins,
            energy_type,
        } => coin_flips_attach_energy_to_typed_bench(*num_coins, *energy_type),
        Mechanic::CoinFlipsAttachEnergyToSelf {
            num_coins,
            energy_type,
        } => coin_flips_attach_energy_to_self(*num_coins, *energy_type),
        Mechanic::MagikarpWaterfallEvolution => waterfall_evolution(state),
        Mechanic::MoveAllEnergyTypeToBench { energy_type } => {
            move_all_energy_type_to_bench(state, attack, *energy_type)
        }
        Mechanic::MoveFixedEnergyTypeToBench {
            energy_type,
            amount,
        } => move_fixed_energy_type_to_bench(state, attack, *energy_type, *amount),
        Mechanic::ChargeBench {
            energies,
            target_benched_type,
        } => energy_bench_attack(energies.clone(), *target_benched_type, state, attack),
        Mechanic::AttachEnergiesAnyWayToBenchedBasic { energies } => {
            attach_energies_any_way_to_benched_basic(attack.fixed_damage, energies.clone())
        }
        Mechanic::VaporeonHyperWhirlpool => vaporeon_hyper_whirlpool(state, attack.fixed_damage),
        Mechanic::SearchToHandByEnergy { energy_type } => AttackOutcomes::from_effect_outcomes(
            pokemon_search_outcomes_by_type(state, false, *energy_type),
        ),
        Mechanic::SearchRandomPokemonToHand => AttackOutcomes::from_effect_outcomes(
            pokemon_search_outcomes(state.current_player, state, false),
        ),
        Mechanic::SearchToHandByEvolvesFrom { name } => AttackOutcomes::from_effect_outcomes(
            search_to_hand_by_evolves_from(state, name.clone()),
        ),
        Mechanic::SearchToHandSupporterCard => AttackOutcomes::from_effect_outcomes(
            supporter_search_outcomes(state.current_player, state),
        ),
        Mechanic::SearchToBenchByName { name } => {
            AttackOutcomes::from_effect_outcomes(search_and_bench_by_name(state, name.clone()))
        }
        Mechanic::SearchToBenchByNames { names, count } => AttackOutcomes::from_effect_outcomes(
            search_and_bench_multiple_by_names(state, names.clone(), *count),
        ),
        Mechanic::SearchToBenchBasic => {
            AttackOutcomes::from_effect_outcomes(search_and_bench_basic(state))
        }
        Mechanic::InflictStatusConditions {
            conditions,
            target_opponent,
        } => {
            if *target_opponent {
                damage_multiple_status_attack(conditions.clone(), attack)
            } else {
                damage_and_self_multiple_status_attack(attack.fixed_damage, conditions.clone())
            }
        }
        Mechanic::InflictStatusConditionsOnBothActive { conditions } => {
            damage_and_both_active_multiple_status_attack(attack.fixed_damage, conditions.clone())
        }
        Mechanic::ChanceStatusAttack { condition } => {
            damage_chance_status_attack(attack.fixed_damage, *condition)
        }
        Mechanic::CoinFlipNoDamageOrStatusAttack { status } => {
            coin_flip_no_damage_or_status_attack(attack.fixed_damage, *status)
        }
        Mechanic::CoinFlipStatusOutcome {
            heads_status,
            tails_status,
        } => coin_flip_status_outcome_attack(attack.fixed_damage, *heads_status, *tails_status),
        Mechanic::ChanceMultipleStatusAttack { conditions } => {
            damage_chance_multiple_status_attack(attack.fixed_damage, conditions.clone())
        }
        Mechanic::CoinFlipStatusSelfOrOpponent { status } => {
            coin_flip_status_self_or_opponent_attack(attack.fixed_damage, *status)
        }
        Mechanic::ChooseStatusToInflict { options } => {
            damage_and_choose_status_attack(attack.fixed_damage, options.clone())
        }
        Mechanic::DamageAllOpponentPokemon { damage } => {
            damage_all_opponent_pokemon(state, *damage)
        }
        Mechanic::DiscardEnergyFromOpponentActive => {
            damage_and_discard_energy(attack.fixed_damage, 1)
        }
        Mechanic::DiscardOpponentActiveEnergyOfType { energy_type } => {
            damage_and_discard_opponent_active_energy_of_type(attack.fixed_damage, *energy_type)
        }
        Mechanic::DiscardRandomEnergyBothActive => {
            discard_random_energy_both_active(attack.fixed_damage)
        }
        Mechanic::CoinFlipDiscardEnergyFromOpponentActive => mawile_crunch(),
        Mechanic::CoinFlipsDiscardEnergyFromOpponentActiveOrNothing { num_coins } => {
            coin_flips_discard_energy_or_nothing(attack.fixed_damage, *num_coins)
        }
        Mechanic::CoinFlipsDiscardEnergyFromOpponentActive { num_coins } => {
            coin_flips_discard_energy_from_opponent_active(attack.fixed_damage, *num_coins)
        }
        Mechanic::DamageAndOpponentCantGetPointsNextTurn => {
            damage_and_opponent_cant_get_points_next_turn(attack.fixed_damage)
        }
        Mechanic::DiscardOpponentActiveToolsBeforeDamage => {
            discard_opponent_active_tools_before_damage(attack.fixed_damage)
        }
        Mechanic::ExtraDamageIfEx { extra_damage } => {
            extra_damage_if_opponent_is_ex(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfDefenderType {
            energy_type,
            extra_damage,
        } => extra_damage_if_defender_type(state, attack.fixed_damage, *energy_type, *extra_damage),
        Mechanic::ExtraDamageIfOpponentHasSpecialCondition { extra_damage } => unseen_claw_attack(
            state.current_player,
            state,
            *extra_damage,
            attack.fixed_damage,
        ),
        Mechanic::ExtraDamageIfSupportPlayedThisTurn { extra_damage } => {
            brave_buddies_attack(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::SelfDamage { amount } => self_damage_attack(attack.fixed_damage, *amount),
        Mechanic::CoinFlipExtraDamage { extra_damage } => {
            coinflip_extra_damage_attack(attack.fixed_damage, *extra_damage)
        }
        Mechanic::CoinFlipExtraDamageOrSelfDamage {
            extra_damage,
            self_damage,
        } => extra_or_self_damage_attack(attack.fixed_damage, *extra_damage, *self_damage),
        Mechanic::CoinFlipDamageOrHealOpponent { damage, heal } => {
            coin_flip_damage_or_heal_opponent_attack(*damage, *heal)
        }
        Mechanic::CoinFlipSelfDamage { self_damage } => {
            coinflip_self_damage_attack(attack.fixed_damage, *self_damage)
        }
        Mechanic::CoinFlipSelfDiscardRandomEnergy { count } => {
            coin_flip_self_discard_random_energy(attack.fixed_damage, *count)
        }
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage,
            damage_per_head,
            num_coins,
        } => damage_for_each_heads_attack(
            *include_fixed_damage,
            *damage_per_head,
            *num_coins,
            attack,
            state,
        ),
        Mechanic::ExtraDamageForEachHeadsSelfStatus {
            num_coins,
            damage_per_head,
            status,
        } => damage_for_each_heads_self_status_attack(*num_coins, *damage_per_head, *status),
        Mechanic::ExtraDamageForEachHeadsWithToolBoost {
            num_coins,
            damage_per_head,
            boosted_num_coins,
            tool,
        } => damage_for_each_heads_with_tool_boost_attack(
            state,
            *num_coins,
            *damage_per_head,
            *boosted_num_coins,
            *tool,
        ),
        Mechanic::CoinFlipPerPokemonInPlay { damage_per_head } => {
            coin_flip_per_pokemon_in_play_attack(state, *damage_per_head)
        }
        Mechanic::DiscardSelfEnergyPerHeadsExtraDamage {
            num_coins,
            energy_type,
            damage_per_discarded_energy,
        } => discard_self_energy_per_heads_extra_damage_attack(
            state,
            attack.fixed_damage,
            *num_coins,
            *energy_type,
            *damage_per_discarded_energy,
        ),
        Mechanic::CoinFlipNoEffect => coinflip_no_effect(attack.fixed_damage),
        Mechanic::SelfDiscardEnergy { energies } => {
            self_energy_discard_attack(attack.fixed_damage, energies.clone())
        }
        Mechanic::SelfDiscardEnergyAndInflictStatus {
            energies,
            conditions,
        } => self_discard_energy_and_inflict_status(
            attack.fixed_damage,
            energies.clone(),
            conditions.clone(),
        ),
        Mechanic::SelfDiscardEnergyAndCardEffect {
            energies,
            effect,
            duration,
        } => self_discard_energy_and_card_effect(
            attack.fixed_damage,
            energies.clone(),
            effect.clone(),
            *duration,
        ),
        Mechanic::SelfDiscardRandomEnergyAndCardEffect {
            count,
            effect,
            duration,
        } => self_discard_random_energy_and_card_effect(
            attack.fixed_damage,
            *count,
            effect.clone(),
            *duration,
        ),
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy,
            extra_damage,
        } => extra_energy_attack(state, attack, required_extra_energy.clone(), *extra_damage),
        Mechanic::ExtraDamageIfDifferentEnergyTypesAttached {
            minimum_types,
            extra_damage,
        } => extra_damage_if_different_energy_types_attack(
            state,
            attack.fixed_damage,
            *minimum_types,
            *extra_damage,
        ),
        Mechanic::ExtraDamageIfTypeEnergyInPlay {
            energy_type,
            minimum_count,
            extra_damage,
        } => extra_damage_if_type_energy_in_play_attack(
            state,
            attack.fixed_damage,
            *energy_type,
            *minimum_count,
            *extra_damage,
        ),
        Mechanic::ExtraDamageIfStadiumInPlay { extra_damage } => {
            extra_damage_if_stadium_in_play(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfBothHeads { extra_damage } => {
            both_heads_bonus_damage_attack(attack.fixed_damage, *extra_damage)
        }
        Mechanic::DirectDamage { damage, bench_only } => direct_damage(*damage, *bench_only),
        Mechanic::DirectDamageAndSelfCardEffect {
            damage,
            bench_only,
            effect,
            duration,
        } => direct_damage_and_self_card_effect(*damage, *bench_only, effect.clone(), *duration),
        Mechanic::DamageAndTurnEffect { effect, duration } => {
            damage_and_turn_effect_attack(attack.fixed_damage, effect.clone(), *duration)
        }
        Mechanic::DamageAndCardEffect {
            opponent,
            effect,
            duration,
            coin_flip,
        } => damage_and_card_effect_attack(
            attack.fixed_damage,
            *opponent,
            effect.clone(),
            *duration,
            *coin_flip,
        ),
        Mechanic::CoinFlipNoDamageOrDamageAndCardEffect {
            opponent,
            effect,
            duration,
        } => coin_flip_no_damage_or_damage_and_card_effect_attack(
            attack.fixed_damage,
            *opponent,
            effect.clone(),
            *duration,
        ),
        Mechanic::DrawCard { amount } => draw_and_damage_outcome(attack.fixed_damage, *amount),
        Mechanic::DrawPerPokemonWithName { name } => {
            draw_per_pokemon_with_name_attack(state, attack.fixed_damage, name)
        }
        Mechanic::CoinFlipSetOpponentHpTo { hp } => coin_flip_set_opponent_hp(*hp),
        Mechanic::SelfDiscardAllEnergy => damage_and_discard_all_energy(attack.fixed_damage),
        Mechanic::SelfDiscardAllEnergyAndKnockOutOpponentActive => {
            self_discard_all_energy_and_knock_out_opponent_active()
        }
        Mechanic::SelfDiscardAllTypeEnergy { energy_type } => {
            discard_all_energy_of_type_attack(attack.fixed_damage, *energy_type)
        }
        Mechanic::SelfDiscardAllTypesEnergyDamagePerDiscarded {
            energy_types,
            damage_per_energy,
        } => discard_all_energy_of_types_damage_per_discarded_attack(
            state,
            energy_types.clone(),
            *damage_per_energy,
        ),
        Mechanic::SelfDiscardAllTypeEnergyAndDamageAnyOpponentPokemon {
            energy_type,
            damage,
        } => discard_all_energy_of_type_then_damage_any_opponent_pokemon(*energy_type, *damage),
        Mechanic::SelfDiscardRandomEnergy { count } => {
            damage_and_discard_random_energy(attack.fixed_damage, *count)
        }
        Mechanic::AlsoBenchDamage {
            opponent,
            damage,
            must_have_energy,
        } => also_bench_damage(
            state,
            *opponent,
            attack.fixed_damage,
            *damage,
            *must_have_energy,
        ),
        Mechanic::SelfDiscardRandomEnergyAndBenchDamage {
            count,
            opponent,
            bench_damage,
        } => self_discard_random_energy_and_bench_damage(
            state,
            attack.fixed_damage,
            *count,
            *opponent,
            *bench_damage,
        ),
        Mechanic::AlsoChoiceBenchDamage { opponent, damage } => {
            also_choice_bench_damage(state, *opponent, attack.fixed_damage, *damage)
        }
        Mechanic::AlsoBenchDamageIfDamaged { opponent, damage } => {
            also_bench_damage_if_damaged(state, *opponent, attack.fixed_damage, *damage)
        }
        Mechanic::AlsoChoiceBenchDamageIfDamaged { opponent, damage } => {
            also_choice_bench_damage_if_damaged(state, *opponent, attack.fixed_damage, *damage)
        }
        Mechanic::ExtraDamageIfHurt {
            extra_damage,
            opponent,
        } => extra_damage_if_hurt(state, attack.fixed_damage, *extra_damage, *opponent),
        Mechanic::ExtraDamageIfUndamaged { extra_damage } => {
            extra_damage_if_undamaged(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ReducedDamageIfSelfDamaged { reduction } => {
            reduced_damage_if_self_damaged(state, attack.fixed_damage, *reduction)
        }
        Mechanic::OptionalDiscardBenchedBasicForExtraDamage {
            energy_type,
            extra_damage,
        } => optional_discard_benched_basic_for_extra_damage(
            state,
            attack.fixed_damage,
            *energy_type,
            *extra_damage,
        ),
        Mechanic::ExtraDamageIfStage2OnBench { extra_damage } => {
            extra_damage_if_stage2_on_bench(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfPokemonOnBench {
            pokemon_name,
            extra_damage,
        } => extra_damage_if_pokemon_on_bench(
            state,
            attack.fixed_damage,
            pokemon_name,
            *extra_damage,
        ),
        Mechanic::ExtraDamageIfAnyBenchedDamaged { extra_damage } => {
            extra_damage_if_any_benched_damaged(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamagePerPokemonWithNameOnBench {
            pokemon_name,
            damage_per,
        } => extra_damage_per_pokemon_with_name_on_bench(
            state,
            attack.fixed_damage,
            pokemon_name,
            *damage_per,
        ),
        Mechanic::DamageEqualToSelfDamage => damage_equal_to_self_damage(state),
        Mechanic::ExtraDamageEqualToSelfDamage => {
            extra_damage_equal_to_self_damage(state, attack.fixed_damage)
        }
        Mechanic::BenchCountDamage {
            include_fixed_damage,
            damage_per,
            energy_type,
            bench_side,
        } => bench_count_damage_attack(
            state,
            attack.fixed_damage,
            *include_fixed_damage,
            *damage_per,
            *energy_type,
            bench_side,
        ),
        Mechanic::EvolutionBenchCountDamage {
            include_fixed_damage,
            damage_per,
        } => evolution_bench_count_damage_attack(
            state,
            attack.fixed_damage,
            *include_fixed_damage,
            *damage_per,
        ),
        Mechanic::ExtraDamagePerEnergy {
            opponent,
            damage_per_energy,
            include_fixed_damage,
        } => extra_damage_per_energy(
            state,
            if *include_fixed_damage {
                attack.fixed_damage
            } else {
                0
            },
            *opponent,
            *damage_per_energy,
        ),
        Mechanic::ExtraDamagePerEnergyType { damage_per_type } => {
            extra_damage_per_energy_type(state, attack.fixed_damage, *damage_per_type)
        }
        Mechanic::ExtraDamagePerRetreatCost { damage_per_energy } => {
            extra_damage_per_retreat_cost(state, attack.fixed_damage, *damage_per_energy)
        }
        Mechanic::DamagePerEnergyAll {
            include_fixed_damage,
            opponent,
            damage_per_energy,
        } => damage_per_energy_all(
            state,
            if *include_fixed_damage {
                attack.fixed_damage
            } else {
                0
            },
            *opponent,
            *damage_per_energy,
        ),
        Mechanic::DamageToAnyOpponentPerTargetEnergy { damage_per_energy } => {
            damage_to_any_opponent_per_target_energy(*damage_per_energy)
        }
        Mechanic::DiscardHandCards { count } => {
            discard_hand_cards_required_attack(state, attack.fixed_damage, *count)
        }
        Mechanic::ExtraDamagePerSpecificEnergy {
            energy_type,
            damage_per_energy,
        } => extra_damage_per_specific_energy(
            state,
            attack.fixed_damage,
            *energy_type,
            *damage_per_energy,
        ),
        Mechanic::DamagePerSpecificEnergy {
            energy_type,
            damage_per_energy,
        } => extra_damage_per_specific_energy(state, 0, *energy_type, *damage_per_energy),
        Mechanic::ExtraDamagePerSpecificEnergyAllYours {
            energy_type,
            damage_per_energy,
        } => extra_damage_per_specific_energy_all_yours(
            state,
            attack.fixed_damage,
            *energy_type,
            *damage_per_energy,
        ),
        Mechanic::ExtraDamageIfToolAttached { extra_damage } => {
            extra_damage_if_tool_attached(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::DamagePerOwnToolAttached { damage_per } => {
            damage_per_own_tool_attached(state, *damage_per)
        }
        Mechanic::DiscardRandomGlobalEnergy { count } => {
            discard_random_global_energy_attack(attack.fixed_damage, *count, state)
        }
        Mechanic::RandomizeOpponentNextEnergy => {
            randomize_opponent_next_energy_attack(attack.fixed_damage)
        }
        Mechanic::RandomDamageToOpponentPokemonPerSelfEnergy {
            energy_type,
            damage_per_hit,
        } => {
            random_damage_to_opponent_pokemon_per_self_energy(state, *energy_type, *damage_per_hit)
        }
        Mechanic::RandomSpreadDamage {
            times,
            damage_per_hit,
            include_own_bench,
        } => random_spread_damage(
            state,
            *times + get_extra_random_spread_hits(state, &attack.title),
            *damage_per_hit,
            *include_own_bench,
        ),
        Mechanic::ExtraDamageIfKnockedOutLastTurn {
            energy_type,
            extra_damage,
            status,
        } => extra_damage_if_knocked_out_last_turn_attack(
            state,
            attack.fixed_damage,
            *energy_type,
            *extra_damage,
            *status,
        ),
        Mechanic::ExtraDamageIfAttackUsedDuringOwnLastTurn {
            attack_name,
            extra_damage,
        } => extra_damage_if_attack_used_during_own_last_turn(
            state,
            attack.fixed_damage,
            attack_name,
            *extra_damage,
        ),
        Mechanic::DamagePerAttackUsedThisGame {
            attack_name,
            damage_per_use,
        } => damage_per_attack_used_this_game(state, attack_name, *damage_per_use),
        Mechanic::DamagePerOwnHandCard { damage_per_card } => {
            damage_per_own_hand_card(state, *damage_per_card)
        }
        Mechanic::ExtraDamageIfMovedFromBench { extra_damage } => {
            extra_damage_if_moved_from_bench_attack(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::DamageAndStatusIfMovedFromBench { condition } => {
            damage_and_status_if_moved_from_bench_attack(state, attack.fixed_damage, *condition)
        }
        Mechanic::ExtraDamageIfEvolvedThisTurn { extra_damage } => {
            extra_damage_if_evolved_this_turn_attack(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfEvolvedFromThisTurn {
            pokemon_name,
            extra_damage,
        } => extra_damage_if_evolved_from_this_turn_attack(
            state,
            attack.fixed_damage,
            pokemon_name,
            *extra_damage,
        ),
        Mechanic::RecoilIfKo { self_damage } => {
            recoil_if_ko_attack(attack.fixed_damage, *self_damage)
        }
        Mechanic::ShuffleOpponentActiveIntoDeck => shuffle_opponent_active_into_deck(),
        Mechanic::KnockBackOpponentActive => knock_back_attack(attack.fixed_damage),
        Mechanic::FlipUntilTailsDamage { damage_per_heads } => {
            flip_until_tails_attack(*damage_per_heads)
        }
        Mechanic::FlipUntilTailsBonusDamage { damage_per_heads } => {
            flip_until_tails_bonus_attack(attack.fixed_damage, *damage_per_heads)
        }
        Mechanic::DirectDamageIfDamaged { damage } => direct_damage_if_damaged(*damage),
        Mechanic::AttachEnergyToBenchedBasic { energy_type } => {
            attach_energy_to_benched_basic(state.current_player, *energy_type)
        }
        Mechanic::DamageAndDiscardOpponentDeck { discard_count } => {
            damage_and_discard_opponent_deck(attack.fixed_damage, *discard_count)
        }
        Mechanic::FlipUntilTailsDiscardOpponentDeck => {
            flip_until_tails_discard_opponent_deck(attack.fixed_damage)
        }
        Mechanic::MegaAmpharosExLightningLancer => mega_ampharos_lightning_lancer(state),
        Mechanic::OminousClaw => ominous_claw_attack(state.current_player, attack.fixed_damage),
        Mechanic::DarknessClaw => darkness_claw_attack(state.current_player, attack.fixed_damage),
        Mechanic::BlockBasicAttack => block_basic_attack(attack.fixed_damage),
        Mechanic::SwitchSelfWithBench => switch_self_with_bench(state, attack.fixed_damage, false),
        Mechanic::MaySwitchSelfWithBench => {
            switch_self_with_bench(state, attack.fixed_damage, true)
        }
        Mechanic::SelfHealIfStadiumInPlay { amount } => {
            self_heal_if_stadium_in_play(state, attack.fixed_damage, *amount)
        }
        Mechanic::InflictStatusIfStadiumInPlay { status } => {
            inflict_status_if_stadium_in_play(state, attack.fixed_damage, *status)
        }
        Mechanic::ConditionalBenchDamage {
            required_extra_energy,
            bench_damage,
            num_bench_targets,
            opponent,
        } => conditional_bench_damage_attack(
            state,
            attack,
            required_extra_energy.clone(),
            *bench_damage,
            *num_bench_targets,
            *opponent,
        ),
        Mechanic::ExtraDamageForEachHeadsWithStatus {
            include_fixed_damage,
            damage_per_head,
            num_coins,
            status,
        } => damage_for_each_heads_with_status_attack(
            *include_fixed_damage,
            *damage_per_head,
            *num_coins,
            attack,
            *status,
        ),
        Mechanic::ExtraDamageForEachHeadsWithStatusAtLeast {
            num_coins,
            damage_per_head,
            status,
            min_heads,
        } => damage_for_each_heads_with_status_at_least_attack(
            *num_coins,
            *damage_per_head,
            *status,
            *min_heads,
        ),
        Mechanic::DamageAndMultipleCardEffects {
            opponent,
            effects,
            duration,
        } => damage_and_multiple_card_effects_attack(
            attack.fixed_damage,
            *opponent,
            effects.clone(),
            *duration,
        ),
        Mechanic::DamageReducedBySelfDamage => damage_reduced_by_self_damage_attack(state, attack),
        Mechanic::ExtraDamagePerTrainerInOpponentDeck { damage_per_trainer } => {
            extra_damage_per_trainer_in_opponent_deck_attack(
                state,
                attack.fixed_damage,
                *damage_per_trainer,
            )
        }
        Mechanic::ExtraDamagePerTrainerTypeInDiscard {
            trainer_type,
            damage_per_card,
        } => extra_damage_per_trainer_type_in_discard_attack(
            state,
            attack.fixed_damage,
            trainer_type.clone(),
            *damage_per_card,
        ),
        Mechanic::ExtraDamagePerPokemonTypeInDiscard {
            energy_type,
            damage_per_pokemon,
        } => extra_damage_per_pokemon_type_in_discard_attack(
            state,
            attack.fixed_damage,
            *energy_type,
            *damage_per_pokemon,
        ),
        Mechanic::ExtraDamagePerPokemonInDiscard { damage_per_pokemon } => {
            extra_damage_per_pokemon_in_discard_attack(
                state,
                attack.fixed_damage,
                *damage_per_pokemon,
            )
        }
        Mechanic::ExtraDamagePerOwnPoint { damage_per_point } => {
            extra_damage_per_own_point_attack(state, attack.fixed_damage, *damage_per_point)
        }
        Mechanic::ExtraDamagePerOpponentPoint { damage_per_point } => {
            extra_damage_per_opponent_point_attack(state, attack.fixed_damage, *damage_per_point)
        }
        Mechanic::ExtraDamageIfCardInDiscard {
            card_name,
            extra_damage,
        } => extra_damage_if_card_in_discard_attack(
            state,
            attack.fixed_damage,
            card_name.clone(),
            *extra_damage,
        ),
        Mechanic::DamageUnaffectedByWeakness => active_damage_doutcome(attack.fixed_damage),
        Mechanic::DamageUnaffectedByOpponentActiveEffects => {
            active_damage_doutcome(attack.fixed_damage)
        }
        Mechanic::ExtraDamageIfSelfHasTypeEnergy {
            energy_type,
            extra_damage,
        } => extra_damage_if_self_has_type_energy(
            state,
            attack.fixed_damage,
            *energy_type,
            *extra_damage,
        ),
        Mechanic::CoinFlipToBlockAttackNextTurn => {
            coin_flip_to_block_attack_next_turn(attack.fixed_damage)
        }
        Mechanic::DelayedSpotDamage { amount } => delayed_spot_damage(*amount),
        Mechanic::CopyAttack {
            source,
            require_attacker_energy_match,
            coin_flip,
        } => copy_attack(state, source, *require_attacker_energy_match, *coin_flip),
        Mechanic::SelfAsleepAndHeal { amount } => {
            self_asleep_and_heal_attack(*amount, attack.fixed_damage)
        }
        Mechanic::SelfCureStatusConditions => {
            self_cure_status_conditions_attack(attack.fixed_damage)
        }
        Mechanic::FlipCoinsBenchDamagePerHead {
            num_coins,
            bench_damage_per_head,
        } => flip_coins_bench_damage_per_head(
            state,
            attack.fixed_damage,
            *num_coins,
            *bench_damage_per_head,
        ),
        Mechanic::ExtraDamageIfSelfHpAtMost {
            threshold,
            extra_damage,
        } => extra_damage_if_self_hp_at_most(state, attack.fixed_damage, *threshold, *extra_damage),
        Mechanic::ExtraDamageIfOpponentHpMoreThanSelf { extra_damage } => {
            extra_damage_if_opponent_hp_more_than_self(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfOpponentActiveHasAbility { extra_damage } => {
            extra_damage_if_opponent_active_has_ability(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamagePerOpponentPokemonWithAbility { damage_per } => {
            extra_damage_per_opponent_pokemon_with_ability(state, attack.fixed_damage, *damage_per)
        }
        Mechanic::CoinFlipShuffleRandomOpponentHandCardIntoDeck => {
            coin_flip_shuffle_random_opponent_hand_card_into_deck()
        }
        Mechanic::CoinFlipDiscardRandomOpponentHandCard => {
            coin_flip_discard_random_opponent_hand_card(attack.fixed_damage)
        }
        Mechanic::CoinFlipsShuffleOpponentHandCards { num_coins } => {
            coin_flips_shuffle_opponent_hand_cards(attack.fixed_damage, *num_coins)
        }
        Mechanic::ExtraDamageIfCombinedActiveEnergyAtLeast {
            threshold,
            extra_damage,
        } => extra_damage_if_combined_active_energy_at_least(
            state,
            attack.fixed_damage,
            *threshold,
            *extra_damage,
        ),
        Mechanic::CoinFlipChargeBench {
            energies,
            target_benched_type,
        } => coin_flip_charge_bench(
            state,
            attack.fixed_damage,
            energies.clone(),
            *target_benched_type,
        ),
        Mechanic::CoinFlipAlsoChoiceBenchDamage { opponent, damage } => {
            coin_flip_also_choice_bench_damage(state, *opponent, attack.fixed_damage, *damage)
        }
        Mechanic::ExtraDamageIfDefenderPoisoned { extra_damage } => {
            extra_damage_if_defender_poisoned(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfDefenderConfused { extra_damage } => {
            extra_damage_if_defender_confused(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfDefenderAsleep { extra_damage } => {
            extra_damage_if_defender_asleep(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::DiscardTopSelfDeck { count } => {
            discard_top_self_deck(attack.fixed_damage, *count)
        }
        Mechanic::TieredCoinFlipDamage {
            num_coins,
            extra_damage_by_heads,
        } => tiered_coin_flip_damage(
            attack.fixed_damage,
            *num_coins,
            extra_damage_by_heads.clone(),
        ),
        Mechanic::FirstAttackBonusTurnEffect { effect, duration } => {
            first_attack_bonus_turn_effect(state, attack.fixed_damage, effect.clone(), *duration)
        }
        Mechanic::FirstAttackBonusDamageAndStatus {
            extra_damage,
            conditions,
        } => first_attack_bonus_damage_and_status(
            state,
            attack.fixed_damage,
            *extra_damage,
            conditions.clone(),
        ),
        Mechanic::DamagePerOwnPokemonWithAttackName {
            attack_name,
            damage_per,
        } => damage_per_own_pokemon_with_attack_name(state, attack_name, *damage_per),
        Mechanic::HealEqualToDamageDealt => heal_equal_to_damage_dealt_attack(attack.fixed_damage),
        Mechanic::SwitchSelfWithBenchOfType { energy_type } => {
            switch_self_with_bench_of_type(state, attack.fixed_damage, *energy_type)
        }
        Mechanic::AttachEnergyFromZoneToNamed { energy_type, names } => {
            attach_energy_from_zone_to_named(attack.fixed_damage, *energy_type, names.clone())
        }
        Mechanic::AttachRandomBasicEnergyToBenched => {
            attach_random_basic_energy_to_benched(attack.fixed_damage)
        }
        Mechanic::SelfDamageAndAllBenchDamage {
            self_damage,
            bench_damage,
        } => self_damage_and_all_bench_damage(
            state,
            attack.fixed_damage,
            *self_damage,
            *bench_damage,
        ),
        Mechanic::AlsoChoiceOwnPokemonDamage { damage } => {
            also_choice_own_pokemon_damage(attack.fixed_damage, *damage)
        }
        Mechanic::DamageAllOpponentPokemonEscalating {
            attack_name,
            damage,
            increment,
        } => damage_all_opponent_pokemon_escalating(state, attack_name, *damage, *increment),
        Mechanic::ExtraDamagePerPokemonWithNamesOnBench {
            pokemon_names,
            damage_per,
        } => extra_damage_per_pokemon_with_names_on_bench(
            state,
            attack.fixed_damage,
            pokemon_names,
            *damage_per,
        ),
        Mechanic::ExtraDamagePerOpponentSpecialCondition { damage_per } => {
            extra_damage_per_opponent_special_condition(state, attack.fixed_damage, *damage_per)
        }
        Mechanic::DamageEqualToSelfRemainingHp => damage_equal_to_self_remaining_hp(state),
        Mechanic::DamageUnaffectedByWeaknessAndOpponentActiveEffects => {
            active_damage_doutcome(attack.fixed_damage)
        }
        Mechanic::MayShuffleSelfIntoDeck => may_shuffle_self_into_deck(attack.fixed_damage),
        Mechanic::InflictStatusConditionsAndShuffleSelfIntoDeck { conditions } => {
            inflict_status_conditions_and_shuffle_self_into_deck(
                attack.fixed_damage,
                conditions.clone(),
            )
        }
        Mechanic::InflictStatusConditionsAndCardEffect {
            conditions,
            effect,
            duration,
        } => inflict_status_conditions_and_card_effect(
            attack.fixed_damage,
            conditions.clone(),
            effect.clone(),
            *duration,
        ),
        Mechanic::ShuffleRandomOpponentHandCardIntoDeck => {
            shuffle_random_opponent_hand_card_into_deck(attack.fixed_damage, false)
        }
        Mechanic::ShuffleRandomOpponentHandCardIntoDeckAndSelfIntoDeck => {
            shuffle_random_opponent_hand_card_into_deck(attack.fixed_damage, true)
        }
        Mechanic::RevealOpponentHand => active_damage_doutcome(attack.fixed_damage),
        Mechanic::ChooseOpponentHandCardToShuffleIntoDeck => {
            choose_opponent_hand_card_to_shuffle_into_deck(attack.fixed_damage)
        }
        Mechanic::OptionalDiscardBenchedTypeForExtraDamage {
            energy_type,
            damage_per,
        } => optional_discard_benched_type_for_extra_damage(
            state,
            attack.fixed_damage,
            *energy_type,
            *damage_per,
        ),
        Mechanic::ExtraDamagePerOwnKnockoutThisGame { damage_per } => {
            extra_damage_per_own_knockout_this_game(state, attack.fixed_damage, *damage_per)
        }
        Mechanic::ExtraDamagePerOpponentPointLastTurn { damage_per } => {
            extra_damage_per_opponent_point_last_turn(state, attack.fixed_damage, *damage_per)
        }
        Mechanic::InflictPoisonWithDamage { poison_damage } => {
            inflict_poison_with_damage(attack.fixed_damage, *poison_damage)
        }
        Mechanic::InflictSleepWithCoins { num_coins } => {
            inflict_sleep_with_coins(attack.fixed_damage, *num_coins)
        }
        Mechanic::RequireBenchedNamesThenDiscardAllEnergy { .. } => {
            damage_and_discard_all_energy(attack.fixed_damage)
        }
        Mechanic::MoveOwnEnergyAnyWay => move_own_energy_any_way(attack.fixed_damage),
        Mechanic::MoveAllEnergyToBenchAnyWay => {
            move_all_energy_to_bench_any_way(attack.fixed_damage)
        }
        Mechanic::ExtraDamageIfSameEnergyCountAsOpponent { extra_damage } => {
            extra_damage_if_same_energy_count_as_opponent(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfSharedEnergyTypeWithOpponent { extra_damage } => {
            extra_damage_if_shared_energy_type_with_opponent(
                state,
                attack.fixed_damage,
                *extra_damage,
            )
        }
        Mechanic::ExtraDamageIfMoreEnergyThanOpponent { extra_damage } => {
            extra_damage_if_more_energy_than_opponent(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfHandSizeIn {
            hand_sizes,
            extra_damage,
        } => extra_damage_if_hand_size_in(state, attack.fixed_damage, hand_sizes, *extra_damage),
        Mechanic::ExtraDamageIfSameHandSizeAsOpponent { extra_damage } => {
            extra_damage_if_same_hand_size_as_opponent(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfFewerPokemonInPlay { extra_damage } => {
            extra_damage_if_fewer_pokemon_in_play(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfNoPoints { extra_damage } => {
            extra_damage_if_no_points(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::NoDamageIfSelfHpAtMost { threshold } => {
            no_damage_if_self_hp_at_most(state, attack.fixed_damage, *threshold)
        }
        Mechanic::DamageOnlyIfMovedFromBench => {
            damage_only_if_moved_from_bench(state, attack.fixed_damage)
        }
        Mechanic::CoinFlipPerNamedPokemonInPlay {
            names,
            damage_per_head,
        } => coin_flip_per_named_pokemon_in_play_attack(state, names, *damage_per_head),
        Mechanic::CoinFlipDiscardOpponentActive => coin_flip_discard_opponent_active(),
        Mechanic::CoinFlipReturnOpponentActiveToHand => coin_flip_return_opponent_active_to_hand(),
        Mechanic::CoinFlipKnockBackOpponentActive => {
            coin_flip_knock_back_opponent_active(attack.fixed_damage)
        }
        Mechanic::CoinFlipTailsSelfCardEffect { effect, duration } => {
            coin_flip_tails_self_card_effect(attack.fixed_damage, effect.clone(), *duration)
        }
        Mechanic::AlsoBenchDamageIfPokemonOnBench {
            pokemon_name,
            bench_damage,
        } => also_bench_damage_if_pokemon_on_bench(
            state,
            attack.fixed_damage,
            pokemon_name,
            *bench_damage,
        ),
        Mechanic::DiscardOpponentEnergyIfEvolvedFromThisTurn {
            pokemon_name,
            count,
        } => discard_opponent_energy_if_evolved_from_this_turn(
            state,
            attack.fixed_damage,
            pokemon_name,
            *count,
        ),
        // The cost substitution happens in `hooks::get_effective_attack_cost`; the attack itself
        // is plain fixed damage.
        Mechanic::AlternateAttackCost { .. } => active_damage_doutcome(attack.fixed_damage),
        Mechanic::ExtraDamageIfDamagedWhileActiveLastTurn { extra_damage } => {
            extra_damage_if_damaged_while_active_last_turn(
                state,
                attack.fixed_damage,
                *extra_damage,
            )
        }
        Mechanic::HalveOpponentActiveHp => halve_opponent_active_hp(),
        Mechanic::DiscardRandomOpponentHandCard { trainer_type } => {
            discard_random_opponent_hand_card(attack.fixed_damage, trainer_type.clone())
        }
        Mechanic::ShuffleOpponentToolsIntoDeckBeforeDamage => {
            shuffle_opponent_tools_into_deck_before_damage(attack.fixed_damage)
        }
        Mechanic::DiscardStadiumInPlay => discard_stadium_in_play(attack.fixed_damage),
        Mechanic::DiscardOpponentStadiumInPlay => {
            discard_opponent_stadium_in_play(attack.fixed_damage)
        }
        Mechanic::RandomizeOpponentActiveEnergyType => {
            randomize_opponent_active_energy_type(attack.fixed_damage)
        }
        Mechanic::DiscardRandomEnergyFromAllYourPokemon { count } => {
            discard_random_energy_from_all_your_pokemon(attack.fixed_damage, *count)
        }
        Mechanic::SelfDiscardEnergyAndDamageAnyOpponentPokemon { energies, damage } => {
            self_discard_energy_and_damage_any_opponent_pokemon(energies.clone(), *damage)
        }
        Mechanic::SelfDiscardEnergyAndDamageAllOpponentPokemon { energies, damage } => {
            self_discard_energy_and_damage_all_opponent_pokemon(state, energies.clone(), *damage)
        }
        Mechanic::SelfDiscardEnergyAndDamageTwoOpponentPokemon { energies, damage } => {
            self_discard_energy_and_damage_two_opponent_pokemon(energies.clone(), *damage)
        }
        Mechanic::SelfDiscardEnergyAndChoiceBenchDamage {
            energies,
            opponent,
            bench_damage,
        } => self_discard_energy_and_choice_bench_damage(
            state,
            attack.fixed_damage,
            energies.clone(),
            *opponent,
            *bench_damage,
        ),
        Mechanic::SelfDiscardAllEnergyAndInflictStatus { conditions } => {
            self_discard_all_energy_and_inflict_status(attack.fixed_damage, conditions.clone())
        }
        Mechanic::SelfDiscardAllEnergyAndDelayedSpotKnockOut => {
            self_discard_all_energy_and_delayed_spot_knock_out()
        }
        Mechanic::SelfDiscardAllEnergyAndDelayedKnockOut => {
            self_discard_all_energy_and_delayed_knock_out()
        }
        Mechanic::DiscardTopEachPlayerDeck { count } => {
            discard_top_each_player_deck(attack.fixed_damage, *count)
        }
        Mechanic::DiscardTopSelfDeckExtraDamageIfMatch {
            trainer_type,
            energy_type,
            extra_damage,
        } => discard_top_self_deck_extra_damage_if_match(
            state,
            attack.fixed_damage,
            trainer_type.clone(),
            *energy_type,
            *extra_damage,
        ),
        Mechanic::DiscardToolsFromHandForDamage {
            max_cards,
            damage_per_card,
        } => discard_tools_from_hand_for_damage(state, *max_cards, *damage_per_card),
        Mechanic::EachPlayerDrawsCard => each_player_draws_card_attack(attack.fixed_damage),
        Mechanic::DamagePerTrainerInOpponentHand { damage_per_trainer } => {
            damage_per_trainer_in_opponent_hand_attack(state, *damage_per_trainer)
        }
        Mechanic::DrawUntilHandMatchesOpponent => {
            draw_until_hand_matches_opponent(attack.fixed_damage)
        }
        Mechanic::AllHeadsKnockOutOpponentActive { num_coins } => {
            all_heads_knock_out_opponent_active(*num_coins)
        }
        Mechanic::AllHeadsDiscardOpponentActive { num_coins } => {
            all_heads_discard_opponent_active(*num_coins)
        }
        Mechanic::NoDamageIfAllTails { num_coins } => {
            no_damage_if_all_tails(attack.fixed_damage, *num_coins)
        }
        Mechanic::PreventOpponentEvolutionNextTurn => {
            prevent_opponent_evolution_next_turn(attack.fixed_damage)
        }
        Mechanic::ExtraDamageIfDefenderBurned { extra_damage } => {
            extra_damage_if_defender_burned(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfDefenderToolAttached { extra_damage } => {
            extra_damage_if_defender_tool_attached(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfOpponentHpLessThanSelf { extra_damage } => {
            extra_damage_if_opponent_hp_less_than_self(state, attack.fixed_damage, *extra_damage)
        }
        Mechanic::ExtraDamageIfDefenderNameContains {
            substring,
            extra_damage,
        } => extra_damage_if_defender_name_matches(
            state,
            attack.fixed_damage,
            *extra_damage,
            |name| name.contains(substring.as_str()),
        ),
        Mechanic::ExtraDamageIfDefenderNamed { name, extra_damage } => {
            extra_damage_if_defender_name_matches(state, attack.fixed_damage, *extra_damage, |n| {
                n == name.as_str()
            })
        }
        Mechanic::ExtraDamageIfDefenderIsBasic { extra_damage } => {
            extra_damage_if_defender_stage(state, attack.fixed_damage, *extra_damage, true)
        }
        Mechanic::ExtraDamageIfDefenderIsEvolution { extra_damage } => {
            extra_damage_if_defender_stage(state, attack.fixed_damage, *extra_damage, false)
        }
        Mechanic::ExtraDamageIfDefenderTypeIn {
            energy_types,
            extra_damage,
        } => extra_damage_if_defender_type_in(
            state,
            attack.fixed_damage,
            energy_types,
            *extra_damage,
        ),
        Mechanic::ExtraDamageIfOpponentHasTypeInPlay {
            energy_type,
            extra_damage,
        } => extra_damage_if_opponent_has_type_in_play(
            state,
            attack.fixed_damage,
            *energy_type,
            *extra_damage,
        ),
        Mechanic::ExtraDamageIfOpponentHandSizeIn {
            sizes,
            extra_damage,
        } => {
            extra_damage_if_opponent_hand_size_in(state, attack.fixed_damage, sizes, *extra_damage)
        }
        Mechanic::ExtraDamageIfOpponentPointsEqual {
            points,
            extra_damage,
        } => extra_damage_if_opponent_points_equal(
            state,
            attack.fixed_damage,
            *points,
            *extra_damage,
        ),
        Mechanic::ExtraDamageIfDifferentEnergyTypesInPlay {
            minimum_types,
            extra_damage,
        } => extra_damage_if_different_energy_types_in_play(
            state,
            attack.fixed_damage,
            *minimum_types,
            *extra_damage,
        ),
        Mechanic::SelfHealIfDefenderPoisoned { amount } => {
            self_heal_if_defender_poisoned(state, attack.fixed_damage, *amount)
        }
        Mechanic::DevolveOpponentActive => devolve_opponent_active(attack.fixed_damage),
        Mechanic::MoveEnergyToOneBenched { amount } => {
            move_energy_to_one_benched(state, attack.fixed_damage, *amount)
        }
        Mechanic::RandomStatusFromAmong { conditions } => {
            random_status_from_among(attack.fixed_damage, conditions.clone())
        }
        Mechanic::DisableRandomOpponentActiveAttack => {
            disable_random_opponent_active_attack(attack.fixed_damage)
        }
        Mechanic::RandomBenchDamage {
            times,
            damage_per_hit,
        } => random_bench_damage(state, attack.fixed_damage, *times, *damage_per_hit),
        Mechanic::RandomCardFromDiscardToHand {
            trainer_type,
            coin_flip,
        } => {
            random_card_from_discard_to_hand(attack.fixed_damage, trainer_type.clone(), *coin_flip)
        }
        Mechanic::RevealTopDamagePerMatch {
            count,
            damage_per_match,
            criterion,
        } => reveal_top_damage_per_match(state, *count, *damage_per_match, criterion),
        Mechanic::DamagePerNamedCardInHand {
            card_name,
            damage_per_card,
        } => damage_per_named_card_in_hand(state, card_name, *damage_per_card),
        Mechanic::ShuffleHandAndDrawPerOpponentHandCard => {
            shuffle_hand_and_draw_per_opponent_hand_card(attack.fixed_damage)
        }
        Mechanic::SwitchOpponentBenchInAndDamage { damage } => {
            switch_opponent_bench_in_and_damage(state, attack.fixed_damage, *damage)
        }
    }
}

/// Delcatty - Energy Blender: after damage, let the attacker move any amount of Energy among their
/// own Pokémon in play, one Energy at a time (see `SimpleAction::MoveEnergyAndReoffer`).
fn move_own_energy_any_way(damage: u32) -> AttackOutcomes {
    AttackOutcomes::single(AttackOutcome::damage_then_effect(
        vec![(damage, true, 0)],
        move |_, state, action| {
            if !attacker_still_in_play(state, action.actor) {
                return;
            }
            let budget = total_attached_energy(state, action.actor);
            let choices = energy_blender_choices(state, action.actor, budget);
            if !choices.is_empty() {
                state.move_generation_stack.push((action.actor, choices));
            }
        },
    ))
}

/// Kingambit - Overlord's Blade: `damage_per` more damage for each of the attacker's own Pokémon
/// that has been Knocked Out this game.
fn extra_damage_per_own_knockout_this_game(
    state: &State,
    base: u32,
    damage_per: u32,
) -> AttackOutcomes {
    let knockouts = state.count_own_knockouts(state.current_player);
    active_damage_doutcome(base + knockouts * damage_per)
}

/// Hisuian Basculegion - Soul Counter: `damage_per` more damage for each point the opponent scored
/// during their own previous turn.
fn extra_damage_per_opponent_point_last_turn(
    state: &State,
    base: u32,
    damage_per: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let points = state.points_gained_during_last_turn(opponent);
    active_damage_doutcome(base + points * damage_per)
}

/// Toxicroak - Toxic / Toxapex - Severe Poison: Poison the opponent's Active Pokémon, with Checkup
/// dealing `poison_damage` instead of the usual 10.
fn inflict_poison_with_damage(damage: u32, poison_damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        state.apply_poison_with_damage(opponent, 0, poison_damage);
    })
}

/// Jigglypuff - Soothing Lullaby: put the opponent's Active Pokémon to sleep, with its owner
/// flipping `num_coins` coins at each Checkup instead of 1 and recovering only on all heads.
fn inflict_sleep_with_coins(damage: u32, num_coins: usize) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        state.apply_sleep_with_coins(opponent, 0, num_coins);
    })
}

/// Whether the attacking Pokémon is still in the Active Spot and alive. Follow-up effects that act
/// *from* the attacker (spot damage it deals, Energy it moves, a switch it makes) must not run
/// after it has been knocked out — e.g. by Rocky Helmet recoil on the attack's own damage — both
/// because the card says so and because `ApplyDamage` needs a live `attacking_ref`.
/// Lunala - Wings of the Moone: after damage, all of the attacker's Energy has to go to its
/// Benched Pokémon; the player picks where each one goes (see
/// `SimpleAction::MoveActiveEnergyToBenchAndReoffer`).
fn move_all_energy_to_bench_any_way(damage: u32) -> AttackOutcomes {
    AttackOutcomes::single(AttackOutcome::damage_then_effect(
        vec![(damage, true, 0)],
        move |_, state, action| {
            if !attacker_still_in_play(state, action.actor) {
                return;
            }
            let choices = active_energy_to_bench_choices(state, action.actor);
            if !choices.is_empty() {
                state.move_generation_stack.push((action.actor, choices));
            }
        },
    ))
}

fn attacker_still_in_play(state: &State, actor: usize) -> bool {
    state.in_play_pokemon[actor][0]
        .as_ref()
        .is_some_and(|pokemon| !pokemon.is_knocked_out())
}

/// Tapu Koko - Volt Switch: like `switch_self_with_bench`, but only Benched Pokémon of
/// `energy_type` may be switched in. The switch is mandatory when at least one is eligible.
fn switch_self_with_bench_of_type(
    state: &State,
    damage: u32,
    energy_type: EnergyType,
) -> AttackOutcomes {
    let choices: Vec<_> = state
        .enumerate_bench_pokemon(state.current_player)
        .filter(|(_, pokemon)| pokemon.is_type(energy_type))
        .map(|(in_play_idx, _)| SimpleAction::Activate {
            player: state.current_player,
            in_play_idx,
        })
        .collect();

    AttackOutcomes::single(AttackOutcome::damage_then_effect(
        vec![(damage, true, 0)],
        move |_, state, action| {
            if !choices.is_empty() && attacker_still_in_play(state, action.actor) {
                state
                    .move_generation_stack
                    .push((action.actor, choices.clone()));
            }
        },
    ))
}

/// Uxie - Mind Boost: take an Energy of `energy_type` from the Energy Zone and attach it to one of
/// your in-play Pokémon named in `names`. With several eligible targets the attacker chooses.
fn attach_energy_from_zone_to_named(
    damage: u32,
    energy_type: EnergyType,
    names: Vec<String>,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let choices: Vec<SimpleAction> = state
            .enumerate_in_play_pokemon(action.actor)
            .filter(|(_, pokemon)| names.iter().any(|name| pokemon.get_name() == *name))
            .map(|(in_play_idx, _)| SimpleAction::Attach {
                attachments: vec![(1, energy_type, in_play_idx)],
                is_turn_energy: false,
            })
            .collect();
        if choices.is_empty() {
            return; // No Mesprit or Azelf in play: the Energy simply fizzles.
        }
        state.move_generation_stack.push((action.actor, choices));
    })
}

/// Sableye - Jeweled Gift: take 1 random Energy from among the 8 basic types out of your Energy
/// Zone and attach it to 1 of your Benched Pokémon. The type is rolled uniformly, then the
/// attacker chooses which Benched Pokémon receives it.
fn attach_random_basic_energy_to_benched(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let choices_of_type = EnergyType::SELECTABLE;
        let energy_type = choices_of_type[rng.gen_range(0..choices_of_type.len())];
        let choices: Vec<SimpleAction> = state
            .enumerate_bench_pokemon(action.actor)
            .map(|(in_play_idx, _)| SimpleAction::Attach {
                attachments: vec![(1, energy_type, in_play_idx)],
                is_turn_energy: false,
            })
            .collect();
        if choices.is_empty() {
            return; // No Benched Pokémon: the Energy fizzles.
        }
        state.move_generation_stack.push((action.actor, choices));
    })
}

/// Forretress - Enormous Explosion: the attack's damage to the Defending Pokémon, plus
/// `self_damage` to the attacker and `bench_damage` to every Benched Pokémon on both sides.
fn self_damage_and_all_bench_damage(
    state: &State,
    active_damage: u32,
    self_damage: u32,
    bench_damage: u32,
) -> AttackOutcomes {
    let current_player = state.current_player;
    let opponent = (current_player + 1) % 2;

    let mut targets: Vec<DamageTarget> = vec![(active_damage, true, 0)];
    for (idx, _) in state.enumerate_bench_pokemon(opponent) {
        targets.push((bench_damage, true, idx));
    }
    for (idx, _) in state.enumerate_bench_pokemon(current_player) {
        targets.push((bench_damage, false, idx));
    }
    targets.push((self_damage, false, 0));

    damage_effect_doutcome(targets, |_, _, _| {})
}

/// Mimikyu - Shadow Hit: the attack's damage, plus `damage` to 1 of the attacker's OWN Pokémon
/// (the attacking Pokémon itself is a legal target).
fn also_choice_own_pokemon_damage(active_damage: u32, damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(active_damage, move |_, state, action| {
        // The bonus damage is dealt *by* the attacker, so it fizzles if the attacker was itself
        // knocked out first (e.g. by Rocky Helmet recoil on the main hit).
        if !attacker_still_in_play(state, action.actor) {
            return;
        }
        let choices: Vec<SimpleAction> = state
            .enumerate_in_play_pokemon(action.actor)
            .map(|(in_play_idx, _)| SimpleAction::ApplyDamage {
                attacking_ref: (action.actor, 0),
                targets: vec![(damage, action.actor, in_play_idx)],
                is_from_active_attack: false,
            })
            .collect();
        if choices.is_empty() {
            return;
        }
        state.move_generation_stack.push((action.actor, choices));
    })
}

/// Archeops - Wild Spin: `damage` to every one of the opponent's Pokémon, escalated by `increment`
/// for each stacked `IncreasedDamageForAttack` this attack left on itself. The ordinary hook only
/// boosts Active-to-Active damage, so the bonus is resolved here and applied to every target.
fn damage_all_opponent_pokemon_escalating(
    state: &State,
    attack_name: &str,
    damage: u32,
    increment: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let stacks = state
        .get_active(state.current_player)
        .get_active_effects()
        .iter()
        .filter(|effect| {
            matches!(
                effect,
                CardEffect::IncreasedSpreadDamageForAttack { attack_name: name, .. }
                    if name == attack_name
            )
        })
        .count() as u32;
    let total = damage + stacks * increment;

    let targets: Vec<DamageTarget> = state
        .enumerate_in_play_pokemon(opponent)
        .map(|(idx, _)| (total, true, idx))
        .collect();
    let effect = CardEffect::IncreasedSpreadDamageForAttack {
        attack_name: attack_name.to_string(),
        amount: increment,
    };
    damage_effect_doutcome(targets, move |_, state, action| {
        if let Some(attacker) = state.in_play_pokemon[action.actor][0].as_mut() {
            attacker.add_effect(effect.clone(), 2);
        }
    })
}

/// Wishiwashi ex - School Storm: `damage_per` more damage for each Benched Pokémon whose name is
/// any of `pokemon_names`.
fn extra_damage_per_pokemon_with_names_on_bench(
    state: &State,
    base: u32,
    pokemon_names: &[String],
    damage_per: u32,
) -> AttackOutcomes {
    let count = state
        .enumerate_bench_pokemon(state.current_player)
        .filter(|(_, pokemon)| pokemon_names.iter().any(|name| pokemon.get_name() == *name))
        .count() as u32;
    active_damage_doutcome(base + count * damage_per)
}

/// Team Rocket's Magmar - Derisive Roasting: `damage_per` more damage for each Special Condition
/// on the opponent's Active Pokémon.
fn extra_damage_per_opponent_special_condition(
    state: &State,
    base: u32,
    damage_per: u32,
) -> AttackOutcomes {
    let opponent_active = state.get_active((state.current_player + 1) % 2);
    let count = opponent_active.count_status_conditions() as u32;
    active_damage_doutcome(base + count * damage_per)
}

/// Teal Mask Ogerpon - Ogre's Whip: damage equal to the attacking Pokémon's remaining HP.
fn damage_equal_to_self_remaining_hp(state: &State) -> AttackOutcomes {
    active_damage_doutcome(state.get_active(state.current_player).get_remaining_hp())
}

/// Eldegoss - Float Up / Dunsparce - Bop 'n' Burrow: after damage, the attacker may shuffle itself
/// and all attached cards into its owner's deck.
fn may_shuffle_self_into_deck(damage: u32) -> AttackOutcomes {
    AttackOutcomes::single(AttackOutcome::damage_then_effect(
        vec![(damage, true, 0)],
        move |_, state, action| {
            // Nothing to offer if the attacker was knocked out by counterdamage.
            if !attacker_still_in_play(state, action.actor) {
                return;
            }
            state.move_generation_stack.push((
                action.actor,
                vec![
                    SimpleAction::ShuffleSelfAndAttachmentsIntoDeck { in_play_idx: 0 },
                    SimpleAction::Noop,
                ],
            ));
        },
    ))
}

/// Accelgor - Deck and Cover: inflict `conditions` on the opponent's Active Pokémon, then shuffle
/// the attacking Pokémon and everything attached to it into its owner's deck.
fn inflict_status_conditions_and_shuffle_self_into_deck(
    damage: u32,
    conditions: Vec<StatusCondition>,
) -> AttackOutcomes {
    AttackOutcomes::single(AttackOutcome::damage_then_effect(
        vec![(damage, true, 0)],
        move |rng, state, action| {
            let opponent = (action.actor + 1) % 2;
            for condition in &conditions {
                state.apply_status_condition(opponent, 0, *condition);
            }
            shuffle_in_play_pokemon_and_attachments_into_deck(rng, state, action.actor, 0);
        },
    ))
}

/// Roserade - Poison Ring: inflict `conditions` on the opponent's Active Pokémon and leave `effect`
/// on it for `duration` turns.
fn inflict_status_conditions_and_card_effect(
    damage: u32,
    conditions: Vec<StatusCondition>,
    effect: CardEffect,
    duration: u8,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        for condition in &conditions {
            state.apply_status_condition(opponent, 0, *condition);
        }
        state.add_effect_to_in_play(opponent, 0, effect.clone(), duration);
    })
}

/// Tsareena - Kick Down (and, with `shuffle_self`, Liepard - Snatch and Flee): a random card from
/// the opponent's hand is shuffled into their deck.
fn shuffle_random_opponent_hand_card_into_deck(damage: u32, shuffle_self: bool) -> AttackOutcomes {
    AttackOutcomes::single(AttackOutcome::damage_then_effect(
        vec![(damage, true, 0)],
        move |rng, state, action| {
            let opponent = (action.actor + 1) % 2;
            if !state.hands[opponent].is_empty() {
                let idx = rng.gen_range(0..state.hands[opponent].len());
                let card = state.hands[opponent].remove(idx);
                state.decks[opponent].cards.push(card);
                state.decks[opponent].shuffle(false, rng);
            }
            if shuffle_self {
                shuffle_in_play_pokemon_and_attachments_into_deck(rng, state, action.actor, 0);
            }
        },
    ))
}

/// Purugly - Interrupt: the opponent reveals their hand and the attacker picks 1 card from it to
/// shuffle into the opponent's deck. Identical cards are offered once.
fn choose_opponent_hand_card_to_shuffle_into_deck(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let mut seen: Vec<Card> = Vec::new();
        let mut choices: Vec<SimpleAction> = Vec::new();
        for card in &state.hands[opponent] {
            if seen.contains(card) {
                continue;
            }
            seen.push(card.clone());
            choices.push(SimpleAction::ShuffleOpponentSupporter {
                supporter_card: card.clone(),
            });
        }
        if choices.is_empty() {
            return; // Empty hand: nothing to shuffle away.
        }
        state.move_generation_stack.push((action.actor, choices));
    })
}

/// Gyarados - Wild Swing: the attacker may discard any number of their own Benched Pokémon of
/// `energy_type`, dealing `damage_per` more damage for each one discarded this way. Every subset of
/// the eligible Bench is offered (the empty subset is the "decline" branch).
fn optional_discard_benched_type_for_extra_damage(
    state: &State,
    base: u32,
    energy_type: EnergyType,
    damage_per: u32,
) -> AttackOutcomes {
    let eligible: Vec<usize> = state
        .enumerate_bench_pokemon(state.current_player)
        .filter(|(_, pokemon)| pokemon.is_type(energy_type))
        .map(|(idx, _)| idx)
        .collect();

    if eligible.is_empty() {
        return active_damage_doutcome(base);
    }

    let choices: Vec<SimpleAction> = (0..=eligible.len())
        .flat_map(|count| {
            generate_combinations(&eligible, count)
                .into_iter()
                .map(
                    move |subset| SimpleAction::DiscardOwnBenchedGroupThenDamage {
                        in_play_indices: subset,
                        damage: base + (count as u32) * damage_per,
                    },
                )
        })
        .collect();

    active_damage_effect_doutcome(0, move |_, state, action| {
        if !attacker_still_in_play(state, action.actor) {
            return;
        }
        state
            .move_generation_stack
            .push((action.actor, choices.clone()));
    })
}

// ---------------------------------------------------------------------------------------------
// attacks-a batch helpers
// ---------------------------------------------------------------------------------------------

/// True when `card` is the kind of card `trainer_type` asks for. `None` matches any card.
fn hand_card_matches_trainer_type(card: &Card, trainer_type: &Option<TrainerType>) -> bool {
    match trainer_type {
        None => true,
        Some(wanted) => match card {
            Card::Trainer(trainer_card) => trainer_card.trainer_card_type == *wanted,
            Card::Pokemon(_) => false,
        },
    }
}

/// Alolan Raticate / Alolan Meowth / Houndoom / Shiftry: discard one random matching card from
/// the opponent's hand. If nothing in the hand matches, only the damage happens.
fn discard_random_opponent_hand_card(
    damage: u32,
    trainer_type: Option<TrainerType>,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let opponent = (action.actor + 1) % 2;
        let candidates: Vec<usize> = state.hands[opponent]
            .iter()
            .enumerate()
            .filter(|(_, card)| hand_card_matches_trainer_type(card, &trainer_type))
            .map(|(idx, _)| idx)
            .collect();
        if candidates.is_empty() {
            return;
        }
        let hand_idx = candidates[rng.gen_range(0..candidates.len())];
        let card = state.hands[opponent].remove(hand_idx);
        state.discard_piles[opponent].push(card);
    })
}

/// Hoopa's Mischievous Ring: shuffle every Tool on the opponent's board into their deck. Done
/// before damage so that damage modifiers (Rocky Helmet, Giant Cape HP, ...) see the cleared board.
fn shuffle_opponent_tools_into_deck_before_damage(damage: u32) -> AttackOutcomes {
    AttackOutcomes::single(AttackOutcome::effect_then_damage(
        move |rng, state, action| {
            let opponent = (action.actor + 1) % 2;
            let mut shuffled_any = false;
            for in_play_idx in 0..state.in_play_pokemon[opponent].len() {
                let tools = state.in_play_pokemon[opponent][in_play_idx]
                    .as_mut()
                    .map(|pokemon| pokemon.take_tools())
                    .unwrap_or_default();
                if !tools.is_empty() {
                    state.decks[opponent].cards.extend(tools);
                    shuffled_any = true;
                }
            }
            if shuffled_any {
                state.decks[opponent].shuffle(false, rng);
            }
        },
        vec![(damage, true, 0)],
    ))
}

/// Machop's Shatter / Conkeldurr's Bedrock Breaker: discard the Stadium in play, if any.
fn discard_stadium_in_play(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        if let Some((stadium, owner)) = state.take_active_stadium() {
            // A Stadium returns to the discard pile of the player who put it into play, matching
            // `SimpleAction::DiscardActiveStadium` (Field Blower).
            state.discard_piles[owner.unwrap_or(action.actor)].push(stadium);
        }
    })
}

/// Palkia's Spacial Rend: discard the Stadium in play only if the opponent put it into play.
fn discard_opponent_stadium_in_play(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        if state.active_stadium_owner != Some(opponent) {
            return;
        }
        if let Some((stadium, _)) = state.take_active_stadium() {
            state.discard_piles[opponent].push(stadium);
        }
    })
}

/// Smeargle's Splatter Coating: re-roll one random Energy on the opponent's Active Pokémon into
/// one of the 8 Energy Zone types, uniformly at random (the new type may equal the old one).
fn randomize_opponent_active_energy_type(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let opponent = (action.actor + 1) % 2;
        let Some(active) = state.in_play_pokemon[opponent][0].as_mut() else {
            return;
        };
        if active.attached_energy.is_empty() {
            return;
        }
        let energy_idx = rng.gen_range(0..active.attached_energy.len());
        let selectable = EnergyType::SELECTABLE;
        active.attached_energy[energy_idx] = selectable[rng.gen_range(0..selectable.len())];
    })
}

/// Groudon's Gaia Blast: discard `count` random Energy from among the Energy attached to the
/// attacker's own Pokémon. Each discard is weighted by how much Energy a Pokémon holds, so that
/// every individual Energy on the board is equally likely — the same weighting
/// `DiscardRandomGlobalEnergy` uses, restricted to one side of the board.
fn discard_random_energy_from_all_your_pokemon(damage: u32, count: usize) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        for _ in 0..count {
            let candidates: Vec<(usize, usize)> = state
                .enumerate_in_play_pokemon(action.actor)
                .filter(|(_, pokemon)| !pokemon.attached_energy.is_empty())
                .map(|(in_play_idx, pokemon)| (in_play_idx, pokemon.attached_energy.len()))
                .collect();
            if candidates.is_empty() {
                return;
            }

            let total_energy: usize = candidates.iter().map(|(_, count)| count).sum();
            let mut roll = rng.gen_range(0..total_energy);
            let mut selected_idx = candidates[0].0;
            for (in_play_idx, energy_count) in &candidates {
                if roll < *energy_count {
                    selected_idx = *in_play_idx;
                    break;
                }
                roll -= energy_count;
            }

            let pokemon = state.in_play_pokemon[action.actor][selected_idx]
                .as_mut()
                .expect("Pokemon with energy should still be there");
            let energy_idx = rng.gen_range(0..pokemon.attached_energy.len());
            let energy = pokemon.attached_energy.remove(energy_idx);
            state.discard_energies[action.actor].push(energy);
        }
    })
}

/// Volcarona's Volcanic Ash: discard the listed Energy from the attacker, then let it pick any
/// one of the opponent's Pokémon to take `damage`.
fn self_discard_energy_and_damage_any_opponent_pokemon(
    energies: Vec<EnergyType>,
    damage: u32,
) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        discard_requested_energy_from_active_best_effort(state, action.actor, &energies);
        push_direct_damage_choices(state, action, damage, false);
    })
}

/// Dewgong's Dual Blizzard: discard the listed Energy from the attacker, then the attacker picks
/// 2 of the opponent's Pokémon to take `damage` each (all of them if fewer than 2 are in play).
fn self_discard_energy_and_damage_two_opponent_pokemon(
    energies: Vec<EnergyType>,
    damage: u32,
) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        discard_requested_energy_from_active_best_effort(state, action.actor, &energies);
        let opponent = (action.actor + 1) % 2;
        let in_play: Vec<usize> = state
            .enumerate_in_play_pokemon(opponent)
            .map(|(in_play_idx, _)| in_play_idx)
            .collect();
        let apply_to = |picked: Vec<usize>| SimpleAction::ApplyDamage {
            attacking_ref: (action.actor, 0),
            targets: picked
                .into_iter()
                .map(|idx| (damage, opponent, idx))
                .collect(),
            is_from_active_attack: true,
        };
        let choices: Vec<SimpleAction> = if in_play.len() <= 2 {
            vec![apply_to(in_play)]
        } else {
            let mut pairs = Vec::new();
            for i in 0..in_play.len() {
                for j in (i + 1)..in_play.len() {
                    pairs.push(apply_to(vec![in_play[i], in_play[j]]));
                }
            }
            pairs
        };
        state.move_generation_stack.push((action.actor, choices));
    })
}

/// Kyogre's Tidal Blast: discard the listed Energy from the attacker, then hit every one of the
/// opponent's Pokémon for `damage`.
fn self_discard_energy_and_damage_all_opponent_pokemon(
    state: &State,
    energies: Vec<EnergyType>,
    damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let targets: Vec<DamageTarget> = state
        .enumerate_in_play_pokemon(opponent)
        .map(|(in_play_idx, _)| (damage, true, in_play_idx))
        .collect();
    AttackOutcomes::single(AttackOutcome::effect_then_damage(
        move |_, state, action| {
            discard_requested_energy_from_active_best_effort(state, action.actor, &energies);
        },
        targets,
    ))
}

/// Rapid Strike Urshifu's Tornado Shot: discard the listed Energy from the attacker, then deal
/// the Active damage plus a chosen Benched hit as one damage application.
fn self_discard_energy_and_choice_bench_damage(
    state: &State,
    active_damage: u32,
    energies: Vec<EnergyType>,
    opponent: bool,
    bench_damage: u32,
) -> AttackOutcomes {
    let opponent_player = (state.current_player + 1) % 2;
    let bench_target = if opponent {
        opponent_player
    } else {
        state.current_player
    };
    let choices: Vec<SimpleAction> = state
        .enumerate_bench_pokemon(bench_target)
        .map(|(in_play_idx, _)| SimpleAction::ApplyDamage {
            attacking_ref: (state.current_player, 0),
            targets: vec![
                (active_damage, opponent_player, 0),
                (bench_damage, bench_target, in_play_idx),
            ],
            is_from_active_attack: true,
        })
        .collect();

    if choices.is_empty() {
        // No Benched target to choose: the Energy is still discarded and the Active still takes
        // the attack's damage.
        return active_damage_effect_doutcome(active_damage, move |_, state, action| {
            discard_requested_energy_from_active_best_effort(state, action.actor, &energies);
        });
    }

    AttackOutcomes::single_effect(move |_, state, action| {
        discard_requested_energy_from_active_best_effort(state, action.actor, &energies);
        state
            .move_generation_stack
            .push((action.actor, choices.clone()));
    })
}

/// Whether the attacking Pokémon evolved from a Pokémon named `pokemon_name` during this turn.
/// Checks the card directly underneath, so evolving via Rare Candy (which skips the named
/// Stage 1) does not qualify.
fn evolved_from_named_this_turn(state: &State, pokemon_name: &str) -> bool {
    state.in_play_pokemon[state.current_player][0]
        .as_ref()
        .is_some_and(|active| {
            active.played_this_turn
                && active
                    .cards_behind
                    .last()
                    .is_some_and(|under| under.get_name() == pokemon_name)
        })
}

/// Minun - Buddy Spark / Magmortar - Thundering Volcano.
fn also_bench_damage_if_pokemon_on_bench(
    state: &State,
    active_damage: u32,
    pokemon_name: &str,
    bench_damage: u32,
) -> AttackOutcomes {
    let has_partner = state
        .enumerate_bench_pokemon(state.current_player)
        .any(|(_, pokemon)| pokemon.get_name() == pokemon_name);
    if !has_partner {
        return active_damage_doutcome(active_damage);
    }
    let opponent = (state.current_player + 1) % 2;
    let mut targets: Vec<DamageTarget> = state
        .enumerate_bench_pokemon(opponent)
        .map(|(idx, _)| (bench_damage, true, idx))
        .collect();
    targets.push((active_damage, true, 0));
    damage_effect_doutcome(targets, |_, _, _| {})
}

/// Dudunsparce - Sudden Drilling.
fn discard_opponent_energy_if_evolved_from_this_turn(
    state: &State,
    damage: u32,
    pokemon_name: &str,
    count: usize,
) -> AttackOutcomes {
    if !evolved_from_named_this_turn(state, pokemon_name) {
        return active_damage_doutcome(damage);
    }
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        discard_random_energy_from_opponent_active(rng, state, action.actor, count);
    })
}

/// Wobbuffet - Reply Strongly.
fn extra_damage_if_damaged_while_active_last_turn(
    state: &State,
    base: u32,
    extra: u32,
) -> AttackOutcomes {
    let was_damaged = state
        .get_active(state.current_player)
        .was_damaged_by_attack_while_active_last_turn();
    active_damage_doutcome(if was_damaged { base + extra } else { base })
}

/// Bidoof - Super Fang. Pocket keeps HP in multiples of 10, so "rounded down" rounds the halved
/// HP down to the nearest 10 (70 remaining becomes 30, i.e. 40 damage). The HP is set directly
/// rather than dealt as damage, so Weakness and other damage modifiers do not apply.
fn halve_opponent_active_hp() -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let active = state.get_active_mut(opponent);
        let remaining = active.get_remaining_hp();
        let halved = (remaining / 20) * 10;
        active.apply_damage(remaining - halved);
    })
}

/// Maushold - Family Beatdown.
fn coin_flip_per_named_pokemon_in_play_attack(
    state: &State,
    names: &[String],
    damage_per_head: u32,
) -> AttackOutcomes {
    let num_coins = state
        .enumerate_in_play_pokemon(state.current_player)
        .filter(|(_, pokemon)| names.contains(&pokemon.get_name()))
        .count();
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        active_damage_outcome(heads as u32 * damage_per_head)
    })
}

/// Guzzlord - Breakcore. Discarding the Defending Pokémon is not a Knock Out, so it awards no
/// point; the opponent simply has to promote a replacement.
fn coin_flip_discard_opponent_active() -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(0, move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            state.discard_from_play(opponent, 0);
            state.trigger_promotion_or_declare_winner(opponent);
        }),
        active_damage_outcome(0),
    )
}

/// Fan Rotom - Spin Storm. The Pokémon and the cards under it go back to their owner's hand;
/// attached Energy is discarded and any attached Tool goes to the discard pile.
fn coin_flip_return_opponent_active_to_hand() -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(0, move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            let active = state.in_play_pokemon[opponent][0]
                .take()
                .expect("Active Pokemon should be there");

            let mut cards_to_hand = active.cards_behind.clone();
            cards_to_hand.push(active.card.clone());
            state.hands[opponent].extend(cards_to_hand);

            state.discard_piles[opponent].extend(active.attached_tools.iter().cloned());
            state.discard_energies[opponent].extend(active.attached_energy.iter().cloned());

            state.refresh_double_grass_bonus_for_player(opponent);
            state.trigger_promotion_or_declare_winner(opponent);
        }),
        active_damage_outcome(0),
    )
}

/// Chinchou - Luring Glow.
fn coin_flip_knock_back_opponent_active(damage: u32) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            // A lethal hit queues promotion; do not also queue a stale switch choice.
            if state
                .maybe_get_active(opponent)
                .is_none_or(|p| p.is_knocked_out())
            {
                return;
            }
            let choices: Vec<SimpleAction> = state
                .enumerate_bench_pokemon(opponent)
                .map(|(in_play_idx, _)| SimpleAction::Activate {
                    player: opponent,
                    in_play_idx,
                })
                .collect();
            if choices.is_empty() {
                return; // No benched pokemon to switch in
            }
            state.move_generation_stack.push((opponent, choices));
        }),
        active_damage_outcome(damage),
    )
}

/// Origin Forme Dialga - Time Mash / Hippowdon - Crashing Fangs / Oinkologne - Leg Stomp.
fn coin_flip_tails_self_card_effect(
    damage: u32,
    effect: CardEffect,
    duration: u8,
) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_outcome(damage),
        active_damage_effect_outcome(damage, move |_, state, action| {
            state
                .get_active_mut(action.actor)
                .add_effect(effect.clone(), duration);
        }),
    )
}

/// Number of Energy attached to `player`'s Active Pokémon.
fn active_energy_count(state: &State, player: usize) -> usize {
    state.get_active(player).attached_energy.len()
}

/// Mr. Mime - Synchro Dance.
fn extra_damage_if_same_energy_count_as_opponent(
    state: &State,
    base: u32,
    extra: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let same =
        active_energy_count(state, state.current_player) == active_energy_count(state, opponent);
    active_damage_doutcome(if same { base + extra } else { base })
}

/// Enamorus - Smitten Strike / Kecleon - Samesies Slap.
fn extra_damage_if_shared_energy_type_with_opponent(
    state: &State,
    base: u32,
    extra: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let defender_energy = &state.get_active(opponent).attached_energy;
    let shares_type = state
        .get_active(state.current_player)
        .attached_energy
        .iter()
        .any(|energy| defender_energy.contains(energy));
    active_damage_doutcome(if shares_type { base + extra } else { base })
}

/// Team Rocket's Lapras - Ruthless Whirlpool / Scrafty - Crush the Weak.
fn extra_damage_if_more_energy_than_opponent(
    state: &State,
    base: u32,
    extra: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let has_more =
        active_energy_count(state, state.current_player) > active_energy_count(state, opponent);
    active_damage_doutcome(if has_more { base + extra } else { base })
}

/// Ludicolo - Rhythmic Steps / Luvdisc - Paired Tackle.
fn extra_damage_if_hand_size_in(
    state: &State,
    base: u32,
    hand_sizes: &[usize],
    extra: u32,
) -> AttackOutcomes {
    let hand_size = state.hands[state.current_player].len();
    let matches = hand_sizes.contains(&hand_size);
    active_damage_doutcome(if matches { base + extra } else { base })
}

/// Chimecho - Extrasensory.
fn extra_damage_if_same_hand_size_as_opponent(
    state: &State,
    base: u32,
    extra: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let same = state.hands[state.current_player].len() == state.hands[opponent].len();
    active_damage_doutcome(if same { base + extra } else { base })
}

/// Tyrantrum - Tyrannical Fang.
fn extra_damage_if_fewer_pokemon_in_play(state: &State, base: u32, extra: u32) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let own = state
        .enumerate_in_play_pokemon(state.current_player)
        .count();
    let theirs = state.enumerate_in_play_pokemon(opponent).count();
    active_damage_doutcome(if own < theirs { base + extra } else { base })
}

/// Pheromosa - Prelude.
fn extra_damage_if_no_points(state: &State, base: u32, extra: u32) -> AttackOutcomes {
    let has_no_points = state.points[state.current_player] == 0;
    active_damage_doutcome(if has_no_points { base + extra } else { base })
}

/// Ting-Lu - Arrogant Impact.
fn no_damage_if_self_hp_at_most(state: &State, base: u32, threshold: u32) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    active_damage_doutcome(if attacker.get_remaining_hp() <= threshold {
        0
    } else {
        base
    })
}

/// Flutter Mane - Hexing Flight.
fn damage_only_if_moved_from_bench(state: &State, base: u32) -> AttackOutcomes {
    let moved = state
        .get_active(state.current_player)
        .moved_to_active_this_turn;
    active_damage_doutcome(if moved { base } else { 0 })
}

/// Galvantula's Electric Shock: discard every Energy from the attacker and inflict the listed
/// Special Conditions on the opponent's Active Pokémon.
fn self_discard_all_energy_and_inflict_status(
    damage: u32,
    conditions: Vec<StatusCondition>,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let active = state.get_active_mut(action.actor);
        let discarded = mem::take(&mut active.attached_energy);
        state.discard_energies[action.actor].extend(discarded);

        let opponent = (action.actor + 1) % 2;
        for condition in &conditions {
            state.apply_status_condition(opponent, 0, *condition);
        }
    })
}

/// Armaldo's Abyssal Drop: discard every Energy from the attacker, then let it choose a spot on
/// the opponent's board whose occupant is Knocked Out at the end of the opponent's next turn.
fn self_discard_all_energy_and_delayed_spot_knock_out() -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        let active = state.get_active_mut(action.actor);
        let discarded = mem::take(&mut active.attached_energy);
        state.discard_energies[action.actor].extend(discarded);

        let opponent = (action.actor + 1) % 2;
        let choices: Vec<SimpleAction> = state
            .enumerate_in_play_pokemon(opponent)
            .map(
                |(in_play_idx, _)| SimpleAction::ScheduleDelayedSpotKnockOut {
                    target_player: opponent,
                    target_in_play_idx: in_play_idx,
                },
            )
            .collect();
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

/// Jirachi's Doom Desire: discard every Energy from the attacker and mark the Defending Pokémon,
/// which is Knocked Out at the end of the opponent's next turn (see `hooks::on_end_turn`).
fn self_discard_all_energy_and_delayed_knock_out() -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        let to_discard = state.get_active(action.actor).attached_energy.clone();
        state.discard_from_active(action.actor, &to_discard);

        let opponent = (action.actor + 1) % 2;
        state.add_effect_to_in_play(opponent, 0, CardEffect::DelayedKnockOut, 1);
    })
}

/// Ultra Necrozma ex's Shoegaze: mill the top `count` cards of both decks.
fn discard_top_each_player_deck(damage: u32, count: usize) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        for player in [action.actor, (action.actor + 1) % 2] {
            for _ in 0..count {
                let Some(card) = state.decks[player].draw() else {
                    break;
                };
                state.discard_piles[player].push(card);
            }
        }
    })
}

/// True when the milled card satisfies the attack's bonus condition. Exactly one of
/// `trainer_type` / `energy_type` is set by the mapping.
fn milled_card_matches(
    card: &Card,
    trainer_type: &Option<TrainerType>,
    energy_type: Option<EnergyType>,
) -> bool {
    if let Some(wanted) = trainer_type {
        return matches!(card, Card::Trainer(trainer) if trainer.trainer_card_type == *wanted);
    }
    if let Some(wanted) = energy_type {
        // The milled card comes off the deck, so it is matched on its printed type.
        return card.is_type(wanted);
    }
    false
}

/// Pachirisu's Crackling Snap / Dugtrio's Cliff Crumbler: mill the top card of the attacker's own
/// deck; if it matches, the attack does `extra_damage` more.
///
/// The bonus is resolved deterministically off the current deck order, the same way
/// `SimpleAction::DrawCard` is: the engine models the deck as an ordered, known list rather than
/// as a distribution, so branching on a probability here would decorrelate the damage dealt from
/// the card actually milled within a single game.
fn discard_top_self_deck_extra_damage_if_match(
    state: &State,
    fixed_damage: u32,
    trainer_type: Option<TrainerType>,
    energy_type: Option<EnergyType>,
    extra_damage: u32,
) -> AttackOutcomes {
    let bonus = state.decks[state.current_player]
        .cards
        .first()
        .is_some_and(|card| milled_card_matches(card, &trainer_type, energy_type));

    let damage = if bonus {
        fixed_damage + extra_damage
    } else {
        fixed_damage
    };

    // Mill before damage so the discard pile (which other cards count) is settled first.
    AttackOutcomes::single(AttackOutcome::effect_then_damage(
        |_, state, action| {
            if let Some(card) = state.decks[action.actor].draw() {
                state.discard_piles[action.actor].push(card);
            }
        },
        vec![(damage, true, 0)],
    ))
}

/// Slowking's Litter: the player chooses how many (0..=`max_cards`) Pokémon Tool cards to discard
/// from hand; the attack does `damage_per_card` for each one. Each choice is a single action that
/// discards the cards and applies the resulting damage, so the damage is modified once.
fn discard_tools_from_hand_for_damage(
    state: &State,
    max_cards: usize,
    damage_per_card: u32,
) -> AttackOutcomes {
    let acting_player = state.current_player;
    let tools: Vec<Card> = state.hands[acting_player]
        .iter()
        .filter(|card| matches!(card, Card::Trainer(t) if t.trainer_card_type == TrainerType::Tool))
        .cloned()
        .collect();
    let affordable = max_cards.min(tools.len());

    AttackOutcomes::single_effect(move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        // "up to" — discarding nothing (and so dealing no damage) is always a legal choice.
        let mut choices: Vec<SimpleAction> = vec![SimpleAction::Noop];
        for count in 1..=affordable {
            for combo in generate_combinations(&tools, count) {
                choices.push(SimpleAction::DiscardOwnCardsThenDamage {
                    cards: combo,
                    damage: damage_per_card * count as u32,
                    target_player: opponent,
                    target_in_play_idx: 0,
                });
            }
        }
        state.move_generation_stack.push((action.actor, choices));
    })
}

/// Aipom's Imitate: draw until the attacker's hand is as large as the opponent's.
fn draw_until_hand_matches_opponent(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        while state.hands[action.actor].len() < state.hands[opponent].len() {
            let before = state.hands[action.actor].len();
            state.maybe_draw_card(action.actor);
            if state.hands[action.actor].len() == before {
                break; // empty deck, or the 10-card hand limit
            }
        }
    })
}

/// Bewear's Superpowered Hug: all heads Knocks Out the opponent's Active Pokémon (dealing exactly
/// its remaining HP, so the knockout goes through the normal scoring path).
fn all_heads_knock_out_opponent_active(num_coins: usize) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        if heads == num_coins {
            AttackOutcome::effect_only(|_, state, action| {
                let opponent = (action.actor + 1) % 2;
                let opponent_active = state.get_active_mut(opponent);
                let remaining_hp = opponent_active.get_remaining_hp();
                opponent_active.apply_damage(remaining_hp);
            })
        } else {
            AttackOutcome::noop()
        }
    })
}

/// Scream Tail's Shooing Shout: all heads sends the opponent's Active Pokémon (and everything
/// attached) to the discard pile without scoring a point, then makes them promote a replacement.
fn all_heads_discard_opponent_active(num_coins: usize) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        if heads == num_coins {
            AttackOutcome::effect_only(|_, state, action| {
                let opponent = (action.actor + 1) % 2;
                if state.in_play_pokemon[opponent][0].is_none() {
                    return;
                }
                state.discard_from_play(opponent, 0);
                state.trigger_promotion_or_declare_winner(opponent);
            })
        } else {
            AttackOutcome::noop()
        }
    })
}

/// Malamar's Evolution Jammer: stop the opponent evolving from hand during their next turn.
fn prevent_opponent_evolution_next_turn(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        state.add_turn_effect(TurnEffect::NoEvolutionFromHand { player: opponent }, 1);
    })
}

/// Druddigon's Giga Claw: all tails and the attack does nothing at all.
fn no_damage_if_all_tails(damage: u32, num_coins: usize) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        if heads == 0 {
            active_damage_outcome(0)
        } else {
            active_damage_outcome(damage)
        }
    })
}

fn copy_attack(
    _state: &State,
    source: &CopyAttackSource,
    require_attacker_energy_match: bool,
    coin_flip: bool,
) -> AttackOutcomes {
    let source = source.clone();
    let offer_copies = move |rng: &mut StdRng, state: &mut State, action: &Action| {
        let mut choices =
            copied_attack_choices(state, action.actor, &source, require_attacker_energy_match);
        if choices.is_empty() {
            return;
        }
        // Mew's Miraculous Memory picks the attack at random rather than letting the attacking
        // player choose, so collapse the candidates to a single forced choice here.
        if source.is_random() {
            let picked = choices.remove(rng.gen_range(0..choices.len()));
            choices = vec![picked];
        }
        state.move_generation_stack.push((action.actor, choices));
    };
    if coin_flip {
        // Mimikyu's Try to Imitate / Clefairy's Mini-Metronome: on tails nothing happens at all.
        AttackOutcomes::binary_coin(
            active_damage_effect_outcome(0, offer_copies),
            AttackOutcome::noop(),
        )
    } else {
        active_damage_effect_doutcome(0, offer_copies)
    }
}

fn copied_attack_choices(
    state: &State,
    acting_player: usize,
    source: &CopyAttackSource,
    require_attacker_energy_match: bool,
) -> Vec<SimpleAction> {
    let opponent = (acting_player + 1) % 2;
    match source {
        CopyAttackSource::OpponentActive => copied_attack_choices_from_slots(
            state,
            acting_player,
            opponent,
            iter::once(0),
            require_attacker_energy_match,
        ),
        CopyAttackSource::OpponentInPlay => copied_attack_choices_from_slots(
            state,
            acting_player,
            opponent,
            state
                .enumerate_in_play_pokemon(opponent)
                .map(|(idx, _)| idx),
            require_attacker_energy_match,
        ),
        CopyAttackSource::OwnBenchNonEx => copied_attack_choices_from_slots(
            state,
            acting_player,
            acting_player,
            state
                .enumerate_bench_pokemon(acting_player)
                .filter(|(_, pokemon)| !pokemon.card.is_ex())
                .map(|(idx, _)| idx),
            require_attacker_energy_match,
        ),
        CopyAttackSource::OpponentHandAndDeckRandom => copied_attack_choices_from_cards(
            state.hands[opponent]
                .iter()
                .chain(state.decks[opponent].cards.iter()),
        ),
    }
}

/// Collects every (non-copy) attack printed on the given cards. Used by Mew's Miraculous Memory,
/// whose source Pokémon are in the opponent's hand and deck rather than in play, so there is no
/// board slot (and no attacker Energy check) to reason about.
fn copied_attack_choices_from_cards<'a, I>(cards: I) -> Vec<SimpleAction>
where
    I: IntoIterator<Item = &'a Card>,
{
    let mut choices = Vec::new();
    for card in cards {
        for attack in card.get_attacks() {
            if is_copy_attack(&attack) {
                continue;
            }
            choices.push(SimpleAction::Attack(attack));
        }
    }
    choices
}

fn copied_attack_choices_from_slots<I>(
    state: &State,
    acting_player: usize,
    source_player: usize,
    source_slots: I,
    require_attacker_energy_match: bool,
) -> Vec<SimpleAction>
where
    I: IntoIterator<Item = usize>,
{
    let mut choices = Vec::new();
    for source_in_play_idx in source_slots {
        let Some(source) = state.in_play_pokemon[source_player][source_in_play_idx].as_ref() else {
            continue;
        };
        for attack in source.card.get_attacks() {
            if is_copy_attack(&attack) {
                continue;
            }
            // When the attacker must be able to pay for the copied attack (e.g. attacks that do
            // nothing without the necessary Energy), only offer affordable copies. Otherwise the
            // copy is free (e.g. Mew ex's Genome Hacking).
            if require_attacker_energy_match {
                let active = state.get_active(acting_player);
                let modified_cost = get_effective_attack_cost(&attack, state, acting_player);
                if !contains_energy(active, &modified_cost, state, acting_player) {
                    continue;
                }
            }
            choices.push(SimpleAction::Attack(attack));
        }
    }
    choices
}

fn is_copy_attack(attack: &Attack) -> bool {
    attack
        .effect
        .as_deref()
        .and_then(|effect_text| EFFECT_MECHANIC_MAP.get(effect_text))
        .is_some_and(|mechanic| matches!(mechanic, Mechanic::CopyAttack { .. }))
}

fn recoil_if_ko_attack(damage: u32, self_damage: u32) -> AttackOutcomes {
    // Damage is applied (with counterattacks) before this post-effect runs; knockouts are then
    // resolved by the shared resolution path after the effect.
    AttackOutcomes::single(active_damage_effect_outcome(
        damage,
        move |_, state, action| {
            let opponent = (action.actor + 1) % 2;

            // Check knockout status before any discard/promotion resolution happens.
            let opponent_ko = state.in_play_pokemon[opponent][0]
                .as_ref()
                .is_some_and(|p| p.is_knocked_out());

            // If the attack knocked out the opponent, Head Smash deals recoil to the attacker.
            if opponent_ko {
                let attacker = state.in_play_pokemon[action.actor][0]
                    .as_mut()
                    .expect("Attacker should still be present before knockout resolution");
                attacker.apply_damage(self_damage);
            }
        },
    ))
}

fn coinflip_no_effect(fixed_damage: u32) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_outcome(fixed_damage),
        active_damage_outcome(0),
    )
}

fn coinflip_extra_damage_attack(base_damage: u32, extra_damage: u32) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_outcome(base_damage + extra_damage),
        active_damage_outcome(base_damage),
    )
}

/// Used for attacks that deal damage and damage themselves only on tails.
fn coinflip_self_damage_attack(base_damage: u32, self_damage: u32) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_outcome(base_damage),
        active_damage_effect_outcome(base_damage, move |_, state, action| {
            let active = state.get_active_mut(action.actor);
            active.apply_damage(self_damage);
        }),
    )
}

fn discard_self_energy_per_heads_extra_damage_attack(
    state: &State,
    base_damage: u32,
    num_coins: usize,
    energy_type: EnergyType,
    damage_per_discarded_energy: u32,
) -> AttackOutcomes {
    // The amount of energy actually discardable (and therefore the damage) is known at forecast
    // time, since the attacker's energy does not change between forecast and resolution.
    let available = state
        .get_active(state.current_player)
        .attached_energy
        .clone();
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        let requested = vec![energy_type; heads];
        let mut remaining = available.clone();
        let mut actual = Vec::new();
        for energy in &requested {
            if let Some(pos) = remaining.iter().position(|e| e == energy) {
                remaining.swap_remove(pos);
                actual.push(*energy);
            }
        }
        let damage = base_damage + (actual.len() as u32 * damage_per_discarded_energy);
        AttackOutcome::effect_then_damage(
            move |_, state, action| {
                if !actual.is_empty() {
                    state.discard_from_active(action.actor, &actual);
                }
            },
            vec![(damage, true, 0)],
        )
    })
}

fn both_heads_bonus_damage_attack(base_damage: u32, extra_damage: u32) -> AttackOutcomes {
    AttackOutcomes::from_coin_branches(vec![
        (
            0.25,
            active_damage_outcome(base_damage + extra_damage),
            vec![CoinSeq(vec![true, true])],
        ),
        (
            0.75,
            active_damage_outcome(base_damage),
            vec![
                CoinSeq(vec![true, false]),
                CoinSeq(vec![false, true]),
                CoinSeq(vec![false, false]),
            ],
        ),
    ])
}

fn celebi_powerful_bloom(state: &State) -> AttackOutcomes {
    let active_pokemon = state.get_active(state.current_player);
    let total_energy = active_pokemon.attached_energy.len();

    if total_energy == 0 {
        // No energy attached, no coins to flip
        return AttackOutcomes::single(active_damage_outcome(0));
    }

    AttackOutcomes::binomial_by_heads(total_energy, move |heads| {
        active_damage_outcome((heads as u32) * 50)
    })
}

fn coin_flip_per_specific_energy_type(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    include_fixed_damage: bool,
    damage_per_heads: u32,
) -> AttackOutcomes {
    let active_pokemon = state.get_active(state.current_player);
    let energy_count = active_pokemon
        .attached_energy
        .iter()
        .filter(|&&e| e == energy_type)
        .count();

    let base_damage = if include_fixed_damage { base_damage } else { 0 };

    AttackOutcomes::binomial_by_heads(energy_count, move |heads| {
        active_damage_outcome(base_damage + (heads as u32) * damage_per_heads)
    })
}

fn mega_kangaskhan_ex_double_punching_family(attack: &Attack) -> AttackOutcomes {
    active_damage_effect_doutcome(attack.fixed_damage, |_, state, action| {
        // Force Handle K.O., to maybe .insert(0 promotions to the move_generation_stack
        let attacking_ref = (action.actor, 0);
        let is_from_active_attack = true;
        handle_knockouts(state, attacking_ref, is_from_active_attack);

        // .insert(0 damage to purposely do after the K.O. promotions
        let opponent = (action.actor + 1) % 2;
        let targets = vec![(40, opponent, 0)];
        state.move_generation_stack.insert(
            0,
            (
                action.actor,
                vec![SimpleAction::ApplyDamage {
                    attacking_ref,
                    targets,
                    is_from_active_attack: true,
                }],
            ),
        )
    })
}

/// For Magikarp's Waterfall Evolution: Put a random card from your deck that evolves from this Pokémon onto this Pokémon to evolve it.
fn waterfall_evolution(state: &State) -> AttackOutcomes {
    let active_pokemon = state.get_active(state.current_player);

    // Find all cards in deck that can evolve from the active Pokemon
    let evolution_cards: Vec<Card> = state.decks[state.current_player]
        .cards
        .iter()
        .filter(|card| can_evolve_into(card, active_pokemon))
        .cloned()
        .collect();
    if evolution_cards.is_empty() {
        // No evolution cards in deck, just shuffle
        return AttackOutcomes::single_effect(|rng, state, action| {
            state.decks[action.actor].shuffle(false, rng);
        });
    }

    // Generate outcomes for each possible evolution card
    let num_evolution_cards = evolution_cards.len();
    let probabilities = vec![1.0 / (num_evolution_cards as f64); num_evolution_cards];
    let mut outcomes: Vec<AttackOutcome> = vec![];
    for evolution_card in evolution_cards {
        outcomes.push(AttackOutcome::effect_only(move |rng, state, action| {
            // Evolve the active Pokemon (position 0) using the centralized logic
            apply_evolve(action.actor, state, &evolution_card, 0, true);

            // Shuffle the deck
            state.decks[action.actor].shuffle(false, rng);
        }));
    }

    AttackOutcomes::from_parts(probabilities, outcomes)
}

/// For Manaphy's Oceanic Gift / Carbink's Glittering Gift: Choose 2 benched Pokémon and attach
/// an Energy of the given type to each
fn attach_energy_to_two_benched(energy_type: EnergyType) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        let benched_pokemon: Vec<usize> = state
            .enumerate_bench_pokemon(action.actor)
            .map(|(idx, _)| idx)
            .collect();

        let mut choices = Vec::new();
        if benched_pokemon.len() == 1 {
            // Only 1 benched Pokémon, can only choose that one
            choices.push(SimpleAction::Attach {
                attachments: vec![(1, energy_type, benched_pokemon[0])],
                is_turn_energy: false,
            });
        } else if benched_pokemon.len() >= 2 {
            // 2 or more benched Pokémon: must choose exactly 2
            // Generate all combinations of choosing 2 benched Pokémon
            for i in 0..benched_pokemon.len() {
                for j in (i + 1)..benched_pokemon.len() {
                    choices.push(SimpleAction::Attach {
                        attachments: vec![
                            (1, energy_type, benched_pokemon[i]),
                            (1, energy_type, benched_pokemon[j]),
                        ],
                        is_turn_energy: false,
                    });
                }
            }
        }
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn palkia_dimensional_storm(state: &State) -> AttackOutcomes {
    // This attack does 150 damage to Active, and 20 to every bench pokemon
    // it then also discards 3 energies. This is deterministic
    let targets: Vec<(u32, bool, usize)> = state
        .enumerate_bench_pokemon((state.current_player + 1) % 2)
        .map(|(idx, _)| (20, true, idx))
        .chain(iter::once((150, true, 0))) // Add active Pokémon directly
        .collect();
    damage_effect_doutcome(targets, |_, state, action| {
        discard_requested_energy_from_active_best_effort(
            state,
            action.actor,
            &[EnergyType::Water; 3],
        );
    })
}

fn coin_flips_attach_energy_to_typed_bench(
    num_coins: usize,
    energy_type: EnergyType,
) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        active_damage_effect_outcome(0, move |_, state, action| {
            if heads == 0 {
                return;
            }

            // Collect eligible Pokémon using both printed and ability-granted types.
            let mut bench_idx = Vec::new();
            for (in_play_idx, pokemon) in state.enumerate_bench_pokemon(action.actor) {
                if pokemon.is_type(energy_type) {
                    bench_idx.push(in_play_idx);
                }
            }

            if bench_idx.is_empty() {
                return;
            }

            let all_choices = generate_energy_distributions(&bench_idx, heads, energy_type);
            if !all_choices.is_empty() {
                state
                    .move_generation_stack
                    .push((action.actor, all_choices));
            }
        })
    })
}

/// Team Rocket's Moltres ex's Heat Charged: flip `num_coins` coins and attach `energy_type`
/// Energy from the Energy Zone to the attacking Pokémon itself, once per heads.
fn coin_flips_attach_energy_to_self(num_coins: usize, energy_type: EnergyType) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        active_damage_effect_outcome(0, move |_, state, action| {
            if heads > 0 {
                state.attach_energy_from_zone(action.actor, 0, energy_type, heads as u32, false);
            }
        })
    })
}

fn charge_energy_any_way_to_type(
    damage: u32,
    energy_type: EnergyType,
    count: usize,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let target_indices = collect_in_play_indices_by_type(state, action.actor, energy_type);
        let choices = energy_any_way_choices(&target_indices, energy_type, count);
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn move_all_energy_type_to_bench(
    state: &State,
    attack: &Attack,
    energy_type: EnergyType,
) -> AttackOutcomes {
    // Count how many of the specified energy type the active Pokemon has
    let active = state.get_active(state.current_player);
    let energy_count = active
        .attached_energy
        .iter()
        .filter(|&&e| e == energy_type)
        .count();

    if energy_count == 0 {
        // No energy of this type, just do damage
        return active_damage_doutcome(attack.fixed_damage);
    }

    // Generate move actions for each benched Pokemon
    let bench_pokemon: Vec<usize> = state
        .enumerate_bench_pokemon(state.current_player)
        .map(|(idx, _)| idx)
        .collect();

    if bench_pokemon.is_empty() {
        // No bench Pokemon, can't move energy, just do damage
        return active_damage_doutcome(attack.fixed_damage);
    }

    active_damage_effect_doutcome(attack.fixed_damage, move |_, state, action| {
        // Collect bench Pokemon
        let bench_pokemon: Vec<usize> = state
            .enumerate_bench_pokemon(action.actor)
            .map(|(idx, _)| idx)
            .collect();

        if bench_pokemon.is_empty() {
            return; // No bench Pokemon
        }

        // Count how many energies of this type are on the active Pokemon
        let active = &state.in_play_pokemon[action.actor][0]
            .as_ref()
            .expect("Active should be there");
        let energy_count = active
            .attached_energy
            .iter()
            .filter(|&&e| e == energy_type)
            .count() as u32;

        if energy_count > 0 {
            // Create one bulk MoveEnergy action per bench Pokemon
            let choices: Vec<SimpleAction> = bench_pokemon
                .iter()
                .map(|&to_idx| SimpleAction::MoveEnergy {
                    from_in_play_idx: 0,
                    to_in_play_idx: to_idx,
                    energy_type,
                    amount: energy_count,
                })
                .collect();
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn move_fixed_energy_type_to_bench(
    state: &State,
    attack: &Attack,
    energy_type: EnergyType,
    amount: u32,
) -> AttackOutcomes {
    let active = state.get_active(state.current_player);
    let energy_count = active
        .attached_energy
        .iter()
        .filter(|&&e| e == energy_type)
        .count() as u32;

    if energy_count < amount
        || state
            .enumerate_bench_pokemon(state.current_player)
            .next()
            .is_none()
    {
        return active_damage_doutcome(attack.fixed_damage);
    }

    active_damage_effect_doutcome(attack.fixed_damage, move |_, state, action| {
        let active = state.in_play_pokemon[action.actor][0]
            .as_ref()
            .expect("Active should be there");
        let energy_count = active
            .attached_energy
            .iter()
            .filter(|&&e| e == energy_type)
            .count() as u32;

        if energy_count < amount {
            return;
        }

        let choices: Vec<SimpleAction> = state
            .enumerate_bench_pokemon(action.actor)
            .map(|(to_idx, _)| SimpleAction::MoveEnergy {
                from_in_play_idx: 0,
                to_in_play_idx: to_idx,
                energy_type,
                amount,
            })
            .collect();

        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn generate_energy_distributions(
    bench_idx: &[usize],
    heads: usize,
    energy_type: EnergyType,
) -> Vec<SimpleAction> {
    let mut all_choices = Vec::new();

    // Generate all possible ways to distribute the energy
    let mut distributions = Vec::new();
    generate_distributions(
        bench_idx,
        heads,
        0,
        &mut vec![0; bench_idx.len()],
        &mut distributions,
    );

    // Convert each distribution into an Attach action
    for dist in distributions {
        let mut attachments = Vec::new();
        for (i, &pokemon_idx) in bench_idx.iter().enumerate() {
            if dist[i] > 0 {
                attachments.push((dist[i] as u32, energy_type, pokemon_idx));
            }
        }
        all_choices.push(SimpleAction::Attach {
            attachments,
            is_turn_energy: false,
        });
    }

    all_choices
}

/// Raboot - Jumping Coach: extra coins for the named attack, once per Pokémon with the ability.
fn extra_coins_from_abilities(state: &State, attack: &Attack) -> usize {
    state
        .enumerate_in_play_pokemon(state.current_player)
        .filter_map(|(_, pokemon)| match pokemon.ability_mechanic() {
            Some(AbilityMechanic::FlipMoreCoinsForNamedAttack {
                attack_title,
                extra_coins,
            }) if *attack_title == attack.title => Some(*extra_coins),
            _ => None,
        })
        .sum()
}

fn damage_for_each_heads_attack(
    include_fixed_damage: bool,
    damage_per_head: u32,
    num_coins: usize,
    attack: &Attack,
    state: &State,
) -> AttackOutcomes {
    let num_coins = num_coins + extra_coins_from_abilities(state, attack);
    let fixed_damage = if include_fixed_damage {
        attack.fixed_damage
    } else {
        0
    };
    AttackOutcomes::binomial_by_heads(num_coins, move |heads_count| {
        active_damage_outcome(fixed_damage + damage_per_head * heads_count as u32)
    })
}

fn damage_for_each_heads_self_status_attack(
    num_coins: usize,
    damage_per_head: u32,
    status: StatusCondition,
) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        active_damage_effect_outcome(heads as u32 * damage_per_head, move |_, state, action| {
            state.apply_status_condition(action.actor, 0, status);
        })
    })
}

fn damage_for_each_heads_with_tool_boost_attack(
    state: &State,
    num_coins: usize,
    damage_per_head: u32,
    boosted_num_coins: usize,
    tool: CardId,
) -> AttackOutcomes {
    let active = state.get_active(state.current_player);
    let num_coins = if has_tool(active, tool) {
        boosted_num_coins
    } else {
        num_coins
    };
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        active_damage_outcome(heads as u32 * damage_per_head)
    })
}

/// Croagunk / Toxicroak: flip one coin per Pokémon the attacker has in play, dealing
/// `damage_per_head` per heads.
fn coin_flip_per_pokemon_in_play_attack(state: &State, damage_per_head: u32) -> AttackOutcomes {
    let num_coins = state
        .enumerate_in_play_pokemon(state.current_player)
        .count();
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        active_damage_outcome(heads as u32 * damage_per_head)
    })
}

/// Deal damage and attach energy to a pokemon of choice in the bench.
pub(crate) fn energy_bench_attack(
    energies: Vec<EnergyType>,
    target_benched_type: Option<EnergyType>,
    state: &State,
    attack: &Attack,
) -> AttackOutcomes {
    let choices = state
        .enumerate_bench_pokemon(state.current_player)
        .filter(|(_, played_card)| {
            target_benched_type.is_none_or(|energy| played_card.is_type(energy))
        })
        .map(|(in_play_idx, _)| SimpleAction::Attach {
            attachments: energies
                .iter()
                .map(|&energy| (1, energy, in_play_idx))
                .collect(),
            is_turn_energy: false,
        })
        .collect::<Vec<_>>();
    active_damage_effect_doutcome(attack.fixed_damage, move |_, state, action| {
        if choices.is_empty() {
            return; // do nothing, since we use common_attack_mutation, turn should end, and no damage applied.
        }
        state
            .move_generation_stack
            .push((action.actor, choices.clone()));
    })
}

/// Ho-Oh ex's Phoenix Turbo: deal `damage`, then attach each Energy in `energies` to your Benched
/// Basic Pokémon "in any way you like". Each Energy is placed independently (all on one Pokémon is
/// allowed), fossils count as Basic (`get_stage == 0`), and if there is no Benched Basic Pokémon
/// the Energy fizzles — the damage is always dealt.
fn attach_energies_any_way_to_benched_basic(
    damage: u32,
    energies: Vec<EnergyType>,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let basic_indices = state
            .enumerate_bench_pokemon(action.actor)
            .filter(|(_, pokemon)| get_stage(pokemon) == 0)
            .map(|(in_play_idx, _)| in_play_idx)
            .collect::<Vec<_>>();
        if basic_indices.is_empty() {
            return; // No Benched Basic Pokémon; the Energy fizzles (damage already applied).
        }
        let mut choices = Vec::new();
        distribute_energies_across_basics(&basic_indices, &energies, &mut Vec::new(), &mut choices);
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

/// Recursively enumerate every way to attach `energies[assigned.len()..]` to `basic_indices`, one
/// Energy at a time, producing one `Attach` action per full distribution.
fn distribute_energies_across_basics(
    basic_indices: &[usize],
    energies: &[EnergyType],
    assigned: &mut Vec<(u32, EnergyType, usize)>,
    out: &mut Vec<SimpleAction>,
) {
    match energies.split_first() {
        None => out.push(SimpleAction::Attach {
            attachments: assigned.clone(),
            is_turn_energy: false,
        }),
        Some((&energy, rest)) => {
            for &in_play_idx in basic_indices {
                assigned.push((1, energy, in_play_idx));
                distribute_energies_across_basics(basic_indices, rest, assigned, out);
                assigned.pop();
            }
        }
    }
}

/// Used for attacks that on heads deal extra damage, on tails deal self damage.
fn extra_or_self_damage_attack(
    base_damage: u32,
    extra_damage: u32,
    self_damage: u32,
) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_outcome(base_damage + extra_damage),
        active_damage_effect_outcome(base_damage, move |_, state, action| {
            let active = state.get_active_mut(action.actor);
            active.apply_damage(self_damage);
        }),
    )
}

/// Delibird – Present: heads deals `damage` to the opponent's Active, tails heals `heal` from it.
fn coin_flip_damage_or_heal_opponent_attack(damage: u32, heal: u32) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_outcome(damage),
        AttackOutcome::effect_only(move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            state.get_active_mut(opponent).heal(heal);
        }),
    )
}

/// Deal damage, then let the player choose which Special Condition to inflict on the
/// opponent's Active Pokémon (e.g. Dustox's Select Powder).
fn damage_and_choose_status_attack(damage: u32, options: Vec<StatusCondition>) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let choices: Vec<SimpleAction> = options
            .iter()
            .map(|condition| SimpleAction::ApplyStatusToOpponentActive {
                condition: *condition,
            })
            .collect();
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn damage_chance_status_attack(damage: u32, status: StatusCondition) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, build_status_effect(status)),
        active_damage_outcome(damage),
    )
}

/// Drampa's Dragon Breath: on tails this attack does nothing (no damage at all); on heads deal
/// the attack's fixed damage and inflict `status` on the opponent's Active.
fn coin_flip_no_damage_or_status_attack(damage: u32, status: StatusCondition) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, build_status_effect(status)),
        active_damage_outcome(0),
    )
}

/// Lanturn ex – Flash Cannon: heads inflicts `heads_status`, tails inflicts `tails_status`,
/// both on the opponent's Active.
fn coin_flip_status_outcome_attack(
    damage: u32,
    heads_status: StatusCondition,
    tails_status: StatusCondition,
) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, build_status_effect(heads_status)),
        active_damage_effect_outcome(damage, build_status_effect(tails_status)),
    )
}

/// Tentacruel – Tentacle Dance / Drapion / Amoonguss: heads inflicts ALL of `conditions` on
/// the opponent's Active.
fn damage_chance_multiple_status_attack(
    damage: u32,
    conditions: Vec<StatusCondition>,
) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            for &status in &conditions {
                state.apply_status_condition(opponent, 0, status);
            }
        }),
        active_damage_outcome(damage),
    )
}

/// Psyduck – Confusion Wave: heads inflicts `status` on the opponent's Active, tails inflicts
/// it on the attacker itself.
fn coin_flip_status_self_or_opponent_attack(
    damage: u32,
    status: StatusCondition,
) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, build_status_effect(status)),
        active_damage_effect_outcome(damage, move |_, state, action| {
            state.apply_status_condition(action.actor, 0, status);
        }),
    )
}

/// For attacks that do damage based on benched Pokemon count (new Mechanic-based approach).
fn bench_count_damage_attack(
    state: &State,
    base_damage: u32,
    include_base_damage: bool,
    damage_per: u32,
    energy_type: Option<EnergyType>,
    bench_side: &BenchSide,
) -> AttackOutcomes {
    let current_player = state.current_player;
    let opponent = (current_player + 1) % 2;

    let players = match bench_side {
        BenchSide::YourBench => vec![current_player],
        BenchSide::OpponentBench => vec![opponent],
        BenchSide::BothBenches => vec![current_player, opponent],
    };

    let bench_count = players
        .iter()
        .flat_map(|&player| state.enumerate_bench_pokemon(player))
        .filter(|(_, pokemon)| energy_type.is_none_or(|energy| pokemon.is_type(energy)))
        .count() as u32;

    let total_damage = if include_base_damage {
        base_damage + damage_per * bench_count
    } else {
        damage_per * bench_count
    };
    active_damage_doutcome(total_damage)
}

fn evolution_bench_count_damage_attack(
    state: &State,
    base_damage: u32,
    include_base_damage: bool,
    damage_per: u32,
) -> AttackOutcomes {
    let current_player = state.current_player;
    let evolution_count = state
        .enumerate_bench_pokemon(current_player)
        .filter(|(_, pokemon)| {
            if let Card::Pokemon(pokemon_card) = &pokemon.card {
                pokemon_card.stage > 0
            } else {
                false
            }
        })
        .count() as u32;

    let total_damage = if include_base_damage {
        base_damage + damage_per * evolution_count
    } else {
        damage_per * evolution_count
    };
    active_damage_doutcome(total_damage)
}

fn damage_per_own_pokemon_with_attack_name(
    state: &State,
    attack_name: &str,
    damage_per: u32,
) -> AttackOutcomes {
    let player = state.current_player;
    let has_attack = |card: &Card| {
        if let Card::Pokemon(p) = card {
            p.attacks.iter().any(|a| a.title == attack_name)
        } else {
            false
        }
    };
    let in_play_count = state
        .enumerate_in_play_pokemon(player)
        .filter(|(_, played)| has_attack(&played.card))
        .count() as u32;
    let in_hand_count = state.hands[player]
        .iter()
        .filter(|card| has_attack(card))
        .count() as u32;
    active_damage_doutcome(damage_per * (in_play_count + in_hand_count))
}

fn also_choice_bench_damage(
    state: &State,
    opponent: bool,
    active_damage: u32,
    bench_damage: u32,
) -> AttackOutcomes {
    let opponent_player = (state.current_player + 1) % 2;
    let bench_target = if opponent {
        opponent_player
    } else {
        state.current_player
    };
    let choices: Vec<_> = state
        .enumerate_bench_pokemon(bench_target)
        .map(|(in_play_idx, _)| {
            let targets = vec![
                (active_damage, opponent_player, 0),
                (bench_damage, bench_target, in_play_idx),
            ];
            SimpleAction::ApplyDamage {
                attacking_ref: (state.current_player, 0),
                targets,
                is_from_active_attack: true,
            }
        })
        .collect();

    // "This attack ALSO does X to 1 of ... Benched Pokémon": with no eligible Benched target the
    // bonus simply fizzles, but the attack's own damage to the Defending Pokémon still happens.
    if choices.is_empty() {
        return active_damage_doutcome(active_damage);
    }

    AttackOutcomes::single_effect(move |_, state, action| {
        state
            .move_generation_stack
            .push((action.actor, choices.clone()));
    })
}

/// Team Rocket's Zapdos ex's Thunderclaw: like `also_choice_bench_damage`, but the bench choice
/// is restricted to `opponent`'s Benched Pokémon that already have damage on them.
fn also_choice_bench_damage_if_damaged(
    state: &State,
    opponent: bool,
    active_damage: u32,
    bench_damage: u32,
) -> AttackOutcomes {
    let opponent_player = (state.current_player + 1) % 2;
    let bench_target = if opponent {
        opponent_player
    } else {
        state.current_player
    };
    let choices: Vec<_> = state
        .enumerate_bench_pokemon(bench_target)
        .filter(|(_, pokemon)| pokemon.is_damaged())
        .map(|(in_play_idx, _)| {
            let targets = vec![
                (active_damage, opponent_player, 0),
                (bench_damage, bench_target, in_play_idx),
            ];
            SimpleAction::ApplyDamage {
                attacking_ref: (state.current_player, 0),
                targets,
                is_from_active_attack: true,
            }
        })
        .collect();

    // "This attack ALSO does X to 1 of ... Benched Pokémon that has damage on it": with no
    // damaged Benched target the bonus simply fizzles, but the attack's own damage to the
    // Defending Pokémon still happens.
    if choices.is_empty() {
        return active_damage_doutcome(active_damage);
    }

    AttackOutcomes::single_effect(move |_, state, action| {
        state
            .move_generation_stack
            .push((action.actor, choices.clone()));
    })
}

/// Toxtricity ex's Damaging Spark: like `also_bench_damage`, but applies to EVERY one of
/// `opponent`'s Benched Pokémon that already has damage on it, rather than every benched Pokémon
/// (optionally filtered by whether it has Energy attached).
fn also_bench_damage_if_damaged(
    state: &State,
    opponent: bool,
    active_damage: u32,
    bench_damage: u32,
) -> AttackOutcomes {
    let player = if opponent {
        (state.current_player + 1) % 2
    } else {
        state.current_player
    };
    let mut targets: Vec<(u32, bool, usize)> = state
        .enumerate_bench_pokemon(player)
        .filter(|(_, pokemon)| pokemon.is_damaged())
        .map(|(idx, _)| (bench_damage, opponent, idx))
        .collect();
    targets.push((active_damage, true, 0)); // Opponent's Active Pokémon is always index 0
    damage_effect_doutcome(targets, |_, _, _| {})
}

fn self_charge_active_from_energies(damage: u32, energies: Vec<EnergyType>) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        for energy in &energies {
            if state.in_play_pokemon[action.actor][0].is_none() {
                continue; // probably K.O.d from Jolteon Ex in first loop
            }

            state.attach_energy_from_zone(action.actor, 0, *energy, 1, false);
        }
    })
}

fn coin_flip_self_charge_active(damage: u32, energies: Vec<EnergyType>) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, move |_, state, action| {
            for energy in &energies {
                if state.in_play_pokemon[action.actor][0].is_none() {
                    continue;
                }

                state.attach_energy_from_zone(action.actor, 0, *energy, 1, false);
            }
        }),
        active_damage_outcome(damage),
    )
}

/// Used for attacks that can go directly to bench.
/// It will queue (via move_generation_stack) for the user to choose a pokemon to damage.
fn direct_damage(damage: u32, bench_only: bool) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        push_direct_damage_choices(state, action, damage, bench_only);
    })
}

/// Gigalith ex - Megaton Cannon: direct damage to a chosen opponent Pokémon, plus a card effect
/// left on the attacking Pokémon (e.g. "During your next turn, this Pokémon can't attack.").
fn direct_damage_and_self_card_effect(
    damage: u32,
    bench_only: bool,
    effect: CardEffect,
    duration: u8,
) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        state
            .get_active_mut(action.actor)
            .add_effect(effect.clone(), duration);
        push_direct_damage_choices(state, action, damage, bench_only);
    })
}

/// Queue the "pick which of your opponent's Pokémon takes the damage" decision.
fn push_direct_damage_choices(state: &mut State, action: &Action, damage: u32, bench_only: bool) {
    let opponent = (action.actor + 1) % 2;
    let choices: Vec<SimpleAction> = state
        .enumerate_in_play_pokemon(opponent)
        .filter(|(in_play_idx, _)| !bench_only || *in_play_idx != 0)
        .map(|(in_play_idx, _)| SimpleAction::ApplyDamage {
            attacking_ref: (action.actor, 0),
            targets: vec![(damage, opponent, in_play_idx)],
            is_from_active_attack: true,
        })
        .collect();
    if choices.is_empty() {
        return; // do nothing, since we use common_attack_mutation, turn should end, and no damage applied.
    }
    state.move_generation_stack.push((action.actor, choices));
}

fn delayed_spot_damage(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let mut choices = Vec::new();
        for (in_play_idx, _) in state.enumerate_in_play_pokemon(opponent) {
            choices.push(SimpleAction::ScheduleDelayedSpotDamage {
                target_player: opponent,
                target_in_play_idx: in_play_idx,
                amount: damage,
            });
        }
        if choices.is_empty() {
            return;
        }
        state.move_generation_stack.push((action.actor, choices));
    })
}

/// For attacks that can target opponent's Pokémon that have damage on them.
/// e.g. Decidueye ex's Pierce the Pain
fn direct_damage_if_damaged(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let mut choices = Vec::new();
        for (in_play_idx, pokemon) in state.enumerate_in_play_pokemon(opponent) {
            // Only add as a target if the Pokémon has damage (remaining_hp < total_hp)
            if pokemon.is_damaged() {
                choices.push(SimpleAction::ApplyDamage {
                    attacking_ref: (action.actor, 0),
                    targets: vec![(damage, opponent, in_play_idx)],
                    is_from_active_attack: true,
                });
            }
        }
        if choices.is_empty() {
            return; // No valid targets - no damage applied
        }
        state.move_generation_stack.push((action.actor, choices));
    })
}

fn discard_all_energy_of_type_then_damage_any_opponent_pokemon(
    energy_type: EnergyType,
    damage: u32,
) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        // Count and discard all matching energy from the attacking Pokémon.
        let active = state.get_active(action.actor);
        let matching_count = active
            .attached_energy
            .iter()
            .filter(|e| **e == energy_type)
            .count();
        let to_discard = vec![energy_type; matching_count];
        state.discard_from_active(action.actor, &to_discard);

        // Create choices for which opponent's Pokémon to damage
        let opponent = (action.actor + 1) % 2;
        let mut choices = Vec::new();
        for (in_play_idx, _) in state.enumerate_in_play_pokemon(opponent) {
            choices.push(SimpleAction::ApplyDamage {
                attacking_ref: (action.actor, 0),
                targets: vec![(damage, opponent, in_play_idx)],
                is_from_active_attack: true,
            });
        }
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn available_requested_energy_to_discard(
    active: &PlayedCard,
    requested: &[EnergyType],
) -> Vec<EnergyType> {
    let mut remaining = active.attached_energy.clone();
    let mut actual = Vec::new();
    for energy in requested {
        if let Some(pos) = remaining.iter().position(|e| *e == *energy) {
            remaining.swap_remove(pos);
            actual.push(*energy);
        }
    }
    actual
}

fn discard_requested_energy_from_active_best_effort(
    state: &mut State,
    actor: usize,
    requested: &[EnergyType],
) {
    let actual = {
        let active = state.get_active(actor);
        available_requested_energy_to_discard(active, requested)
    };
    if !actual.is_empty() {
        state.discard_from_active(actor, &actual);
    }
}

/// Discard energy from the active (attacking) Pokémon.
fn self_energy_discard_attack(fixed_damage: u32, to_discard: Vec<EnergyType>) -> AttackOutcomes {
    active_damage_effect_doutcome(fixed_damage, move |_, state, action| {
        discard_requested_energy_from_active_best_effort(state, action.actor, &to_discard);
    })
}

fn self_discard_energy_and_inflict_status(
    fixed_damage: u32,
    to_discard: Vec<EnergyType>,
    conditions: Vec<StatusCondition>,
) -> AttackOutcomes {
    active_damage_effect_doutcome(fixed_damage, move |_, state, action| {
        discard_requested_energy_from_active_best_effort(state, action.actor, &to_discard);

        let opponent = (action.actor + 1) % 2;
        for condition in &conditions {
            state.apply_status_condition(opponent, 0, *condition);
        }
    })
}

fn self_discard_energy_and_card_effect(
    fixed_damage: u32,
    to_discard: Vec<EnergyType>,
    effect: CardEffect,
    duration: u8,
) -> AttackOutcomes {
    active_damage_effect_doutcome(fixed_damage, move |_, state, action| {
        discard_requested_energy_from_active_best_effort(state, action.actor, &to_discard);
        state
            .get_active_mut(action.actor)
            .add_effect(effect.clone(), duration);
    })
}

/// Gouging Fire's Scorching Interruption: discard `count` random Energy from the attacking
/// Pokémon, then leave a `CardEffect` on it.
fn self_discard_random_energy_and_card_effect(
    fixed_damage: u32,
    count: usize,
    effect: CardEffect,
    duration: u8,
) -> AttackOutcomes {
    active_damage_effect_doutcome(fixed_damage, move |rng, state, action| {
        let active = state.get_active(action.actor);
        let mut to_discard = Vec::new();
        let mut remaining = active.attached_energy.clone();
        for _ in 0..count {
            if remaining.is_empty() {
                break;
            }
            let idx = rng.gen_range(0..remaining.len());
            to_discard.push(remaining.swap_remove(idx));
        }
        if !to_discard.is_empty() {
            state.discard_from_active(action.actor, &to_discard);
        }
        state
            .get_active_mut(action.actor)
            .add_effect(effect.clone(), duration);
    })
}

/// For attacks that deal damage and discard random energy from opponent's active Pokémon
fn damage_and_discard_energy(damage: u32, discard_count: usize) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        discard_random_energy_from_opponent_active(rng, state, action.actor, discard_count);
    })
}

/// Flip `num_coins` coins and discard a random Energy from the opponent's Active Pokémon for
/// each heads (e.g. Pidgeot's Twister). On all tails the attack does nothing — including no
/// damage — so that branch is a no-op outcome.
fn coin_flips_discard_energy_or_nothing(damage: u32, num_coins: usize) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        if heads == 0 {
            return AttackOutcome::noop();
        }
        active_damage_effect_outcome(damage, move |rng, state, action| {
            discard_random_energy_from_opponent_active(rng, state, action.actor, heads);
        })
    })
}

/// Flip `num_coins` coins and discard a random Energy from the opponent's Active Pokémon for
/// each heads (e.g. Maushold's Triple Gnawing). On all tails the attack does damage.
fn coin_flips_discard_energy_from_opponent_active(damage: u32, num_coins: usize) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        active_damage_effect_outcome(damage, move |rng, state, action| {
            discard_random_energy_from_opponent_active(rng, state, action.actor, heads);
        })
    })
}

/// Discards Energy from `player`'s Active Pokémon as an effect of the current attack. Discarding
/// is an effect "done to" that Pokémon, so Clear Veil / Crystal Body on the opponent's Active
/// prevent it (the attacker's own Active is never shielded from its own attack).
fn discard_from_opponent_active(state: &mut State, player: usize, to_discard: &[EnergyType]) {
    if state.is_shielded_from_opponent_attack_effects(player, 0) {
        trace!("Clear Veil / Crystal Body: Preventing Energy discard from the opponent's attack");
        return;
    }
    state.discard_from_active(player, to_discard);
}

fn discard_random_energy_from_opponent_active(
    rng: &mut StdRng,
    state: &mut State,
    actor: usize,
    discard_count: usize,
) {
    let opponent = (actor + 1) % 2;
    let mut to_discard = Vec::new();
    let mut remaining = state.get_active(opponent).attached_energy.clone();

    for _ in 0..discard_count {
        if remaining.is_empty() {
            break; // No more energy to discard
        }

        let energy_count = remaining.len();
        let rand_idx = rng.gen_range(0..energy_count);
        to_discard.push(remaining.swap_remove(rand_idx));
    }

    if !to_discard.is_empty() {
        discard_from_opponent_active(state, opponent, &to_discard);
    }
}

fn discard_opponent_active_tools_before_damage(damage: u32) -> AttackOutcomes {
    // The tool is discarded before damage is applied so that damage modifiers (e.g. weakness,
    // HP-based effects) see the post-discard board.
    AttackOutcomes::single(AttackOutcome::effect_then_damage(
        move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            if state.in_play_pokemon[opponent][0].is_some() {
                state.discard_all_tools(opponent, 0);
            }
        },
        vec![(damage, true, 0)],
    ))
}

fn discard_top_self_deck(damage: u32, count: usize) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        for _ in 0..count {
            if let Some(card) = state.decks[action.actor].draw() {
                state.discard_piles[action.actor].push(card);
            }
        }
    })
}

fn tiered_coin_flip_damage(
    fixed_damage: u32,
    num_coins: usize,
    extra_damage_by_heads: Vec<u32>,
) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        let extra = extra_damage_by_heads.get(heads).copied().unwrap_or(0);
        active_damage_outcome(fixed_damage + extra)
    })
}

/// For attacks that deal damage and discard cards from the top of opponent's deck
fn damage_and_discard_opponent_deck(damage: u32, discard_count: usize) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        discard_top_opponent_deck(state, action.actor, discard_count);
    })
}

/// Flip a coin until tails, discarding the top card of the opponent's deck for each heads
/// (e.g. Coalossal's Mountain Crush). Truncated at 8 heads like the other flip-until-tails
/// attacks, to keep the probability space manageable.
fn flip_until_tails_discard_opponent_deck(damage: u32) -> AttackOutcomes {
    AttackOutcomes::geometric_until_tails(8, move |heads| {
        active_damage_effect_outcome(damage, move |_, state, action| {
            discard_top_opponent_deck(state, action.actor, heads);
        })
    })
}

fn discard_top_opponent_deck(state: &mut State, actor: usize, discard_count: usize) {
    let opponent = (actor + 1) % 2;
    for _ in 0..discard_count {
        let Some(card) = state.decks[opponent].draw() else {
            break; // No more cards to discard
        };
        state.discard_piles[opponent].push(card);
    }
}

fn vaporeon_hyper_whirlpool(_state: &State, damage: u32) -> AttackOutcomes {
    // Flip coins until tails - capped at 5 heads for practicality
    AttackOutcomes::geometric_until_tails(5, move |energies_to_remove| {
        active_damage_effect_outcome(damage, move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            let mut to_discard = Vec::new();
            let mut remaining = state.get_active(opponent).attached_energy.clone();

            // Collect energies to discard
            for _ in 0..energies_to_remove {
                if remaining.is_empty() {
                    break; // No more energy to discard
                }
                // NOTE: Using last energy instead of random selection to avoid expanding the game tree.
                // This is a simplification - the card text says "random Energy" but we always
                // remove the last one for performance reasons.
                to_discard.push(remaining.pop().expect("already checked non-empty"));
            }

            // Discard collected energies properly (moves to discard pile)
            if !to_discard.is_empty() {
                discard_from_opponent_active(state, opponent, &to_discard);
            }
        })
    })
}

/// For attacks that deal damage to opponent and also damage themselves
fn self_damage_attack(damage: u32, self_damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let active = state.get_active_mut(action.actor);
        active.apply_damage(self_damage);
    })
}

/// For attacks that deal damage and apply multiple status effects to opponent (e.g. Mega Venusaur Critical Bloom)
fn damage_multiple_status_attack(
    statuses: Vec<StatusCondition>,
    attack: &Attack,
) -> AttackOutcomes {
    active_damage_effect_doutcome(attack.fixed_damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        for status in &statuses {
            state.apply_status_condition(opponent, 0, *status);
        }
    })
}

/// For attacks that deal damage to opponent and apply multiple status effects to the attacker (e.g. Snorlax Collapse)
fn damage_and_self_multiple_status_attack(
    damage: u32,
    statuses: Vec<StatusCondition>,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        for status in &statuses {
            state.apply_status_condition(action.actor, 0, *status);
        }
    })
}

/// For attacks that deal damage to opponent and apply multiple status effects to both
/// Active Pokémon (attacker and defender), e.g. Psyduck's Confusion Wave.
fn damage_and_both_active_multiple_status_attack(
    damage: u32,
    statuses: Vec<StatusCondition>,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        for status in &statuses {
            state.apply_status_condition(action.actor, 0, *status);
            state.apply_status_condition(opponent, 0, *status);
        }
    })
}

/// Draw cards and deal damage in the same attack.
fn draw_and_damage_outcome(damage: u32, amount: u8) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        state
            .move_generation_stack
            .push((action.actor, vec![SimpleAction::DrawCard { amount }]));
    })
}

/// Sinistea - Dual Draw: each player draws a card.
fn each_player_draws_card_attack(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        state.maybe_draw_card(action.actor);
        state.maybe_draw_card(opponent);
    })
}

/// Polteageist - Poltergeist: damage for each Trainer card in the opponent's hand. Hands are
/// fully observable, so "looking" at the hand has no further effect.
fn damage_per_trainer_in_opponent_hand_attack(
    state: &State,
    damage_per_trainer: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let trainer_count = state.hands[opponent]
        .iter()
        .filter(|card| matches!(card, Card::Trainer(_)))
        .count() as u32;
    active_damage_doutcome(trainer_count * damage_per_trainer)
}

fn heal_one_your_pokemon_attack(amount: u32) -> AttackOutcomes {
    AttackOutcomes::single_effect(move |_rng, state, action| {
        let choices = state
            .enumerate_in_play_pokemon(action.actor)
            .filter(|(_, pokemon)| pokemon.is_damaged())
            .map(|(in_play_idx, _)| SimpleAction::Heal {
                in_play_idx,
                amount,
                cure_status: false,
            })
            .collect::<Vec<_>>();
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn heal_one_your_benched_pokemon_attack(amount: u32) -> AttackOutcomes {
    AttackOutcomes::single_effect(move |_rng, state, action| {
        let choices = state
            .enumerate_bench_pokemon(action.actor)
            .filter(|(_, pokemon)| pokemon.is_damaged())
            .map(|(in_play_idx, _)| SimpleAction::Heal {
                in_play_idx,
                amount,
                cure_status: false,
            })
            .collect::<Vec<_>>();
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn heal_all_your_pokemon_attack(
    damage: u32,
    heal: u32,
    energy_type: Option<EnergyType>,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        heal_all_pokemon(state, action.actor, heal, energy_type);
    })
}

/// Heal every in-play Pokémon of `player`, or only those of `energy_type` when it is given.
fn heal_all_pokemon(
    state: &mut State,
    player: usize,
    amount: u32,
    energy_type: Option<EnergyType>,
) {
    for pokemon in state.in_play_pokemon[player].iter_mut().flatten() {
        if energy_type.is_none_or(|energy| pokemon.is_type(energy)) {
            pokemon.heal(amount);
        }
    }
}

/// Heal `amount` from each of the player's Benched Pokémon; when `only_basic` is true, only
/// Basic Pokémon are healed (Alomomola heals all, Ho-Oh heals only Basic).
fn heal_all_benched_pokemon_attack(damage: u32, amount: u32, only_basic: bool) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let benched: Vec<usize> = state
            .enumerate_bench_pokemon(action.actor)
            .filter(|(_, pokemon)| !only_basic || pokemon.card.is_basic())
            .map(|(idx, _)| idx)
            .collect();
        for idx in benched {
            state.in_play_pokemon[action.actor][idx]
                .as_mut()
                .expect("Benched Pokémon should exist")
                .heal(amount);
        }
    })
}

fn coin_flip_self_heal_attack(damage: u32, heal: u32) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, move |_, state, action| {
            state.get_active_mut(action.actor).heal(heal);
        }),
        active_damage_outcome(damage),
    )
}

/// Generic attack that deals bonus damage if the Pokémon has enough energy of a specific type attached.
/// Used by attacks like Hydro Pump, Hydro Bazooka, and Blazing Beatdown.
fn extra_energy_attack(
    state: &State,
    attack: &Attack,
    required_extra_energy: Vec<EnergyType>,
    extra_damage: u32,
) -> AttackOutcomes {
    let pokemon = state.in_play_pokemon[state.current_player][0]
        .as_ref()
        .expect("Active Pokemon should be there if attacking");

    // Use the contains_energy hook to consider
    let cost_with_extra_energy = attack
        .energy_required
        .iter()
        .cloned()
        .chain(required_extra_energy.iter().cloned())
        .collect::<Vec<EnergyType>>();
    if contains_energy(
        pokemon,
        &cost_with_extra_energy,
        state,
        state.current_player,
    ) {
        active_damage_doutcome(attack.fixed_damage + extra_damage)
    } else {
        active_damage_doutcome(attack.fixed_damage)
    }
}

fn extra_damage_if_different_energy_types_attack(
    state: &State,
    base_damage: u32,
    minimum_types: usize,
    extra_damage: u32,
) -> AttackOutcomes {
    let pokemon = state.in_play_pokemon[state.current_player][0]
        .as_ref()
        .expect("Active Pokemon should be there if attacking");

    let distinct_energy_types = pokemon
        .get_effective_attached_energy(state, state.current_player)
        .iter()
        .copied()
        .collect::<HashSet<_>>()
        .len();

    if distinct_energy_types >= minimum_types {
        active_damage_doutcome(base_damage + extra_damage)
    } else {
        active_damage_doutcome(base_damage)
    }
}

/// For attacks that flip a coin until tails, dealing damage for each heads.
/// Uses geometric distribution truncated at a reasonable number to avoid infinite outcomes.
fn flip_until_tails_attack(damage_per_heads: u32) -> AttackOutcomes {
    // Truncate at 8 heads to keep the probability space manageable.
    AttackOutcomes::geometric_until_tails(8, move |heads| {
        active_damage_outcome((heads as u32) * damage_per_heads)
    })
}

/// For attacks that deal a base amount and then flip a coin until tails, adding
/// `damage_per_heads` for each heads (e.g. "does 30 more damage for each heads").
/// The base is the attack's `fixed_damage`, so it is dealt even on an immediate tails.
fn flip_until_tails_bonus_attack(base_damage: u32, damage_per_heads: u32) -> AttackOutcomes {
    // Truncate at 8 heads to keep the probability space manageable.
    AttackOutcomes::geometric_until_tails(8, move |heads| {
        active_damage_outcome(base_damage + (heads as u32) * damage_per_heads)
    })
}

fn self_heal_attack(heal: u32, attack: &Attack) -> AttackOutcomes {
    active_damage_effect_doutcome(attack.fixed_damage, move |_, state, action| {
        let active = state.get_active_mut(action.actor);
        active.heal(heal);
    })
}

/// Cradily's Stick and Absorb: damage, then heal the attacker and leave a `CardEffect` on the
/// chosen Active Pokémon (`opponent: true` → the Defending Pokémon).
fn self_heal_and_card_effect_attack(
    damage: u32,
    heal: u32,
    opponent: bool,
    effect: CardEffect,
    effect_duration: u8,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        state.get_active_mut(action.actor).heal(heal);
        let target = if opponent {
            (action.actor + 1) % 2
        } else {
            action.actor
        };
        state.add_effect_to_in_play(target, 0, effect.clone(), effect_duration);
    })
}

fn self_heal_if_stadium_in_play(state: &State, damage: u32, heal: u32) -> AttackOutcomes {
    if state.active_stadium.is_some() {
        active_damage_effect_doutcome(damage, move |_, state, action| {
            state.get_active_mut(action.actor).heal(heal);
        })
    } else {
        active_damage_doutcome(damage)
    }
}

fn inflict_status_if_stadium_in_play(
    state: &State,
    damage: u32,
    status: StatusCondition,
) -> AttackOutcomes {
    if state.active_stadium.is_some() {
        active_damage_effect_doutcome(damage, move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            state.apply_status_condition(opponent, 0, status);
        })
    } else {
        active_damage_doutcome(damage)
    }
}

/// For attacks that put this Pokémon to sleep and heal it (e.g. Slowpoke's Rest).
fn self_asleep_and_heal_attack(heal: u32, damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        state.apply_status_condition(action.actor, 0, StatusCondition::Asleep);
        state.get_active_mut(action.actor).heal(heal);
    })
}

/// Wailord ex - Wondrous Waves: the attacking Pokémon recovers from all Special Conditions.
fn self_cure_status_conditions_attack(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        if let Some(attacker) = state.in_play_pokemon[action.actor][0].as_mut() {
            attacker.cure_status_conditions();
        }
    })
}

/// For attacks that flip coins and deal damage per head to each of the opponent's Benched Pokémon.
/// (e.g. Mega Slowbro ex's Laundry-Go-Round)
fn flip_coins_bench_damage_per_head(
    state: &State,
    fixed_damage: u32,
    num_coins: usize,
    bench_damage_per_head: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let bench_indices: Vec<usize> = state
        .enumerate_bench_pokemon(opponent)
        .map(|(idx, _)| idx)
        .collect();
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        let bench_dmg = heads as u32 * bench_damage_per_head;
        let mut targets = vec![(fixed_damage, true, 0usize)];
        if bench_dmg > 0 {
            for &idx in &bench_indices {
                targets.push((bench_dmg, true, idx));
            }
        }
        AttackOutcome::damage(targets)
    })
}

/// Machamp's Goal-Saving Chop: the opponent can't get any points during their next turn.
fn damage_and_opponent_cant_get_points_next_turn(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        state.add_turn_effect(TurnEffect::NoPoints { player: opponent }, 1);
    })
}

fn damage_and_turn_effect_attack(
    damage: u32,
    effect: TurnEffect,
    effect_duration: u8,
) -> AttackOutcomes {
    let effect_clone = effect.clone();
    active_damage_effect_doutcome(damage, move |_, state, _| {
        state.add_turn_effect(effect_clone.clone(), effect_duration);
    })
}

fn damage_and_card_effect_attack(
    damage: u32,
    opponent: bool,
    effect: CardEffect,
    effect_duration: u8,
    coin_flip: bool,
) -> AttackOutcomes {
    let effect_on_target = move |_: &mut StdRng, state: &mut State, action: &Action| {
        let player = if opponent {
            (action.actor + 1) % 2
        } else {
            action.actor
        };
        state.add_effect_to_in_play(player, 0, effect.clone(), effect_duration);
    };

    if coin_flip {
        AttackOutcomes::binary_coin(
            active_damage_effect_outcome(damage, effect_on_target),
            active_damage_outcome(damage),
        )
    } else {
        active_damage_effect_doutcome(damage, effect_on_target)
    }
}

fn coin_flip_no_damage_or_damage_and_card_effect_attack(
    damage: u32,
    opponent: bool,
    effect: CardEffect,
    effect_duration: u8,
) -> AttackOutcomes {
    let effect_on_target = move |_: &mut StdRng, state: &mut State, action: &Action| {
        let player = if opponent {
            (action.actor + 1) % 2
        } else {
            action.actor
        };
        state.add_effect_to_in_play(player, 0, effect.clone(), effect_duration);
    };

    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(damage, effect_on_target),
        active_damage_outcome(0),
    )
}

/// Discard all energy from this Pokemon
fn damage_and_discard_all_energy(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let to_discard = state.get_active(action.actor).attached_energy.clone();
        state.discard_from_active(action.actor, &to_discard);
    })
}

/// Raging Bolt's Baneful Boom: discard all Energy from the attacking Pokémon, then Knock Out
/// the opponent's Active Pokémon outright.
fn self_discard_all_energy_and_knock_out_opponent_active() -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        let to_discard = state.get_active(action.actor).attached_energy.clone();
        state.discard_from_active(action.actor, &to_discard);

        let opponent = (action.actor + 1) % 2;
        let opponent_active = state.get_active_mut(opponent);
        let remaining_hp = opponent_active.get_remaining_hp();
        opponent_active.apply_damage(remaining_hp);
    })
}

/// Porygon-Z's Buggy Beam: the Energy previewed in the opponent's Energy Zone becomes a
/// uniformly random one of the 8 basic Energy types (i.e. every type the Energy Zone can
/// generate), even if their deck declares no such Energy.
fn randomize_opponent_next_energy_attack(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let choices = EnergyType::SELECTABLE;
        let opponent = (action.actor + 1) % 2;
        state.energy_zone[opponent].next = Some(choices[rng.gen_range(0..choices.len())]);
    })
}

fn damage_and_discard_random_energy(damage: u32, count: usize) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let active = state.get_active(action.actor);
        let mut to_discard = Vec::new();
        let mut remaining = active.attached_energy.clone();
        for _ in 0..count {
            if remaining.is_empty() {
                break;
            }
            let idx = rng.gen_range(0..remaining.len());
            to_discard.push(remaining.swap_remove(idx));
        }
        if !to_discard.is_empty() {
            state.discard_from_active(action.actor, &to_discard);
        }
    })
}

/// Deal damage and discard one Energy of `energy_type` from the opponent's Active
/// (e.g. Dedenne, Surskit).
fn damage_and_discard_opponent_active_energy_of_type(
    damage: u32,
    energy_type: EnergyType,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let to_discard: Vec<EnergyType> = state
            .get_active(opponent)
            .attached_energy
            .iter()
            .filter(|&&e| e == energy_type)
            .take(1)
            .copied()
            .collect();
        if !to_discard.is_empty() {
            discard_from_opponent_active(state, opponent, &to_discard);
        }
    })
}

/// Deal damage and discard a random Energy from BOTH Active Pokémon (e.g. Oricorio, Yveltal).
fn discard_random_energy_both_active(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let players = [action.actor, (action.actor + 1) % 2];
        for player in players {
            let active = state.get_active(player);
            if active.attached_energy.is_empty() {
                continue;
            }
            let idx = rng.gen_range(0..active.attached_energy.len());
            let energy = active.attached_energy[idx];
            discard_from_opponent_active(state, player, &[energy]);
        }
    })
}

/// Flip a coin; on tails discard `count` random Energy from the attacker (e.g. Entei).
fn coin_flip_self_discard_random_energy(damage: u32, count: usize) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_outcome(damage),
        active_damage_effect_outcome(damage, move |rng, state, action| {
            let active = state.get_active(action.actor);
            let mut to_discard = Vec::new();
            let mut remaining = active.attached_energy.clone();
            for _ in 0..count {
                if remaining.is_empty() {
                    break;
                }
                let idx = rng.gen_range(0..remaining.len());
                to_discard.push(remaining.swap_remove(idx));
            }
            if !to_discard.is_empty() {
                state.discard_from_active(action.actor, &to_discard);
            }
        }),
    )
}

/// Flip a coin; on heads set the opponent's Active remaining HP to `hp` (e.g. Xatu).
fn coin_flip_set_opponent_hp(hp: u32) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(0, move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            let active = state.get_active_mut(opponent);
            let current = active.get_remaining_hp();
            if current > hp {
                active.apply_damage(current - hp);
            } else {
                active.heal(hp - current);
            }
        }),
        active_damage_outcome(0),
    )
}

/// Draw a card for each of your Pokémon in play named `name` (e.g. Poochyena).
fn draw_per_pokemon_with_name_attack(state: &State, damage: u32, name: &str) -> AttackOutcomes {
    let count = state
        .enumerate_in_play_pokemon(state.current_player)
        .filter(|(_, p)| p.get_name() == name)
        .count() as u8;
    active_damage_effect_doutcome(damage, move |_, state, action| {
        if count > 0 {
            state
                .move_generation_stack
                .push((action.actor, vec![SimpleAction::DrawCard { amount: count }]));
        }
    })
}

/// For attacks that discard all energy of a specific type after dealing damage.
fn discard_all_energy_of_type_attack(damage: u32, energy_type: EnergyType) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        // Collect all energy of the specified type from the active Pokémon
        let to_discard: Vec<EnergyType> = state
            .get_active(action.actor)
            .attached_energy
            .iter()
            .filter(|&&e| e == energy_type)
            .copied()
            .collect();

        // Use the state method to properly discard energies
        state.discard_from_active(action.actor, &to_discard);
    })
}

/// Mega Rayquaza ex - Mega Burst: discard every Energy of `energy_types` from the attacking
/// Pokémon and deal `damage_per_energy` for each Energy discarded in this way.
fn discard_all_energy_of_types_damage_per_discarded_attack(
    state: &State,
    energy_types: Vec<EnergyType>,
    damage_per_energy: u32,
) -> AttackOutcomes {
    let matching_count = state
        .get_active(state.current_player)
        .attached_energy
        .iter()
        .filter(|e| energy_types.contains(e))
        .count() as u32;

    active_damage_effect_doutcome(
        matching_count * damage_per_energy,
        move |_, state, action| {
            let to_discard: Vec<EnergyType> = state
                .get_active(action.actor)
                .attached_energy
                .iter()
                .filter(|e| energy_types.contains(e))
                .copied()
                .collect();
            state.discard_from_active(action.actor, &to_discard);
        },
    )
}

fn discard_random_global_energy_attack(
    fixed_damage: u32,
    count: usize,
    _state: &State,
) -> AttackOutcomes {
    active_damage_effect_doutcome(fixed_damage, move |rng, state, _action| {
        for _ in 0..count {
            let mut pokemon_with_energy: Vec<(usize, usize, usize)> = Vec::new();

            // Collect all Pokémon in play (yours and opponent's) that have energy attached
            // Store (player_idx, in_play_idx, energy_count) for weighted selection
            for player_idx in 0..2 {
                for (in_play_idx, pokemon) in state.enumerate_in_play_pokemon(player_idx) {
                    let energy_count = pokemon.attached_energy.len();
                    if energy_count == 0 {
                        continue;
                    }
                    // Discarding is an effect done to the Pokémon, so Clear Veil / Crystal Body
                    // on the opponent's Pokémon keep its Energy out of the random pick.
                    if state.is_shielded_from_opponent_attack_effects(player_idx, in_play_idx) {
                        trace!(
                            "Clear Veil / Crystal Body: Excluding Pokémon from the random discard"
                        );
                        continue;
                    }
                    pokemon_with_energy.push((player_idx, in_play_idx, energy_count));
                }
            }

            if pokemon_with_energy.is_empty() {
                return; // No Pokémon with energy to discard from
            }

            // Weight selection by energy count: a Pokemon with 9 energies should be
            // hit 9x more often than one with 1 energy
            let total_energy: usize = pokemon_with_energy.iter().map(|(_, _, e)| e).sum();
            let mut roll = rng.gen_range(0..total_energy);
            let mut selected_player_idx = 0;
            let mut selected_in_play_idx = 0;
            for (player_idx, in_play_idx, energy_count) in &pokemon_with_energy {
                if roll < *energy_count {
                    selected_player_idx = *player_idx;
                    selected_in_play_idx = *in_play_idx;
                    break;
                }
                roll -= energy_count;
            }

            let pokemon = state.in_play_pokemon[selected_player_idx][selected_in_play_idx]
                .as_mut()
                .expect("Pokemon should be there");

            // Discard one random energy from the selected Pokémon
            let energy_count = pokemon.attached_energy.len();
            if energy_count > 0 {
                let rand_idx = rng.gen_range(0..energy_count);
                pokemon.attached_energy.remove(rand_idx);
            }
        }
    })
}

fn also_bench_damage(
    state: &State,
    opponent: bool,
    active_damage: u32,
    bench_damage: u32,
    must_have_energy: bool,
) -> AttackOutcomes {
    let player = if opponent {
        (state.current_player + 1) % 2
    } else {
        state.current_player
    };
    let mut targets: Vec<(u32, bool, usize)> = state
        .enumerate_bench_pokemon(player)
        .filter(|(_, pokemon)| {
            if must_have_energy {
                !pokemon.attached_energy.is_empty()
            } else {
                true
            }
        })
        .map(|(idx, _)| (bench_damage, opponent, idx))
        .collect();
    targets.push((active_damage, true, 0)); // Opponent's Active Pokémon is always index 0
    damage_effect_doutcome(targets, |_, _, _| {})
}

/// Walking Wake's Sweeping Billow: discard `count` random Energy from the attacking Pokémon,
/// and this attack also does `bench_damage` to each of the chosen player's Benched Pokémon.
fn self_discard_random_energy_and_bench_damage(
    state: &State,
    active_damage: u32,
    count: usize,
    opponent: bool,
    bench_damage: u32,
) -> AttackOutcomes {
    let player = if opponent {
        (state.current_player + 1) % 2
    } else {
        state.current_player
    };
    let mut targets: Vec<DamageTarget> = state
        .enumerate_bench_pokemon(player)
        .map(|(idx, _)| (bench_damage, opponent, idx))
        .collect();
    targets.push((active_damage, true, 0)); // Opponent's Active Pokémon is always index 0
    damage_effect_doutcome(targets, move |rng, state, action| {
        let active = state.get_active(action.actor);
        let mut to_discard = Vec::new();
        let mut remaining = active.attached_energy.clone();
        for _ in 0..count {
            if remaining.is_empty() {
                break;
            }
            let idx = rng.gen_range(0..remaining.len());
            to_discard.push(remaining.swap_remove(idx));
        }
        if !to_discard.is_empty() {
            state.discard_from_active(action.actor, &to_discard);
        }
    })
}

/// Deals the same damage to all of opponent's Pokémon (active and bench) - like Spiritomb/Clawitzer
fn damage_all_opponent_pokemon(state: &State, damage: u32) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    // Collect all opponent's Pokémon (active at index 0, plus bench)
    let targets: Vec<(u32, bool, usize)> = state
        .enumerate_in_play_pokemon(opponent)
        .map(|(idx, _)| (damage, true, idx))
        .collect();
    damage_effect_doutcome(targets, |_, _, _| {})
}

fn extra_damage_if_self_hp_at_most(
    state: &State,
    base: u32,
    threshold: u32,
    extra: u32,
) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    if attacker.get_remaining_hp() <= threshold {
        active_damage_doutcome(base + extra)
    } else {
        active_damage_doutcome(base)
    }
}

fn extra_damage_if_opponent_hp_more_than_self(
    state: &State,
    base: u32,
    extra: u32,
) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    let opponent = state.get_active((state.current_player + 1) % 2);
    if opponent.get_remaining_hp() > attacker.get_remaining_hp() {
        active_damage_doutcome(base + extra)
    } else {
        active_damage_doutcome(base)
    }
}

fn extra_damage_if_opponent_active_has_ability(
    state: &State,
    base: u32,
    extra: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let opponent_active = state.get_active(opponent);
    let has_ability = opponent_active.ability().is_some();
    active_damage_doutcome(if has_ability { base + extra } else { base })
}

fn extra_damage_per_opponent_pokemon_with_ability(
    state: &State,
    base: u32,
    damage_per: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let ability_count = state
        .enumerate_in_play_pokemon(opponent)
        .filter(|(_, pokemon)| pokemon.ability().is_some())
        .count() as u32;
    active_damage_doutcome(base + damage_per * ability_count)
}

fn extra_damage_if_hurt(state: &State, base: u32, extra: u32, opponent: bool) -> AttackOutcomes {
    let target = if opponent {
        (state.current_player + 1) % 2
    } else {
        state.current_player
    };
    let target_active = state.get_active(target);
    if target_active.is_damaged() {
        active_damage_doutcome(base + extra)
    } else {
        active_damage_doutcome(base)
    }
}

fn extra_damage_if_undamaged(state: &State, base: u32, extra: u32) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    if attacker.is_damaged() {
        active_damage_doutcome(base)
    } else {
        active_damage_doutcome(base + extra)
    }
}

/// Regidrago's Draconic Slam: `base` is the full (undamaged-self) damage; subtract `reduction`
/// (floored at 0) when the attacking Pokémon already has damage on it.
fn reduced_damage_if_self_damaged(state: &State, base: u32, reduction: u32) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    let damage = if attacker.is_damaged() {
        base.saturating_sub(reduction)
    } else {
        base
    };
    active_damage_doutcome(damage)
}

/// Vespiquen ex - Chase Order: the attacker may discard 1 of its Benched Basic Pokémon of the
/// given type to boost the damage. The choice is queued as a single action per option so that the
/// boosted damage is applied in one go (damage modifiers must not run twice).
fn optional_discard_benched_basic_for_extra_damage(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    extra_damage: u32,
) -> AttackOutcomes {
    if benched_basic_indices_of_type(state, state.current_player, energy_type).is_empty() {
        return active_damage_doutcome(base_damage);
    }

    active_damage_effect_doutcome(0, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let mut choices = vec![SimpleAction::ApplyDamage {
            attacking_ref: (action.actor, 0),
            targets: vec![(base_damage, opponent, 0)],
            is_from_active_attack: true,
        }];
        choices.extend(
            benched_basic_indices_of_type(state, action.actor, energy_type)
                .into_iter()
                .map(|in_play_idx| SimpleAction::DiscardOwnBenchedThenDamage {
                    in_play_idx,
                    damage: base_damage + extra_damage,
                }),
        );
        state.move_generation_stack.push((action.actor, choices));
    })
}

fn benched_basic_indices_of_type(
    state: &State,
    player: usize,
    energy_type: EnergyType,
) -> Vec<usize> {
    state
        .enumerate_bench_pokemon(player)
        .filter(|(_, pokemon)| pokemon.card.is_basic() && pokemon.is_type(energy_type))
        .map(|(in_play_idx, _)| in_play_idx)
        .collect()
}

fn extra_damage_if_stage2_on_bench(state: &State, base: u32, extra: u32) -> AttackOutcomes {
    let has_stage2 = state
        .enumerate_bench_pokemon(state.current_player)
        .any(|(_, p)| get_stage(p) == 2);
    if has_stage2 {
        active_damage_doutcome(base + extra)
    } else {
        active_damage_doutcome(base)
    }
}

fn extra_damage_if_pokemon_on_bench(
    state: &State,
    base: u32,
    pokemon_name: &str,
    extra: u32,
) -> AttackOutcomes {
    let has_pokemon_on_bench = state
        .enumerate_bench_pokemon(state.current_player)
        .any(|(_, p)| p.get_name() == pokemon_name);
    if has_pokemon_on_bench {
        active_damage_doutcome(base + extra)
    } else {
        active_damage_doutcome(base)
    }
}

/// Drampa's Berserk: extra damage if any of the attacker's own Benched Pokémon already have
/// damage on them.
fn extra_damage_if_any_benched_damaged(state: &State, base: u32, extra: u32) -> AttackOutcomes {
    let any_benched_damaged = state
        .enumerate_bench_pokemon(state.current_player)
        .any(|(_, p)| p.is_damaged());
    if any_benched_damaged {
        active_damage_doutcome(base + extra)
    } else {
        active_damage_doutcome(base)
    }
}

fn extra_damage_per_pokemon_with_name_on_bench(
    state: &State,
    base: u32,
    pokemon_name: &str,
    damage_per: u32,
) -> AttackOutcomes {
    let count = state
        .enumerate_bench_pokemon(state.current_player)
        .filter(|(_, p)| p.get_name() == pokemon_name)
        .count();
    active_damage_doutcome(base + (count as u32) * damage_per)
}

fn damage_equal_to_self_damage(state: &State) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    let damage = attacker.get_damage_counters();
    active_damage_doutcome(damage)
}

fn extra_damage_equal_to_self_damage(state: &State, base_damage: u32) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    let self_damage = attacker.get_damage_counters();
    active_damage_doutcome(base_damage + self_damage)
}

fn extra_damage_per_energy_type(
    state: &State,
    base_damage: u32,
    damage_per_type: u32,
) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    let energies = attacker.get_effective_attached_energy(state, state.current_player);
    let mut seen = HashSet::new();
    for e in &energies {
        seen.insert(*e);
    }
    let damage = base_damage + (seen.len() as u32) * damage_per_type;
    active_damage_doutcome(damage)
}

fn extra_damage_per_energy(
    state: &State,
    base_damage: u32,
    opponent: bool,
    damage_per_energy: u32,
) -> AttackOutcomes {
    let target = if opponent {
        (state.current_player + 1) % 2
    } else {
        state.current_player
    };
    let target_active = state.get_active(target);
    let damage = base_damage
        + (target_active
            .get_effective_attached_energy(state, target)
            .len() as u32)
            * damage_per_energy;
    active_damage_doutcome(damage)
}

fn extra_damage_per_retreat_cost(
    state: &State,
    base_damage: u32,
    damage_per_energy: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let opponent_active = state.get_active(opponent);
    let retreat_cost = get_retreat_cost(state, opponent, opponent_active, true);
    let damage = base_damage + (retreat_cost.len() as u32) * damage_per_energy;
    active_damage_doutcome(damage)
}

fn damage_per_energy_all(
    state: &State,
    base_damage: u32,
    opponent: bool,
    damage_per_energy: u32,
) -> AttackOutcomes {
    let target = if opponent {
        (state.current_player + 1) % 2
    } else {
        state.current_player
    };
    let total_energy: u32 = state.in_play_pokemon[target]
        .iter()
        .flatten()
        .map(|pokemon| pokemon.get_effective_attached_energy(state, target).len() as u32)
        .sum();
    let damage = base_damage + total_energy * damage_per_energy;
    active_damage_doutcome(damage)
}

/// Choose 1 of the opponent's Pokémon; deal damage_per_energy × (energy on that Pokémon).
fn damage_to_any_opponent_per_target_energy(damage_per_energy: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let choices: Vec<SimpleAction> = state
            .enumerate_in_play_pokemon(opponent)
            .map(|(in_play_idx, pokemon)| {
                let energy_count = pokemon.attached_energy.len() as u32;
                let damage = energy_count * damage_per_energy;
                SimpleAction::ApplyDamage {
                    attacking_ref: (action.actor, 0),
                    targets: vec![(damage, opponent, in_play_idx)],
                    is_from_active_attack: true,
                }
            })
            .collect();
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

/// Damage per specific energy type attached to self (e.g., Genesect's Metal Blast)
fn extra_damage_per_specific_energy(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    damage_per_energy: u32,
) -> AttackOutcomes {
    let active = state.get_active(state.current_player);
    let matching_energy_count = active
        .attached_energy
        .iter()
        .filter(|e| **e == energy_type)
        .count() as u32;
    let damage = base_damage + matching_energy_count * damage_per_energy;
    active_damage_doutcome(damage)
}

/// Extra damage per specific energy type across all your Pokémon (e.g., Mega Diancie ex's Brilliant Storm)
fn extra_damage_per_specific_energy_all_yours(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    damage_per_energy: u32,
) -> AttackOutcomes {
    let matching_energy_count: u32 = state.in_play_pokemon[state.current_player]
        .iter()
        .flatten()
        .flat_map(|pokemon| pokemon.attached_energy.iter())
        .filter(|e| **e == energy_type)
        .count() as u32;
    let damage = base_damage + matching_energy_count * damage_per_energy;
    active_damage_doutcome(damage)
}

/// Medicham's "Psykick" / Mega Medicham ex's "Chakra Fist": extra damage if the attacking active
/// Pokémon has any Energy of `energy_type` attached.
fn extra_damage_if_self_has_type_energy(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    extra_damage: u32,
) -> AttackOutcomes {
    let has_energy = state
        .get_active(state.current_player)
        .attached_energy
        .contains(&energy_type);
    if has_energy {
        active_damage_doutcome(base_damage + extra_damage)
    } else {
        active_damage_doutcome(base_damage)
    }
}

fn extra_damage_if_type_energy_in_play_attack(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    minimum_count: usize,
    extra_damage: u32,
) -> AttackOutcomes {
    let total_in_play_type_energy: usize = state
        .enumerate_in_play_pokemon(state.current_player)
        .map(|(_, pokemon)| {
            pokemon
                .attached_energy
                .iter()
                .filter(|energy| **energy == energy_type)
                .count()
        })
        .sum();

    if total_in_play_type_energy >= minimum_count {
        active_damage_doutcome(base_damage + extra_damage)
    } else {
        active_damage_doutcome(base_damage)
    }
}

fn extra_damage_if_stadium_in_play(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    if state.active_stadium.is_some() {
        active_damage_doutcome(base_damage + extra_damage)
    } else {
        active_damage_doutcome(base_damage)
    }
}

fn extra_damage_if_opponent_is_ex(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let opponent_active = state.get_active(opponent);
    let damage = if opponent_active.card.is_ex() {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

fn extra_damage_if_defender_type(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let opponent_active = state.get_active(opponent);
    let damage = if opponent_active.is_type(energy_type) {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

fn extra_damage_if_tool_attached(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let active = state.get_active(state.current_player);
    let damage = if active.has_tool_attached() {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

fn damage_per_own_tool_attached(state: &State, damage_per: u32) -> AttackOutcomes {
    let current_player = state.current_player;
    let tool_count = state
        .enumerate_in_play_pokemon(current_player)
        .filter(|(_, pokemon)| pokemon.has_tool_attached())
        .count() as u32;
    active_damage_doutcome(damage_per * tool_count)
}

fn extra_damage_if_knocked_out_last_turn_attack(
    state: &State,
    base_damage: u32,
    energy_type: Option<EnergyType>,
    extra_damage: u32,
    status: Option<StatusCondition>,
) -> AttackOutcomes {
    if !state.was_knocked_out_by_opponent_attack_last_turn(energy_type) {
        return active_damage_doutcome(base_damage);
    }
    let damage = base_damage + extra_damage;
    match status {
        // Lapras' Raging Freeze / Toxtricity's Vengeful Shock also inflict a Special Condition.
        Some(status) => active_damage_effect_doutcome(damage, move |_, state, action| {
            let opponent = (action.actor + 1) % 2;
            state.apply_status_condition(opponent, 0, status);
        }),
        None => active_damage_doutcome(damage),
    }
}

fn extra_damage_if_attack_used_during_own_last_turn(
    state: &State,
    base_damage: u32,
    attack_name: &str,
    extra_damage: u32,
) -> AttackOutcomes {
    let damage = if state.used_attack_during_own_last_turn(state.current_player, attack_name) {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

fn damage_per_attack_used_this_game(
    state: &State,
    attack_name: &str,
    damage_per_use: u32,
) -> AttackOutcomes {
    let uses = state.count_attack_used_this_game(state.current_player, attack_name);
    active_damage_doutcome(damage_per_use * uses)
}

/// Team Rocket's Slowking ex's Hand Kinesis: `damage_per_card` damage for each card in the
/// attacker's own hand (the card used to attack is already out of hand by this point).
fn damage_per_own_hand_card(state: &State, damage_per_card: u32) -> AttackOutcomes {
    let hand_size = state.hands[state.current_player].len() as u32;
    active_damage_doutcome(damage_per_card * hand_size)
}

fn extra_damage_if_moved_from_bench_attack(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let moved = state.in_play_pokemon[state.current_player][0]
        .as_ref()
        .map(|p| p.moved_to_active_this_turn)
        .unwrap_or(false);
    let damage = if moved {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Alolan Raichu's Zip-Zap Surfing: always deals `damage`; inflicts `status` only if the attacker
/// moved from the Bench to the Active Spot this turn.
fn damage_and_status_if_moved_from_bench_attack(
    state: &State,
    damage: u32,
    status: StatusCondition,
) -> AttackOutcomes {
    let moved = state.in_play_pokemon[state.current_player][0]
        .as_ref()
        .map(|p| p.moved_to_active_this_turn)
        .unwrap_or(false);
    if moved {
        active_damage_effect_doutcome(damage, build_status_effect(status))
    } else {
        active_damage_doutcome(damage)
    }
}

fn extra_damage_if_evolved_this_turn_attack(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let evolved = state.in_play_pokemon[state.current_player][0]
        .as_ref()
        .map(|p| p.played_this_turn)
        .unwrap_or(false);
    let damage = if evolved {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Like `extra_damage_if_evolved_this_turn_attack`, but the evolution must have come from a
/// specific Pokémon: the card directly underneath the active must be `pokemon_name`.
fn extra_damage_if_evolved_from_this_turn_attack(
    state: &State,
    base_damage: u32,
    pokemon_name: &str,
    extra_damage: u32,
) -> AttackOutcomes {
    let damage = if evolved_from_named_this_turn(state, pokemon_name) {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

fn knock_back_attack(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        // A lethal hit queues promotion; do not also queue a stale switch choice.
        if state
            .maybe_get_active(opponent)
            .is_none_or(|p| p.is_knocked_out())
        {
            return;
        }
        let mut choices = Vec::new();
        for (in_play_idx, _) in state.enumerate_bench_pokemon(opponent) {
            choices.push(SimpleAction::Activate {
                player: opponent,
                in_play_idx,
            });
        }
        if choices.is_empty() {
            return; // No benched pokemon to knock back
        }
        state.move_generation_stack.push((opponent, choices));
    })
}

/// For Mawile's Crunch attack: deals 20 damage, flip a coin, if heads discard a random energy from opponent's active
fn mawile_crunch() -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(20, move |rng, state, action| {
            // Heads: damage + discard random energy (Clear Veil / Crystal Body prevent it)
            discard_random_energy_from_opponent_active(rng, state, action.actor, 1);
        }),
        active_damage_outcome(20), // Tails: just damage
    )
}

/// For baby pokémon attacks: Attach an energy from Energy Zone to a benched Basic pokémon
fn attach_energy_to_benched_basic(acting_player: usize, energy_type: EnergyType) -> AttackOutcomes {
    active_damage_effect_doutcome(0, move |_, state, _| {
        let possible_moves = state
            .enumerate_bench_pokemon(acting_player)
            .filter(|(_, pokemon)| get_stage(pokemon) == 0)
            .map(|(in_play_idx, _)| SimpleAction::Attach {
                attachments: vec![(1, energy_type, in_play_idx)],
                is_turn_energy: false,
            })
            .collect::<Vec<_>>();
        if !possible_moves.is_empty() {
            state
                .move_generation_stack
                .push((acting_player, possible_moves));
        }
    })
}

/// For Silvally's Brave Buddies attack: 50 damage, or 100 damage if a Supporter was played this turn
fn brave_buddies_attack(state: &State, fixed_damage: u32, extra_damage: u32) -> AttackOutcomes {
    if state.has_played_support {
        active_damage_doutcome(fixed_damage + extra_damage)
    } else {
        active_damage_doutcome(fixed_damage)
    }
}

/// For Absol's Unseen Claw (A3 112): Deals 20 damage, +60 if opponent's Active has a Special Condition
fn unseen_claw_attack(
    acting_player: usize,
    state: &State,
    extra_damage: u32,
    fixed_damage: u32,
) -> AttackOutcomes {
    let opponent = (acting_player + 1) % 2;
    let opponent_active = state.get_active(opponent);
    let damage = if opponent_active.has_status_condition() {
        fixed_damage + extra_damage
    } else {
        fixed_damage
    };
    active_damage_doutcome(damage)
}

/// For Absol's Ominous Claw (B1 150): Deals 50 damage, flip coin, if heads discard a Supporter from opponent's hand
fn ominous_claw_attack(acting_player: usize, fixed_damage: u32) -> AttackOutcomes {
    // 50% chance for heads (discard supporter), 50% for tails (just damage)
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(fixed_damage, move |_, state, _action| {
            let opponent = (acting_player + 1) % 2;
            let possible_discards: Vec<SimpleAction> = state
                .iter_hand_supporters(opponent)
                .map(|card| SimpleAction::DiscardOpponentSupporter {
                    supporter_card: card.clone(),
                })
                .collect();

            if !possible_discards.is_empty() {
                state
                    .move_generation_stack
                    .push((acting_player, possible_discards));
            }
        }),
        // Tails: just damage
        active_damage_outcome(fixed_damage),
    )
}

/// For Mega Absol ex's Darkness Claw: Deals 80 damage and lets player discard a Supporter from opponent's hand
fn darkness_claw_attack(acting_player: usize, fixed_damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(fixed_damage, move |_, state, _action| {
        let opponent = (acting_player + 1) % 2;
        let possible_discards: Vec<SimpleAction> = state
            .iter_hand_supporters(opponent)
            .map(|card| SimpleAction::DiscardOpponentSupporter {
                supporter_card: card.clone(),
            })
            .collect();

        if !possible_discards.is_empty() {
            state
                .move_generation_stack
                .push((acting_player, possible_discards));
        }
    })
}

/// For Sableye's Dirty Throw (B1 101): Discard a card from hand to deal 70 damage. If can't discard, attack does nothing.
fn discard_hand_cards_required_attack(
    state: &State,
    fixed_damage: u32,
    count: usize,
) -> AttackOutcomes {
    let acting_player = state.current_player;
    if state.hands[acting_player].len() < count {
        return active_damage_doutcome(0);
    }

    active_damage_effect_doutcome(fixed_damage, move |_, state, action| {
        let hand_cards: Vec<Card> = state.hands[action.actor].to_vec();
        let choices: Vec<SimpleAction> = generate_combinations(&hand_cards, count)
            .into_iter()
            .map(|combo| SimpleAction::DiscardOwnCards { cards: combo })
            .collect();

        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

/// For Umbreon's Dark Binding: If the Defending Pokémon is a Basic Pokémon, it can't attack during your opponent's next turn.
fn block_basic_attack(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;

        // Check if the defending Pokemon is a Basic Pokemon (stage 0)
        if state.get_active(opponent).card.is_basic() {
            state.add_effect_to_in_play(opponent, 0, CardEffect::CannotAttack, 1);
        }
    })
}

/// For Aerodactyl's Primal Wingbeat: Flip a coin. If heads, opponent shuffles their Active Pokémon into their deck.
fn shuffle_opponent_active_into_deck() -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        // Heads: shuffle opponent's active into deck
        active_damage_effect_outcome(0, move |rng, state, action| {
            let opponent = (action.actor + 1) % 2;

            // Get the active Pokemon
            let active_pokemon = state.in_play_pokemon[opponent][0]
                .take()
                .expect("Active Pokemon should be there");

            // Put the card (and evolution chain) back into deck
            let mut cards_to_shuffle = active_pokemon.cards_behind.clone();
            cards_to_shuffle.push(active_pokemon.card.clone());

            // Add cards to deck
            state.decks[opponent].cards.extend(cards_to_shuffle);

            // Put energies back into discard pile
            state.discard_energies[opponent].extend(active_pokemon.attached_energy.iter().cloned());

            // Shuffle the deck
            state.decks[opponent].shuffle(false, rng);

            // Trigger promotion from bench (or declare winner if no bench)
            state.trigger_promotion_or_declare_winner(opponent);
        }),
        // Tails: just do nothing
        active_damage_outcome(0),
    )
}

fn coin_flip_shuffle_random_opponent_hand_card_into_deck() -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        // Heads: shuffle a random card from opponent's hand into their deck
        active_damage_effect_outcome(0, move |rng, state, action| {
            let opponent = (action.actor + 1) % 2;
            if state.hands[opponent].is_empty() {
                return;
            }
            let idx = rng.gen_range(0..state.hands[opponent].len());
            let card = state.hands[opponent].remove(idx);
            state.decks[opponent].cards.push(card);
            state.decks[opponent].shuffle(false, rng);
        }),
        // Tails: do nothing
        active_damage_outcome(0),
    )
}

fn coin_flip_discard_random_opponent_hand_card(damage: u32) -> AttackOutcomes {
    AttackOutcomes::binary_coin(
        // Heads: damage + discard a random card from opponent's hand
        active_damage_effect_outcome(damage, |rng, state, action| {
            let opponent = (action.actor + 1) % 2;
            if state.hands[opponent].is_empty() {
                return;
            }
            let idx = rng.gen_range(0..state.hands[opponent].len());
            let card = state.hands[opponent].remove(idx);
            state.discard_piles[opponent].push(card);
        }),
        // Tails: do nothing
        active_damage_outcome(damage),
    )
}

fn coin_flips_shuffle_opponent_hand_cards(damage: u32, num_coins: usize) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        active_damage_effect_outcome(damage, move |rng, state, action| {
            let opponent = (action.actor + 1) % 2;
            for _ in 0..heads {
                if state.hands[opponent].is_empty() {
                    break;
                }
                let idx = rng.gen_range(0..state.hands[opponent].len());
                let card = state.hands[opponent].remove(idx);
                state.decks[opponent].cards.push(card);
            }
            state.decks[opponent].shuffle(false, rng);
        })
    })
}

/// Teal Mask Ogerpon ex – Energized Leaves:
/// If total energy on both Active Pokémon ≥ threshold, deal extra_damage more.
fn extra_damage_if_combined_active_energy_at_least(
    state: &State,
    base_damage: u32,
    threshold: usize,
    extra_damage: u32,
) -> AttackOutcomes {
    let current_player = state.current_player;
    let opponent = (current_player + 1) % 2;
    let combined = state.get_active(current_player).attached_energy.len()
        + state.get_active(opponent).attached_energy.len();
    let total = if combined >= threshold {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(total)
}

/// Hearthflame Mask Ogerpon – Hearthflame Dance:
/// Flip a coin. If heads, take `energies` from your Energy Zone and attach to 1 Benched Pokémon.
fn coin_flip_charge_bench(
    state: &State,
    base_damage: u32,
    energies: Vec<EnergyType>,
    target_benched_type: Option<EnergyType>,
) -> AttackOutcomes {
    let choices = state
        .enumerate_bench_pokemon(state.current_player)
        .filter(|(_, played_card)| {
            target_benched_type.is_none_or(|energy| played_card.is_type(energy))
        })
        .map(|(in_play_idx, _)| SimpleAction::Attach {
            attachments: energies
                .iter()
                .map(|&energy| (1, energy, in_play_idx))
                .collect(),
            is_turn_energy: false,
        })
        .collect::<Vec<_>>();
    AttackOutcomes::binary_coin(
        active_damage_effect_outcome(base_damage, move |_, state, action| {
            if !choices.is_empty() {
                state
                    .move_generation_stack
                    .push((action.actor, choices.clone()));
            }
        }),
        active_damage_outcome(base_damage),
    )
}

/// Wellspring Mask Ogerpon – Wellspring Dance:
/// Flip a coin. If heads, this attack also does `bench_damage` to 1 of the chosen side's bench.
fn coin_flip_also_choice_bench_damage(
    state: &State,
    opponent: bool,
    active_damage: u32,
    bench_damage: u32,
) -> AttackOutcomes {
    let opponent_player = (state.current_player + 1) % 2;
    let bench_target = if opponent {
        opponent_player
    } else {
        state.current_player
    };
    // Build choices that bundle active + bench damage atomically (avoids stale slot issues).
    let choices: Vec<_> = state
        .enumerate_bench_pokemon(bench_target)
        .map(|(in_play_idx, _)| SimpleAction::ApplyDamage {
            attacking_ref: (state.current_player, 0),
            targets: vec![
                (active_damage, opponent_player, 0),
                (bench_damage, bench_target, in_play_idx),
            ],
            is_from_active_attack: true,
        })
        .collect();

    if choices.is_empty() {
        // No bench targets: coin flip has no effect; always deal active damage.
        return active_damage_doutcome(active_damage);
    }

    // Heads: defer all damage via ApplyDamage choice (atomic KO resolution).
    // Tails: deal active damage directly (bench untouched).
    AttackOutcomes::binary_coin(
        AttackOutcome::effect_only(move |_, state, action| {
            state
                .move_generation_stack
                .push((action.actor, choices.clone()));
        }),
        active_damage_outcome(active_damage),
    )
}

fn extra_damage_if_defender_poisoned(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let damage = if state.get_active(opponent).is_poisoned() {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

fn extra_damage_if_defender_confused(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let damage = if state.get_active(opponent).is_confused() {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

fn extra_damage_if_defender_asleep(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let damage = if state.get_active(opponent).is_asleep() {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

fn mega_ampharos_lightning_lancer(state: &State) -> AttackOutcomes {
    // 100 to the opponent's Active, plus: 1 of the opponent's Benched Pokémon is chosen at random
    // 3 times, doing 20 to each chosen Pokémon.
    random_bench_damage(state, 100, 3, 20)
}

fn extra_damage_if_defender_burned(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let damage = if state.get_active(opponent).is_burned() {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Rotom's Assault Laser: the mirror of `extra_damage_if_tool_attached`, checking the DEFENDER.
fn extra_damage_if_defender_tool_attached(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let damage = if state.get_active(opponent).has_tool_attached() {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Swalot's Swallow Up: the mirror of `extra_damage_if_opponent_hp_more_than_self`.
fn extra_damage_if_opponent_hp_less_than_self(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
) -> AttackOutcomes {
    let attacker = state.get_active(state.current_player);
    let opponent = state.get_active((state.current_player + 1) % 2);
    let damage = if opponent.get_remaining_hp() < attacker.get_remaining_hp() {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Shared by Seviper's Fateful Fang (exact name) and Marowak's Punish (name contains "Team
/// Rocket"): `matches` decides what counts as the right defender.
fn extra_damage_if_defender_name_matches(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
    matches: impl Fn(&str) -> bool,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let name = state.get_active(opponent).get_name();
    let damage = if matches(name.as_str()) {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Stoutland's Dangerous Bite / Araquanid's Dangerous Claws (`want_basic`) and Kangaskhan's
/// Cross-Cut (`!want_basic`). Fossils count as Basic, per `get_stage`.
fn extra_damage_if_defender_stage(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
    want_basic: bool,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let is_basic = get_stage(state.get_active(opponent)) == BASIC_STAGE;
    let damage = if is_basic == want_basic {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Scovillain's Red-Hot Headbutt: the multi-type sibling of `extra_damage_if_defender_type`.
fn extra_damage_if_defender_type_in(
    state: &State,
    base_damage: u32,
    energy_types: &[EnergyType],
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let defender = state.get_active(opponent);
    // A dual-type defender that matches more than one of `energy_types` still adds the bonus once.
    let damage = if energy_types.iter().any(|t| defender.is_type(*t)) {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Bronzong's Psychic Resonance: extra damage if the opponent has ANY Pokémon of the type in play.
fn extra_damage_if_opponent_has_type_in_play(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let damage = if state.num_in_play_of_type(opponent, energy_type) > 0 {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Grumpig's Swaying Dance: extra damage on an exact opponent hand size.
fn extra_damage_if_opponent_hand_size_in(
    state: &State,
    base_damage: u32,
    sizes: &[usize],
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let damage = if sizes.contains(&state.hands[opponent].len()) {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Buzzwole's Ground Beat: extra damage when the opponent's score is exactly `points`.
fn extra_damage_if_opponent_points_equal(
    state: &State,
    base_damage: u32,
    points: u8,
    extra_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let damage = if state.points[opponent] == points {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Grafaiai's Colorful Attack: counts distinct Energy types across ALL of the attacker's Pokémon
/// in play, unlike `extra_damage_if_different_energy_types_attack` which only looks at the active.
fn extra_damage_if_different_energy_types_in_play(
    state: &State,
    base_damage: u32,
    minimum_types: usize,
    extra_damage: u32,
) -> AttackOutcomes {
    let player = state.current_player;
    let distinct = state
        .enumerate_in_play_pokemon(player)
        .flat_map(|(_, pokemon)| pokemon.get_effective_attached_energy(state, player))
        .collect::<HashSet<_>>()
        .len();
    let damage = if distinct >= minimum_types {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(damage)
}

/// Team Rocket's Muk's Poison Absorption: heal the attacker when the defender is Poisoned.
/// The condition is read off the pre-attack board, like the other "if the defender is ..." checks.
fn self_heal_if_defender_poisoned(state: &State, damage: u32, heal: u32) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    if !state.get_active(opponent).is_poisoned() {
        return active_damage_doutcome(damage);
    }
    active_damage_effect_doutcome(damage, move |_, state, action| {
        state.get_active_mut(action.actor).heal(heal);
    })
}

/// Celebi's Temporal Leaves: return the top Evolution card of the opponent's Active Pokémon to
/// their hand, keeping damage counters, Energy and any attached Tool on the Pokémon underneath.
fn devolve_opponent_active(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let Some(active) = state.in_play_pokemon[opponent][0].as_ref() else {
            return;
        };
        // A Pokémon already Knocked Out by this attack is discarded, not devolved.
        if active.is_knocked_out() {
            return;
        }
        let Some(previous) = active.cards_behind.last().cloned() else {
            return; // Not an evolved Pokémon.
        };

        let evolution_card = active.card.clone();
        let damage_counters = active.get_damage_counters();
        let attached_energy = active.attached_energy.clone();
        let attached_tools = active.attached_tools.clone();
        let mut cards_behind = active.cards_behind.clone();
        cards_behind.pop();

        // Like evolving, devolving builds a fresh `PlayedCard`, which clears Special Conditions.
        let mut devolved = to_playable_card(&previous, false);
        devolved.cards_behind = cards_behind;
        devolved.attached_energy = attached_energy;
        devolved.attached_tools = attached_tools;
        devolved.apply_damage(damage_counters);

        state.in_play_pokemon[opponent][0] = Some(devolved);
        state.hands[opponent].push(evolution_card);
        state.refresh_starting_plains_bonus_for_idx(opponent, 0);
        state.refresh_double_grass_bonus_for_player(opponent);
    })
}

/// Regice's Reflect Energy / Swanna's Feathery Cyclone: the attacker picks which Benched Pokémon
/// receives the Energy, so the choice goes on the move generation stack.
fn move_energy_to_one_benched(state: &State, damage: u32, amount: Option<u32>) -> AttackOutcomes {
    let player = state.current_player;
    let attached = state.get_active(player).attached_energy.len() as u32;
    let enough = match amount {
        None => attached > 0,
        Some(n) => attached >= n,
    };
    if !enough || state.enumerate_bench_pokemon(player).next().is_none() {
        return active_damage_doutcome(damage);
    }

    active_damage_effect_doutcome(damage, move |_, state, action| {
        let choices: Vec<SimpleAction> = state
            .enumerate_bench_pokemon(action.actor)
            .map(
                |(to_in_play_idx, _)| SimpleAction::MoveActiveEnergyToBench {
                    to_in_play_idx,
                    amount,
                },
            )
            .collect();
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

/// Alolan Muk ex's Chemical Panic: pick one Special Condition at random from those not already
/// affecting the opponent's Active Pokémon.
fn random_status_from_among(damage: u32, conditions: Vec<StatusCondition>) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let opponent = (action.actor + 1) % 2;
        let Some(active) = state.in_play_pokemon[opponent][0].as_ref() else {
            return;
        };
        let candidates: Vec<StatusCondition> = conditions
            .iter()
            .copied()
            .filter(|condition| !has_status_condition(active, *condition))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let picked = candidates[rng.gen_range(0..candidates.len())];
        state.apply_status_condition(opponent, 0, picked);
    })
}

fn has_status_condition(pokemon: &PlayedCard, condition: StatusCondition) -> bool {
    match condition {
        StatusCondition::Asleep => pokemon.is_asleep(),
        StatusCondition::Burned => pokemon.is_burned(),
        StatusCondition::Confused => pokemon.is_confused(),
        StatusCondition::Paralyzed => pokemon.is_paralyzed(),
        StatusCondition::Poisoned => pokemon.is_poisoned(),
    }
}

/// Quagsire's Amnesia: lock out one randomly chosen attack of the defender for its next turn.
fn disable_random_opponent_active_attack(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let opponent = (action.actor + 1) % 2;
        let Some(active) = state.in_play_pokemon[opponent][0].as_ref() else {
            return;
        };
        let attacks = active.card.get_attacks();
        if attacks.is_empty() {
            return;
        }
        let attack_name = attacks[rng.gen_range(0..attacks.len())].title.clone();
        state
            .get_active_mut(opponent)
            .add_effect(CardEffect::CannotUseAttack(attack_name), 1);
    })
}

/// Ampharos's Zapping Bullet (and, with a bigger spread, Mega Ampharos ex's Lightning Lancer):
/// `active_damage` to the Defending Pokémon plus `times` random hits spread over the opponent's
/// Bench. The bench spread is enumerated into explicit branches so the damage stays data.
fn random_bench_damage(
    state: &State,
    active_damage: u32,
    times: usize,
    damage_per_hit: u32,
) -> AttackOutcomes {
    let actor = state.current_player;
    let opponent = (actor + 1) % 2;
    let bench_targets: Vec<(usize, usize)> = state
        .enumerate_bench_pokemon(opponent)
        .map(|(idx, _)| (opponent, idx))
        .collect();

    let bench_outcomes = enumerate_random_damage_outcomes(&bench_targets, times, damage_per_hit);
    if bench_outcomes.is_empty() {
        // No benched Pokémon to spread to; just hit the active.
        return active_damage_doutcome(active_damage);
    }

    let (probabilities, attack_outcomes): (Vec<f64>, Vec<AttackOutcome>) = bench_outcomes
        .into_iter()
        .map(|(prob, damage_dist)| {
            let mut targets: Vec<(u32, bool, usize)> = damage_dist
                .into_iter()
                .map(|(player, idx, damage)| (damage, player != actor, idx))
                .collect();
            targets.push((active_damage, true, 0)); // Opponent's Active.
            (prob, AttackOutcome::damage(targets))
        })
        .unzip();
    AttackOutcomes::from_parts(probabilities, attack_outcomes)
}

/// Team Rocket's Slowpoke's Scavenge / Lechonk's Follow the Scent.
fn random_card_from_discard_to_hand(
    damage: u32,
    trainer_type: Option<TrainerType>,
    coin_flip: bool,
) -> AttackOutcomes {
    let recover = active_damage_effect_outcome(damage, move |rng, state, action| {
        let matching_indices: Vec<usize> = state.discard_piles[action.actor]
            .iter()
            .enumerate()
            .filter(|(_, card)| hand_card_matches_trainer_type(card, &trainer_type))
            .map(|(idx, _)| idx)
            .collect();
        if matching_indices.is_empty() {
            return;
        }
        let picked = matching_indices[rng.gen_range(0..matching_indices.len())];
        let card = state.discard_piles[action.actor].remove(picked);
        state.hands[action.actor].push(card);
    });
    if coin_flip {
        AttackOutcomes::binary_coin(recover, active_damage_outcome(damage))
    } else {
        AttackOutcomes::single(recover)
    }
}

/// Golurk's Heavy Rocket / Team Rocket's Wobbuffet's Rocket Frenzy. The deck order in `State` is
/// already concrete, so the number of matches among the top cards is known at forecast time; the
/// effect only has to shuffle them back in.
fn reveal_top_damage_per_match(
    state: &State,
    count: usize,
    damage_per_match: u32,
    criterion: &RevealCriterion,
) -> AttackOutcomes {
    let player = state.current_player;
    let matches = state.decks[player]
        .cards
        .iter()
        .take(count)
        .filter(|card| reveal_criterion_matches(card, criterion))
        .count() as u32;

    active_damage_effect_doutcome(matches * damage_per_match, move |rng, state, action| {
        state.decks[action.actor].shuffle(false, rng);
    })
}

/// Vespiquen - Honey Rush: 50 damage for each Sweet Honey revealed from the hand.
fn damage_per_named_card_in_hand(
    state: &State,
    card_name: &str,
    damage_per_card: u32,
) -> AttackOutcomes {
    let revealed = state.hands[state.current_player]
        .iter()
        .filter(|card| card.get_name() == card_name)
        .count() as u32;
    active_damage_doutcome(revealed * damage_per_card)
}

fn reveal_criterion_matches(card: &Card, criterion: &RevealCriterion) -> bool {
    match criterion {
        RevealCriterion::PokemonWithRetreatCostAtLeast(minimum) => matches!(
            card.get_retreat_cost(),
            Some(cost) if matches!(card, Card::Pokemon(_)) && cost.len() >= *minimum
        ),
        RevealCriterion::PokemonWithNameContaining(substring) => {
            matches!(card, Card::Pokemon(_)) && card.get_name().contains(substring.as_str())
        }
    }
}

/// Chatot's Mimic / Mime Jr.'s Mime-y Shuffle.
fn shuffle_hand_and_draw_per_opponent_hand_card(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |rng, state, action| {
        let opponent = (action.actor + 1) % 2;
        let to_draw = state.hands[opponent].len();
        let hand = mem::take(&mut state.hands[action.actor]);
        state.decks[action.actor].cards.extend(hand);
        state.decks[action.actor].shuffle(false, rng);
        for _ in 0..to_draw {
            state.maybe_draw_card(action.actor);
        }
    })
}

/// Sandy Shocks's Pull In and Pound / Team Rocket's Hypno's Entrap: the ATTACKING player picks
/// which of the opponent's Benched Pokémon gets dragged into the Active Spot (and then takes the
/// damage), so the choice goes on the attacker's move generation stack.
fn switch_opponent_bench_in_and_damage(
    state: &State,
    fixed_damage: u32,
    switch_damage: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    if state.enumerate_bench_pokemon(opponent).next().is_none() {
        return active_damage_doutcome(fixed_damage);
    }

    active_damage_effect_doutcome(fixed_damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        let choices: Vec<SimpleAction> = state
            .enumerate_bench_pokemon(opponent)
            .map(
                |(in_play_idx, _)| SimpleAction::SwitchOpponentBenchedThenDamage {
                    in_play_idx,
                    damage: switch_damage,
                },
            )
            .collect();
        if !choices.is_empty() {
            state.move_generation_stack.push((action.actor, choices));
        }
    })
}

fn random_damage_to_opponent_pokemon_per_self_energy(
    state: &State,
    energy_type: EnergyType,
    damage_per_hit: u32,
) -> AttackOutcomes {
    let energy_count = state
        .get_active(state.current_player)
        .attached_energy
        .iter()
        .filter(|&&e| e == energy_type)
        .count();

    if energy_count == 0 {
        return active_damage_doutcome(0);
    }

    let actor = state.current_player;
    let opponent = (actor + 1) % 2;
    let possible_targets: Vec<(usize, usize)> = state
        .enumerate_in_play_pokemon(opponent)
        .map(|(idx, _)| (opponent, idx))
        .collect();
    let outcomes =
        enumerate_random_damage_outcomes(&possible_targets, energy_count, damage_per_hit);
    random_damage_outcomes_to_outcomes(actor, outcomes)
}

/// Damage distribution: Vec of (player, in_play_idx, total_damage)
type DamageDistribution = Vec<(usize, usize, u32)>;
/// Enumerated outcome: (probability, damage_distribution)
type EnumeratedOutcome = (f64, DamageDistribution);

/// Generates forecastable outcomes for random multi-target damage attacks.
/// Given a list of possible targets, enumerates all possible targeting combinations
/// and groups them by damage distribution with correct probabilities.
///
/// Returns a Vec of (probability, damage_distribution) where damage_distribution
/// is a sorted Vec of (player, in_play_idx, total_damage).
pub(crate) fn enumerate_random_damage_outcomes(
    possible_targets: &[(usize, usize)],
    times: usize,
    damage_per_hit: u32,
) -> Vec<EnumeratedOutcome> {
    let n = possible_targets.len();
    if n == 0 {
        return vec![];
    }

    // Only how many hits each target takes matters, so enumerate those splits
    // (k_1 + ... + k_n = times) instead of all n^times hit sequences: a split occurs in
    // times! / (k_1! ... k_n!) of the equally likely sequences. The number of hits can grow
    // with the game state (one per attached Energy), so the sequence count was unbounded:
    // 4 targets and 12 hits are 16.8M sequences but only 455 splits.
    let mut ln_factorial = vec![0.0f64; times + 1];
    for k in 1..=times {
        ln_factorial[k] = ln_factorial[k - 1] + (k as f64).ln();
    }
    let mut outcome_groups: BTreeMap<DamageDistribution, f64> = BTreeMap::new();
    let mut hits = vec![0usize; n];
    enumerate_hit_splits(0, times, &mut hits, &mut |hits: &[usize]| {
        let ln_ways = ln_factorial[times] - hits.iter().map(|&k| ln_factorial[k]).sum::<f64>();
        let probability = (ln_ways - times as f64 * (n as f64).ln()).exp();
        let mut damage: BTreeMap<(usize, usize), u32> = BTreeMap::new();
        for (&target, &count) in possible_targets.iter().zip(hits) {
            if count > 0 {
                *damage.entry(target).or_insert(0) += damage_per_hit * count as u32;
            }
        }
        let key: DamageDistribution = damage.into_iter().map(|((p, i), d)| (p, i, d)).collect();
        *outcome_groups.entry(key).or_insert(0.0) += probability;
    });

    outcome_groups
        .into_iter()
        .map(|(dist, prob)| (prob, dist))
        .collect()
}

/// Calls `visit` with every way to split `left` hits over targets `target..` (earlier
/// targets' counts are already in `hits`).
fn enumerate_hit_splits(
    target: usize,
    left: usize,
    hits: &mut [usize],
    visit: &mut dyn FnMut(&[usize]),
) {
    if target == hits.len() - 1 {
        hits[target] = left;
        visit(hits);
        return;
    }
    for count in 0..=left {
        hits[target] = count;
        enumerate_hit_splits(target + 1, left - count, hits, visit);
    }
}

/// Converts enumerated damage outcomes (with absolute player indices) into structured
/// `AttackOutcomes`, expressing each target as `(damage, is_opponent, idx)` relative to the
/// acting player.
fn random_damage_outcomes_to_outcomes(
    acting_player: usize,
    outcomes: Vec<EnumeratedOutcome>,
) -> AttackOutcomes {
    if outcomes.is_empty() {
        return AttackOutcomes::single(AttackOutcome::noop());
    }

    let mut probabilities = Vec::with_capacity(outcomes.len());
    let mut attack_outcomes = Vec::with_capacity(outcomes.len());

    for (prob, damage_dist) in outcomes {
        probabilities.push(prob);
        let targets = damage_dist
            .into_iter()
            .map(|(player, idx, damage)| (damage, player != acting_player, idx))
            .collect();
        attack_outcomes.push(AttackOutcome::damage(targets));
    }

    AttackOutcomes::from_parts(probabilities, attack_outcomes)
}

/// Random spread damage attack (e.g., Draco Meteor, Spurt Fire).
/// Always targets all opponent Pokemon. Optionally includes own bench.
fn random_spread_damage(
    state: &State,
    times: usize,
    damage_per_hit: u32,
    include_own_bench: bool,
) -> AttackOutcomes {
    let actor = state.current_player;
    let opponent = (actor + 1) % 2;

    // Always include all opponent Pokemon
    let mut possible_targets: Vec<(usize, usize)> = state
        .enumerate_in_play_pokemon(opponent)
        .map(|(idx, _)| (opponent, idx))
        .collect();

    // Optionally add own bench (never own active - that's the attacker)
    if include_own_bench {
        for (idx, _) in state.enumerate_bench_pokemon(actor) {
            possible_targets.push((actor, idx));
        }
    }

    let outcomes = enumerate_random_damage_outcomes(&possible_targets, times, damage_per_hit);
    random_damage_outcomes_to_outcomes(actor, outcomes)
}

fn switch_self_with_bench(state: &State, damage: u32, optional: bool) -> AttackOutcomes {
    let mut choices: Vec<_> = state
        .enumerate_bench_pokemon(state.current_player)
        .map(|(in_play_idx, _)| SimpleAction::Activate {
            player: state.current_player,
            in_play_idx,
        })
        .collect();
    if optional && !choices.is_empty() {
        choices.push(SimpleAction::Noop);
    }

    AttackOutcomes::single(AttackOutcome::damage_then_effect(
        vec![(damage, true, 0)],
        move |_, state, action| {
            // Push choices for switching if there are benched Pokemon and the attacking Pokemon
            // is still alive (after possible counterdamage).
            let attacker_alive = state.in_play_pokemon[action.actor][0]
                .as_ref()
                .is_some_and(|p| !p.is_knocked_out());
            if !choices.is_empty() && attacker_alive {
                state
                    .move_generation_stack
                    .push((action.actor, choices.clone()));
            }
        },
    ))
}

/// Mega Steelix ex - Adamantine Rolling: Deals damage and applies multiple card effects
fn damage_and_multiple_card_effects_attack(
    damage: u32,
    opponent: bool,
    effects: Vec<CardEffect>,
    effect_duration: u8,
) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let player = if opponent {
            (action.actor + 1) % 2
        } else {
            action.actor
        };
        for effect in effects.iter() {
            state.add_effect_to_in_play(player, 0, effect.clone(), effect_duration);
        }
    })
}

/// Mega Lopunny ex - Rapid Smashers: Flips coins for damage and always inflicts status
fn damage_for_each_heads_with_status_attack(
    include_fixed_damage: bool,
    damage_per_head: u32,
    num_coins: usize,
    attack: &Attack,
    status: StatusCondition,
) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        let damage = if include_fixed_damage {
            attack.fixed_damage + (heads as u32 * damage_per_head)
        } else {
            heads as u32 * damage_per_head
        };
        active_damage_effect_outcome(damage, build_status_effect(status))
    })
}

/// Alolan Marowak - Burning Bonemerang - Flips coins for damage and inflicts status if at least 1 heads
fn damage_for_each_heads_with_status_at_least_attack(
    num_coins: usize,
    damage_per_head: u32,
    status: StatusCondition,
    min_heads: usize,
) -> AttackOutcomes {
    AttackOutcomes::binomial_by_heads(num_coins, move |heads| {
        let damage = heads as u32 * damage_per_head;
        if heads >= min_heads {
            active_damage_effect_outcome(damage, build_status_effect(status))
        } else {
            active_damage_outcome(damage)
        }
    })
}

/// Mega Blastoise ex - Triple Bombardment: Conditional bench damage based on extra energy
fn conditional_bench_damage_attack(
    state: &State,
    attack: &Attack,
    required_extra_energy: Vec<EnergyType>,
    bench_damage: u32,
    num_bench_targets: usize,
    opponent: bool,
) -> AttackOutcomes {
    let pokemon = state.get_active(state.current_player);
    let cost_with_extra_energy = attack
        .energy_required
        .iter()
        .cloned()
        .chain(required_extra_energy.iter().cloned())
        .collect::<Vec<EnergyType>>();

    let has_extra_energy = contains_energy(
        pokemon,
        &cost_with_extra_energy,
        state,
        state.current_player,
    );

    if has_extra_energy {
        let opponent_player = (state.current_player + 1) % 2;
        let bench_target = if opponent {
            opponent_player
        } else {
            state.current_player
        };
        let benched: Vec<usize> = state
            .enumerate_bench_pokemon(bench_target)
            .map(|(idx, _)| idx)
            .collect();

        // Only create choices with bench damage if there are enough bench targets
        // Otherwise, just apply active damage without creating choices
        if benched.len() >= num_bench_targets {
            let choices: Vec<_> = if num_bench_targets == 1 {
                benched
                    .iter()
                    .map(|&bench_idx| {
                        let targets = vec![
                            (attack.fixed_damage, opponent_player, 0),
                            (bench_damage, bench_target, bench_idx),
                        ];
                        SimpleAction::ApplyDamage {
                            attacking_ref: (state.current_player, 0),
                            targets,
                            is_from_active_attack: true,
                        }
                    })
                    .collect()
            } else if num_bench_targets == 2 {
                let mut choices = Vec::new();
                for i in 0..benched.len() {
                    for j in (i + 1)..benched.len() {
                        let targets = vec![
                            (attack.fixed_damage, opponent_player, 0),
                            (bench_damage, bench_target, benched[i]),
                            (bench_damage, bench_target, benched[j]),
                        ];
                        choices.push(SimpleAction::ApplyDamage {
                            attacking_ref: (state.current_player, 0),
                            targets,
                            is_from_active_attack: true,
                        });
                    }
                }
                choices
            } else {
                vec![]
            };

            AttackOutcomes::single_effect(move |_, state, action| {
                if !choices.is_empty() {
                    state
                        .move_generation_stack
                        .push((action.actor, choices.clone()));
                }
            })
        } else {
            // Not enough bench targets, just apply damage to active without creating choices
            active_damage_doutcome(attack.fixed_damage)
        }
    } else {
        active_damage_doutcome(attack.fixed_damage)
    }
}

/// Xerneas - Geoburst: Damage reduced by self damage
fn damage_reduced_by_self_damage_attack(state: &State, attack: &Attack) -> AttackOutcomes {
    let active = state.get_active(state.current_player);
    let damage_taken = active.get_damage_counters();
    let actual_damage = attack.fixed_damage.saturating_sub(damage_taken);
    active_damage_doutcome(actual_damage)
}

/// Kabutops - Leech Life: heal the same aount of damage dealt.
fn heal_equal_to_damage_dealt_attack(damage: u32) -> AttackOutcomes {
    let hp_before = Rc::new(Cell::new(0));
    AttackOutcomes::single(AttackOutcome::damage_with_pre_and_post(
        vec![(damage, true, 0)],
        {
            let hp_before = Rc::clone(&hp_before);
            move |_, state, action| {
                let opponent = (action.actor + 1) % 2;
                hp_before.set(state.get_active(opponent).get_remaining_hp());
            }
        },
        {
            let hp_before = Rc::clone(&hp_before);
            move |_, state, action| {
                let opponent = (action.actor + 1) % 2;
                let dealt = hp_before
                    .get()
                    .saturating_sub(state.get_active(opponent).get_remaining_hp());
                state.get_active_mut(action.actor).heal(dealt);
            }
        },
    ))
}

#[cfg(test)]
mod tests {

    use rand::{rngs::StdRng, SeedableRng};

    use crate::{
        actions::{Action, SimpleAction},
        card_ids::CardId,
        models::{Attack, EnergyType, PlayedCard},
        State,
    };

    use super::extra_or_self_damage_attack;

    #[test]
    fn test_extra_or_self_damage_attack_double_ko_promotes() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = State::default();

        state.current_player = 0;
        state.turn_count = 3;

        // Attacker (Electabuzz) at 20 HP, with bench for promotion
        state.in_play_pokemon[0][0] = Some(
            PlayedCard::from_id(CardId::A1101Electabuzz)
                .with_energy(vec![EnergyType::Lightning, EnergyType::Lightning])
                .with_remaining_hp(20),
        );
        state.in_play_pokemon[0][1] = Some(PlayedCard::from_id(CardId::A1001Bulbasaur));

        // Opponent active at 40 HP so base damage KOs, with bench for promotion
        state.in_play_pokemon[1][0] =
            Some(PlayedCard::from_id(CardId::A1001Bulbasaur).with_remaining_hp(40));
        state.in_play_pokemon[1][1] = Some(PlayedCard::from_id(CardId::A1001Bulbasaur));

        let action = Action {
            actor: 0,
            action: SimpleAction::Attack(Attack {
                energy_required: vec![],
                title: String::new(),
                fixed_damage: 0,
                effect: None,
            }),
            is_stack: false,
        };

        let (_probs, mut muts) = extra_or_self_damage_attack(40, 40, 20).into_branches();
        // Tails outcome: base damage + self damage
        let mutation = muts.remove(1);
        mutation(&mut rng, &mut state, &action);

        // Both actives should be knocked out
        assert!(state.in_play_pokemon[0][0].is_none());
        assert!(state.in_play_pokemon[1][0].is_none());

        let mut has_promo_0 = false;
        let mut has_promo_1 = false;
        for (player, actions) in state.move_generation_stack.iter() {
            if actions
                .iter()
                .any(|a| matches!(a, SimpleAction::Activate { .. }))
            {
                if *player == 0 {
                    has_promo_0 = true;
                } else if *player == 1 {
                    has_promo_1 = true;
                }
            }
        }

        assert!(has_promo_0, "Expected promotion for player 0");
        assert!(has_promo_1, "Expected promotion for player 1");
    }

    #[test]
    fn test_extra_or_self_damage_attack_self_ko_promotes_attacker() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = State::default();

        state.current_player = 0;
        state.turn_count = 3;

        // Attacker (Electabuzz) at 20 HP, with bench for promotion
        state.in_play_pokemon[0][0] = Some(
            PlayedCard::from_id(CardId::A1101Electabuzz)
                .with_energy(vec![EnergyType::Lightning, EnergyType::Lightning])
                .with_remaining_hp(20),
        );
        state.in_play_pokemon[0][1] = Some(PlayedCard::from_id(CardId::A1001Bulbasaur));

        // Opponent active survives base damage
        state.in_play_pokemon[1][0] = Some(PlayedCard::from_id(CardId::A1001Bulbasaur));

        let action = Action {
            actor: 0,
            action: SimpleAction::Attack(Attack {
                energy_required: vec![],
                title: String::new(),
                fixed_damage: 0,
                effect: None,
            }),
            is_stack: false,
        };

        let (_probs, mut muts) = extra_or_self_damage_attack(40, 40, 20).into_branches();
        // Tails outcome: base damage + self damage
        let mutation = muts.remove(1);
        mutation(&mut rng, &mut state, &action);

        // Attacker active should be knocked out, opponent active should remain
        assert!(state.in_play_pokemon[0][0].is_none());
        assert!(state.in_play_pokemon[1][0].is_some());

        let has_promo_0 = state.move_generation_stack.iter().any(|(player, actions)| {
            *player == 0
                && actions
                    .iter()
                    .any(|a| matches!(a, SimpleAction::Activate { .. }))
        });
        let has_promo_1 = state.move_generation_stack.iter().any(|(player, actions)| {
            *player == 1
                && actions
                    .iter()
                    .any(|a| matches!(a, SimpleAction::Activate { .. }))
        });

        assert!(has_promo_0, "Expected promotion for player 0");
        assert!(!has_promo_1, "Did not expect promotion for player 1");
    }
}

/// Porygon-Z - Cyberjack: Extra damage per trainer in opponent deck
fn extra_damage_per_trainer_in_opponent_deck_attack(
    state: &State,
    base_damage: u32,
    damage_per_trainer: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let trainer_count = state.decks[opponent]
        .cards
        .iter()
        .filter(|card| matches!(card, Card::Trainer(_)))
        .count() as u32;
    let total_damage = base_damage + (trainer_count * damage_per_trainer);
    active_damage_doutcome(total_damage)
}

/// Chandelure - Past Friends: Extra damage per Supporter in your discard pile.
fn extra_damage_per_trainer_type_in_discard_attack(
    state: &State,
    base_damage: u32,
    trainer_type: TrainerType,
    damage_per_card: u32,
) -> AttackOutcomes {
    let card_count = state.discard_piles[state.current_player]
        .iter()
        .filter(|card| {
            matches!(
                card,
                Card::Trainer(trainer) if trainer.trainer_card_type == trainer_type
            )
        })
        .count() as u32;
    let total_damage = base_damage + (card_count * damage_per_card);
    active_damage_doutcome(total_damage)
}

fn extra_damage_per_pokemon_type_in_discard_attack(
    state: &State,
    base_damage: u32,
    energy_type: EnergyType,
    damage_per_pokemon: u32,
) -> AttackOutcomes {
    let pokemon_count = state.discard_piles[state.current_player]
        .iter()
        .filter(|card| matches!(card, Card::Pokemon(pokemon) if pokemon.is_type(energy_type)))
        .count() as u32;
    let total_damage = base_damage + (pokemon_count * damage_per_pokemon);
    active_damage_doutcome(total_damage)
}

// Hisuian Zoroark ex - Spiteful Illusion: Extra damage per Pokemon in own discard pile
fn extra_damage_per_pokemon_in_discard_attack(
    state: &State,
    base_damage: u32,
    damage_per_pokemon: u32,
) -> AttackOutcomes {
    let pokemon_count = state.discard_piles[state.current_player]
        .iter()
        .filter(|card| matches!(card, Card::Pokemon(_)))
        .count() as u32;
    let total_damage = base_damage + (pokemon_count * damage_per_pokemon);
    active_damage_doutcome(total_damage)
}

/// Mega Manectric ex - Lightning Accelerator: Extra damage per point you have gotten
fn extra_damage_per_own_point_attack(
    state: &State,
    base_damage: u32,
    damage_per_point: u32,
) -> AttackOutcomes {
    let points = state.points[state.current_player] as u32;
    let total_damage = base_damage + (points * damage_per_point);
    active_damage_doutcome(total_damage)
}

/// Luxray's Revenge Blast: Extra damage per point the opponent has gotten
fn extra_damage_per_opponent_point_attack(
    state: &State,
    base_damage: u32,
    damage_per_point: u32,
) -> AttackOutcomes {
    let opponent = (state.current_player + 1) % 2;
    let points = state.points[opponent] as u32;
    let total_damage = base_damage + (points * damage_per_point);
    active_damage_doutcome(total_damage)
}

/// Sunflora - Quick-Grow Beam: Extra damage if specific card in discard
fn extra_damage_if_card_in_discard_attack(
    state: &State,
    base_damage: u32,
    card_name: String,
    extra_damage: u32,
) -> AttackOutcomes {
    // Matches any card in the discard pile by name, Trainer or Pokémon (e.g. Sunflora's
    // Quick-Grow Beam names an Item, Illumise's Ire-Fly names Volbeat).
    let has_card_in_discard = state.discard_piles[state.current_player]
        .iter()
        .any(|card| card.get_name() == card_name);
    let total_damage = if has_card_in_discard {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_doutcome(total_damage)
}

/// Magnezone - Mirror Shot: Coin flip to block opponent attack next turn
fn coin_flip_to_block_attack_next_turn(damage: u32) -> AttackOutcomes {
    active_damage_effect_doutcome(damage, move |_, state, action| {
        let opponent = (action.actor + 1) % 2;
        state.add_effect_to_in_play(opponent, 0, CardEffect::CoinFlipToBlockAttack, 1);
    })
}

fn first_attack_bonus_turn_effect(
    state: &State,
    base_damage: u32,
    effect: TurnEffect,
    duration: u8,
) -> AttackOutcomes {
    let is_first = state.in_play_pokemon[state.current_player][0]
        .as_ref()
        .map(|p| !p.has_attacked_since_play)
        .unwrap_or(false);
    active_damage_effect_doutcome(base_damage, move |_, state, action| {
        if is_first {
            state.add_turn_effect(effect.clone(), duration);
        }
        if let Some(attacker) = state.in_play_pokemon[action.actor][0].as_mut() {
            attacker.has_attacked_since_play = true;
        }
    })
}

fn first_attack_bonus_damage_and_status(
    state: &State,
    base_damage: u32,
    extra_damage: u32,
    conditions: Vec<StatusCondition>,
) -> AttackOutcomes {
    let is_first = state.in_play_pokemon[state.current_player][0]
        .as_ref()
        .map(|p| !p.has_attacked_since_play)
        .unwrap_or(false);
    let damage = if is_first {
        base_damage + extra_damage
    } else {
        base_damage
    };
    active_damage_effect_doutcome(damage, move |_, state, action| {
        if is_first {
            let opponent = (action.actor + 1) % 2;
            for status in &conditions {
                state.apply_status_condition(opponent, 0, *status);
            }
        }
        if let Some(attacker) = state.in_play_pokemon[action.actor][0].as_mut() {
            attacker.has_attacked_since_play = true;
        }
    })
}

#[cfg(test)]
mod test {

    use rand::{rngs::StdRng, SeedableRng};

    use crate::{
        actions::Action, card_ids::CardId, database::get_card_by_enum, hooks::to_playable_card,
        models::Attack,
    };

    use super::*;

    #[test]
    fn test_arceus_does_90_damage() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = State::default();
        let action = Action {
            actor: 0,
            action: SimpleAction::Attack(Attack {
                energy_required: vec![],
                title: String::new(),
                fixed_damage: 0,
                effect: None,
            }),
            is_stack: false,
        };

        let receiver = get_card_by_enum(CardId::A1003Venusaur); // 160 hp
        state.in_play_pokemon[1][0] = Some(to_playable_card(&receiver, false));
        let attacker = get_card_by_enum(CardId::A2a071ArceusEx);
        state.in_play_pokemon[0][0] = Some(to_playable_card(&attacker, false));
        let some_base_pokemon = get_card_by_enum(CardId::A1001Bulbasaur);
        state.in_play_pokemon[0][1] = Some(to_playable_card(&some_base_pokemon, false));

        let (_, mut lazy_mutations) =
            bench_count_damage_attack(&state, 70, true, 20, None, &BenchSide::YourBench)
                .into_branches();
        lazy_mutations.remove(0)(&mut rng, &mut state, &action);

        assert_eq!(state.get_active(1).get_remaining_hp(), 70);
    }

    #[test]
    fn test_generate_energy_distributions() {
        // 1 pokemon, 1 head
        let fire_pokemon = vec![1];
        let choices = generate_energy_distributions(&fire_pokemon, 1, EnergyType::Fire);
        assert_eq!(choices.len(), 1);
        if let SimpleAction::Attach { attachments, .. } = &choices[0] {
            assert_eq!(attachments, &[(1, EnergyType::Fire, 1)]);
        } else {
            panic!("Expected SimpleAction::Attach");
        }

        // 1 pokemon, 2 heads
        let choices = generate_energy_distributions(&fire_pokemon, 2, EnergyType::Fire);
        assert_eq!(choices.len(), 1);
        if let SimpleAction::Attach { attachments, .. } = &choices[0] {
            assert_eq!(attachments, &[(2, EnergyType::Fire, 1)]);
        } else {
            panic!("Expected SimpleAction::Attach");
        }

        // 2 pokemon, 2 heads
        let fire_pokemon = vec![1, 2];
        let choices = generate_energy_distributions(&fire_pokemon, 2, EnergyType::Fire);
        assert_eq!(choices.len(), 3);
        let expected_distributions = [
            vec![(2, EnergyType::Fire, 2)],
            vec![(1, EnergyType::Fire, 1), (1, EnergyType::Fire, 2)],
            vec![(2, EnergyType::Fire, 1)],
        ];
        for (i, choice) in choices.iter().enumerate() {
            if let SimpleAction::Attach { attachments, .. } = choice {
                assert_eq!(attachments, &expected_distributions[i]);
            } else {
                panic!("Expected SimpleAction::Attach");
            }
        }

        // 2 pokemon, 3 heads
        let choices = generate_energy_distributions(&fire_pokemon, 3, EnergyType::Fire);
        assert_eq!(choices.len(), 4);
        let expected_distributions = [
            vec![(3, EnergyType::Fire, 2)],
            vec![(1, EnergyType::Fire, 1), (2, EnergyType::Fire, 2)],
            vec![(2, EnergyType::Fire, 1), (1, EnergyType::Fire, 2)],
            vec![(3, EnergyType::Fire, 1)],
        ];
        for (i, choice) in choices.iter().enumerate() {
            if let SimpleAction::Attach { attachments, .. } = choice {
                assert_eq!(attachments, &expected_distributions[i]);
            } else {
                panic!("Expected SimpleAction::Attach");
            }
        }

        // 3 pokemon, 2 heads
        let fire_pokemon = vec![1, 2, 3];
        let choices = generate_energy_distributions(&fire_pokemon, 2, EnergyType::Fire);
        assert_eq!(choices.len(), 6);
        let expected_distributions = [
            vec![(2, EnergyType::Fire, 3)],
            vec![(1, EnergyType::Fire, 2), (1, EnergyType::Fire, 3)],
            vec![(2, EnergyType::Fire, 2)],
            vec![(1, EnergyType::Fire, 1), (1, EnergyType::Fire, 3)],
            vec![(1, EnergyType::Fire, 1), (1, EnergyType::Fire, 2)],
            vec![(2, EnergyType::Fire, 1)],
        ];
        for (i, choice) in choices.iter().enumerate() {
            if let SimpleAction::Attach { attachments, .. } = choice {
                assert_eq!(attachments, &expected_distributions[i]);
            } else {
                panic!("Expected SimpleAction::Attach");
            }
        }
    }

    #[test]
    fn test_flip_until_tails_probabilities() {
        // Test that flip_until_tails_attack generates correct probabilities
        let (probabilities, _mutations) = flip_until_tails_attack(20).into_branches();

        // Check that we have 9 outcomes (0 to 8 heads)
        assert_eq!(probabilities.len(), 9);

        // Check first few probabilities match geometric distribution
        // P(0 heads) = 0.5, P(1 heads) = 0.25, P(2 heads) = 0.125, etc.
        assert!((probabilities[0] - 0.5).abs() < 0.001);
        assert!((probabilities[1] - 0.25).abs() < 0.001);
        assert!((probabilities[2] - 0.125).abs() < 0.001);

        // Check probabilities sum to approximately 1
        let sum: f64 = probabilities.iter().sum();
        assert!((sum - 1.0).abs() < 0.001);
    }

    /// Forecast the given attacker's flip-until-tails attack through the real effect map, apply the
    /// `heads`-th outcome, and return the damage dealt to a 160-HP receiver (which survives every
    /// outcome tested here). Exercises the full card -> EFFECT_MECHANIC_MAP -> mechanic pipeline.
    fn flip_until_tails_map_damage(attacker_id: CardId, heads: usize) -> u32 {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = State::default();
        let attacker = get_card_by_enum(attacker_id);
        let receiver = get_card_by_enum(CardId::A1003Venusaur); // 160 HP, no Fire weakness triggered
        state.in_play_pokemon[0][0] = Some(to_playable_card(&attacker, false));
        state.in_play_pokemon[1][0] = Some(to_playable_card(&receiver, false));
        let attack = state
            .get_active(0)
            .get_attacks()
            .iter()
            .find(|a| {
                a.effect
                    .as_deref()
                    .is_some_and(|e| e.contains("until you get tails"))
            })
            .cloned()
            .expect("attacker should have a flip-until-tails attack");
        let mechanic = EFFECT_MECHANIC_MAP
            .get(attack.effect.as_deref().unwrap())
            .expect("flip-until-tails effect should be mapped");
        let (_probabilities, mut mutations) =
            forecast_effect_attack_by_mechanic(&state, &attack, mechanic).into_branches();
        let action = Action {
            actor: 0,
            action: SimpleAction::Attack(attack.clone()),
            is_stack: false,
        };
        mutations.remove(heads)(&mut rng, &mut state, &action);
        160 - state.get_active(1).get_remaining_hp()
    }

    #[test]
    fn test_flip_until_tails_family_effect_map_wiring() {
        // "N more damage for each heads" -> bonus mechanic (base from fixed_damage);
        // "N damage for each heads" -> base-less mechanic.
        assert!(matches!(
            EFFECT_MECHANIC_MAP.get(
                "Flip a coin until you get tails. This attack does 30 more damage for each heads."
            ),
            Some(Mechanic::FlipUntilTailsBonusDamage {
                damage_per_heads: 30
            })
        ));
        assert!(matches!(
            EFFECT_MECHANIC_MAP.get(
                "Flip a coin until you get tails. This attack does 40 more damage for each heads."
            ),
            Some(Mechanic::FlipUntilTailsBonusDamage {
                damage_per_heads: 40
            })
        ));
        assert!(matches!(
            EFFECT_MECHANIC_MAP
                .get("Flip a coin until you get tails. This attack does 40 damage for each heads."),
            Some(Mechanic::FlipUntilTailsDamage {
                damage_per_heads: 40
            })
        ));
        assert!(matches!(
            EFFECT_MECHANIC_MAP
                .get("Flip a coin until you get tails. This attack does 70 damage for each heads."),
            Some(Mechanic::FlipUntilTailsDamage {
                damage_per_heads: 70
            })
        ));
    }

    #[test]
    fn test_flip_until_tails_bonus_attack_adds_base_and_scales() {
        // Same geometric shape as the base mechanic: 9 outcomes (0..=8 heads).
        let (probabilities, _mutations) = flip_until_tails_bonus_attack(50, 30).into_branches();
        assert_eq!(probabilities.len(), 9);

        // Base is dealt even on an immediate tails; each heads adds `damage_per_heads`.
        let attacker = get_card_by_enum(CardId::B3a051IronTreads);
        let receiver = get_card_by_enum(CardId::A1003Venusaur); // 160 HP
        for (heads, expected_damage) in [(0usize, 50u32), (1, 80), (2, 110)] {
            let mut rng = StdRng::seed_from_u64(0);
            let mut state = State::default();
            state.in_play_pokemon[0][0] = Some(to_playable_card(&attacker, false));
            state.in_play_pokemon[1][0] = Some(to_playable_card(&receiver, false));
            let (_probabilities, mut mutations) =
                flip_until_tails_bonus_attack(50, 30).into_branches();
            let action = Action {
                actor: 0,
                action: SimpleAction::Attack(Attack {
                    energy_required: vec![],
                    title: String::new(),
                    fixed_damage: 0,
                    effect: None,
                }),
                is_stack: false,
            };
            mutations.remove(heads)(&mut rng, &mut state, &action);
            assert_eq!(
                state.get_active(1).get_remaining_hp(),
                160 - expected_damage,
                "{heads} heads should deal 50 + {heads}*30"
            );
        }
    }

    #[test]
    fn test_flip_until_tails_bonus_base_comes_from_card_fixed_damage() {
        // Iron Treads (50 base) and Rayquaza (70 base) share the exact "30 more" effect text but
        // different `fixed_damage` -> the base must come from the card, not a constant in the map.
        assert_eq!(flip_until_tails_map_damage(CardId::B3a051IronTreads, 0), 50);
        assert_eq!(flip_until_tails_map_damage(CardId::B3a051IronTreads, 1), 80);
        assert_eq!(flip_until_tails_map_damage(CardId::PA063Rayquaza, 0), 70);
        assert_eq!(flip_until_tails_map_damage(CardId::PA063Rayquaza, 1), 100);
        // "40 more" cluster.
        assert_eq!(
            flip_until_tails_map_damage(CardId::A2125LickilickyEx, 0),
            100
        );
        assert_eq!(
            flip_until_tails_map_damage(CardId::A2125LickilickyEx, 1),
            140
        );

        // No-base ("N damage for each heads") cards deal nothing on an immediate tails.
        assert_eq!(flip_until_tails_map_damage(CardId::B1211Wooloo, 0), 0);
        assert_eq!(flip_until_tails_map_damage(CardId::B1211Wooloo, 1), 40);
        assert_eq!(
            flip_until_tails_map_damage(CardId::A3118AlolanDugtrio, 0),
            0
        );
        assert_eq!(
            flip_until_tails_map_damage(CardId::A3118AlolanDugtrio, 1),
            70
        );
    }

    #[test]
    fn test_fixed_coin_probabilistic_attack() {
        // Test Jolteon Pin Missile (4 coins, 40 damage each)
        let (probabilities, _mutations) = AttackOutcomes::binomial_by_heads(4, |heads| {
            active_damage_outcome((heads as u32) * 40)
        })
        .into_branches();

        // Check we have 5 outcomes (0 to 4 heads)
        assert_eq!(probabilities.len(), 5);

        // Check that probabilities match expected binomial distribution for 4 coins
        assert!((probabilities[0] - 0.0625).abs() < 0.001); // 0 heads
        assert!((probabilities[1] - 0.25).abs() < 0.001); // 1 heads
        assert!((probabilities[2] - 0.375).abs() < 0.001); // 2 heads
        assert!((probabilities[3] - 0.25).abs() < 0.001); // 3 heads
        assert!((probabilities[4] - 0.0625).abs() < 0.001); // 4 heads
    }

    #[test]
    fn test_celebi_powerful_bloom_probabilities() {
        // Test with 2 energy attached (2 coins)
        let mut state = State::default();

        // Set up a Pokemon in the active position
        let celebi = get_card_by_enum(CardId::A1a003CelebiEx);
        state.in_play_pokemon[0][0] = Some(to_playable_card(&celebi, false));

        state.attach_energy_from_zone(0, 0, EnergyType::Grass, 1, false);
        state.attach_energy_from_zone(0, 0, EnergyType::Fire, 1, false);

        let (probabilities, _mutations) = celebi_powerful_bloom(&state).into_branches();

        // Should have 3 outcomes (0, 1, 2 heads)
        assert_eq!(probabilities.len(), 3);

        // Check probabilities for 2 coins: 0.25, 0.5, 0.25
        assert!((probabilities[0] - 0.25).abs() < 0.001); // 0 heads: C(2,0) / 4 = 1/4
        assert!((probabilities[1] - 0.5).abs() < 0.001); // 1 heads: C(2,1) / 4 = 2/4
        assert!((probabilities[2] - 0.25).abs() < 0.001); // 2 heads: C(2,2) / 4 = 1/4

        // Test with no energy attached
        let mut state_no_energy = State::default();
        state_no_energy.in_play_pokemon[0][0] = Some(to_playable_card(&celebi, false));
        let (probabilities_no_energy, _) = celebi_powerful_bloom(&state_no_energy).into_branches();

        // Should have 1 outcome (0 damage)
        assert_eq!(probabilities_no_energy.len(), 1);
        assert!((probabilities_no_energy[0] - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_binomial_coefficient() {
        assert_eq!(Outcomes::binomial_coefficient(0, 0), 1);
        assert_eq!(Outcomes::binomial_coefficient(1, 0), 1);
        assert_eq!(Outcomes::binomial_coefficient(1, 1), 1);
        assert_eq!(Outcomes::binomial_coefficient(2, 0), 1);
        assert_eq!(Outcomes::binomial_coefficient(2, 1), 2);
        assert_eq!(Outcomes::binomial_coefficient(2, 2), 1);
        assert_eq!(Outcomes::binomial_coefficient(4, 2), 6);
        assert_eq!(Outcomes::binomial_coefficient(5, 3), 10);
        assert_eq!(Outcomes::binomial_coefficient(6, 2), 15);
    }

    #[test]
    fn test_single_coin_attacks() {
        // Test Ponyta Stomp (1 coin, 0 or 30 damage)
        let (probabilities, _mutations) =
            AttackOutcomes::binary_coin(active_damage_outcome(30), active_damage_outcome(0))
                .into_branches();
        assert_eq!(probabilities.len(), 2);
        assert!((probabilities[0] - 0.5).abs() < 0.001);
        assert!((probabilities[1] - 0.5).abs() < 0.001);

        // Test Rapidash Rising Lunge (1 coin, 0 or 60 damage)
        let (probabilities, _mutations) =
            AttackOutcomes::binary_coin(active_damage_outcome(60), active_damage_outcome(0))
                .into_branches();
        assert_eq!(probabilities.len(), 2);
        assert!((probabilities[0] - 0.5).abs() < 0.001);
        assert!((probabilities[1] - 0.5).abs() < 0.001);

        // Test Mankey Focus Fist (1 coin, 0 or 50 damage)
        let (probabilities, _mutations) =
            AttackOutcomes::binary_coin(active_damage_outcome(50), active_damage_outcome(0))
                .into_branches();
        assert_eq!(probabilities.len(), 2);
        assert!((probabilities[0] - 0.5).abs() < 0.001);
        assert!((probabilities[1] - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_guzzlord_grindcore_does_not_respect_oricorio_safeguard() {
        // Test that Guzzlord ex's Grindcore attack does damage to Oricorio
        // despite Oricorio's Safeguard ability (which should prevent damage from ex Pokemon)
        // The first mutation (0 heads, immediate tails) should still do 30 damage
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = State::default();
        let action = Action {
            actor: 0,
            action: SimpleAction::Attack(Attack {
                energy_required: vec![],
                title: String::new(),
                fixed_damage: 0,
                effect: None,
            }),
            is_stack: false,
        };

        // Set up Oricorio (with Safeguard ability) as the opponent's active
        let oricorio = get_card_by_enum(CardId::A3066Oricorio); // 70 HP, Safeguard ability
        state.in_play_pokemon[1][0] = Some(to_playable_card(&oricorio, false));

        // Set up Guzzlord ex as the attacker
        let guzzlord = get_card_by_enum(CardId::A3a043GuzzlordEx); // 170 HP ex Pokemon
        state.in_play_pokemon[0][0] = Some(to_playable_card(&guzzlord, false));

        let attack = state.get_active(0).get_attacks()[0].clone();
        let effect = attack
            .effect
            .as_ref()
            .expect("Guzzlord ex attack should have effect text");
        let mechanic = EFFECT_MECHANIC_MAP
            .get(effect.as_str())
            .expect("Guzzlord ex effect should be mapped");
        let (_probabilities, mut mutations) =
            forecast_effect_attack_by_mechanic(&state, &attack, mechanic).into_branches();

        // Apply the first outcome mutation and ensure Oricorio's Safeguard still blocks ex damage.
        mutations.remove(0)(&mut rng, &mut state, &action);

        // Verify Oricorio did NOT take damage
        assert_eq!(state.get_active(1).get_remaining_hp(), 70);
    }

    #[test]
    fn test_extra_damage_if_type_energy_in_play_attack() {
        let mut rng = StdRng::seed_from_u64(0);
        let action = Action {
            actor: 0,
            action: SimpleAction::Attack(Attack {
                energy_required: vec![],
                title: String::new(),
                fixed_damage: 0,
                effect: None,
            }),
            is_stack: false,
        };

        let attacker = get_card_by_enum(CardId::B2a042BelliboltEx);
        let bench_lightning = get_card_by_enum(CardId::A2058Shinx);
        let receiver = get_card_by_enum(CardId::A1003Venusaur); // 160 HP

        let mut below_threshold = State::default();
        below_threshold.in_play_pokemon[0][0] = Some(to_playable_card(&attacker, false));
        below_threshold.in_play_pokemon[0][1] = Some(to_playable_card(&bench_lightning, false));
        below_threshold.in_play_pokemon[1][0] = Some(to_playable_card(&receiver, false));
        below_threshold.attach_energy_from_zone(0, 0, EnergyType::Lightning, 2, false);
        below_threshold.attach_energy_from_zone(0, 1, EnergyType::Lightning, 1, false);

        let (_, mut below_mutations) = extra_damage_if_type_energy_in_play_attack(
            &below_threshold,
            70,
            EnergyType::Lightning,
            4,
            70,
        )
        .into_branches();
        below_mutations.remove(0)(&mut rng, &mut below_threshold, &action);
        assert_eq!(below_threshold.get_active(1).get_remaining_hp(), 90);

        let mut at_threshold = State::default();
        at_threshold.in_play_pokemon[0][0] = Some(to_playable_card(&attacker, false));
        at_threshold.in_play_pokemon[0][1] = Some(to_playable_card(&bench_lightning, false));
        at_threshold.in_play_pokemon[1][0] = Some(to_playable_card(&receiver, false));
        at_threshold.attach_energy_from_zone(0, 0, EnergyType::Lightning, 2, false);
        at_threshold.attach_energy_from_zone(0, 1, EnergyType::Lightning, 2, false);

        let (_, mut threshold_mutations) = extra_damage_if_type_energy_in_play_attack(
            &at_threshold,
            70,
            EnergyType::Lightning,
            4,
            70,
        )
        .into_branches();
        threshold_mutations.remove(0)(&mut rng, &mut at_threshold, &action);
        assert_eq!(at_threshold.get_active(1).get_remaining_hp(), 20);
    }

    #[test]
    fn test_vaporeon_hyper_whirlpool_discards_without_duplicate_energy_panic() {
        let mut rng = StdRng::seed_from_u64(0);
        let mut state = State::default();
        let action = Action {
            actor: 0,
            action: SimpleAction::Attack(Attack {
                energy_required: vec![],
                title: String::new(),
                fixed_damage: 0,
                effect: None,
            }),
            is_stack: false,
        };

        let attacker = get_card_by_enum(CardId::A1080Vaporeon);
        state.in_play_pokemon[0][0] = Some(to_playable_card(&attacker, false));

        let defender = get_card_by_enum(CardId::A1001Bulbasaur);
        state.in_play_pokemon[1][0] = Some(
            to_playable_card(&defender, false)
                .with_energy(vec![EnergyType::Water, EnergyType::Lightning]),
        );

        let (_probs, mut mutations) = vaporeon_hyper_whirlpool(&state, 60).into_branches();
        mutations.remove(2)(&mut rng, &mut state, &action);

        assert_eq!(state.get_active(1).attached_energy.len(), 0);
    }

    mod random_damage_outcomes_tests {

        use super::super::enumerate_random_damage_outcomes;
        use std::{collections::HashMap, time::Instant};

        /// Every hit sequence enumerated one by one: the definition the grouped
        /// enumeration must match.
        type WeightedDamage = (f64, Vec<(usize, usize, u32)>);

        fn brute_force(
            targets: &[(usize, usize)],
            times: usize,
            damage: u32,
        ) -> Vec<WeightedDamage> {
            let n = targets.len();
            let total = n.pow(times as u32);
            let mut groups: HashMap<Vec<(usize, usize, u32)>, f64> = HashMap::new();
            for sequence in 0..total {
                let mut damage_map: HashMap<(usize, usize), u32> = HashMap::new();
                let mut rest = sequence;
                for _ in 0..times {
                    *damage_map.entry(targets[rest % n]).or_insert(0) += damage;
                    rest /= n;
                }
                let mut key: Vec<_> = damage_map
                    .into_iter()
                    .map(|((p, i), d)| (p, i, d))
                    .collect();
                key.sort();
                *groups.entry(key).or_insert(0.0) += 1.0 / total as f64;
            }
            let mut outcomes: Vec<_> = groups.into_iter().map(|(d, p)| (p, d)).collect();
            outcomes.sort_by(|a, b| a.1.cmp(&b.1));
            outcomes
        }

        #[test]
        fn test_grouped_outcomes_match_every_hit_sequence() {
            for num_targets in 1..=4 {
                for times in 0..=7 {
                    let targets: Vec<(usize, usize)> = (0..num_targets).map(|i| (1, i)).collect();
                    let mut outcomes = enumerate_random_damage_outcomes(&targets, times, 40);
                    outcomes.sort_by(|a, b| a.1.cmp(&b.1));
                    let expected = brute_force(&targets, times, 40);
                    assert_eq!(
                        outcomes.len(),
                        expected.len(),
                        "{num_targets} targets, {times} hits"
                    );
                    for ((p, d), (q, e)) in outcomes.iter().zip(&expected) {
                        assert_eq!(d, e);
                        assert!(
                            (p - q).abs() < 1e-12,
                            "{num_targets} targets, {times} hits: {p} vs {q}"
                        );
                    }
                }
            }
        }

        #[test]
        fn test_many_hits_stay_fast() {
            // One hit per attached Energy (Spending Rush): 4 targets and 20 hits would be
            // 4^20 (about 1.1e12) sequences; the grouped splits are C(23, 3) = 1771.
            let targets = vec![(1, 0), (1, 1), (1, 2), (1, 3)];
            let started = Instant::now();
            let outcomes = enumerate_random_damage_outcomes(&targets, 20, 40);
            assert!(started.elapsed().as_secs_f64() < 1.0);
            assert_eq!(outcomes.len(), 1771);
            let total: f64 = outcomes.iter().map(|(p, _)| p).sum();
            assert!((total - 1.0).abs() < 1e-9);
            let all_on_active = outcomes
                .iter()
                .find(|(_, d)| d == &vec![(1, 0, 800)])
                .unwrap();
            assert!((all_on_active.0 - 0.25f64.powi(20)).abs() < 1e-20);
        }

        #[test]
        fn test_one_target_three_hits_single_outcome() {
            // With 1 target and 3 hits, there's only 1 possible outcome: all hits go to that target
            let targets = vec![(1, 0)]; // opponent's active
            let outcomes = enumerate_random_damage_outcomes(&targets, 3, 50);

            assert_eq!(outcomes.len(), 1);
            let (prob, damage_dist) = &outcomes[0];
            assert!((prob - 1.0).abs() < 1e-9);
            assert_eq!(damage_dist, &vec![(1, 0, 150)]); // 3 * 50 = 150 damage
        }

        #[test]
        fn test_two_targets_three_hits_outcomes() {
            // With 2 targets (A, B) and 3 hits, there are 4 unique damage distributions:
            // - All 3 to A: (150, 0) - 1 way (AAA)
            // - 2 to A, 1 to B: (100, 50) - 3 ways (AAB, ABA, BAA)
            // - 1 to A, 2 to B: (50, 100) - 3 ways (ABB, BAB, BBA)
            // - All 3 to B: (0, 150) - 1 way (BBB)
            // Total: 8 sequences (2^3)
            let targets = vec![(1, 0), (1, 1)]; // opponent's active and bench
            let outcomes = enumerate_random_damage_outcomes(&targets, 3, 50);

            assert_eq!(outcomes.len(), 4);

            // Sort outcomes by damage distribution for easier comparison
            let mut sorted_outcomes: Vec<_> =
                outcomes.iter().map(|(p, d)| (*p, d.clone())).collect();
            sorted_outcomes.sort_by(|a, b| a.1.cmp(&b.1));

            // Check probabilities: 1/8, 3/8, 3/8, 1/8
            let prob_sum: f64 = sorted_outcomes.iter().map(|(p, _)| p).sum();
            assert!((prob_sum - 1.0).abs() < 1e-9);

            // Verify the 4 distributions exist with correct probabilities
            // Distribution with all damage to first target
            let all_to_first = sorted_outcomes
                .iter()
                .find(|(_, d)| d == &vec![(1, 0, 150)]);
            assert!(all_to_first.is_some());
            assert!((all_to_first.unwrap().0 - 0.125).abs() < 1e-9); // 1/8

            // Distribution with 2 to first, 1 to second
            let two_one = sorted_outcomes
                .iter()
                .find(|(_, d)| d == &vec![(1, 0, 100), (1, 1, 50)]);
            assert!(two_one.is_some());
            assert!((two_one.unwrap().0 - 0.375).abs() < 1e-9); // 3/8
        }

        #[test]
        fn test_three_targets_single_hit() {
            // With 3 targets and 1 hit, there are 3 outcomes, each with probability 1/3
            let targets = vec![(0, 1), (1, 0), (1, 1)]; // own bench, opponent active, opponent bench
            let outcomes = enumerate_random_damage_outcomes(&targets, 1, 100);

            assert_eq!(outcomes.len(), 3);

            for (prob, damage_dist) in &outcomes {
                assert!((prob - 1.0 / 3.0).abs() < 1e-9);
                assert_eq!(damage_dist.len(), 1);
                assert_eq!(damage_dist[0].2, 100);
            }
        }

        #[test]
        fn test_empty_targets() {
            let targets: Vec<(usize, usize)> = vec![];
            let outcomes = enumerate_random_damage_outcomes(&targets, 3, 50);
            assert!(outcomes.is_empty());
        }

        #[test]
        fn test_probability_sum_always_one() {
            // Test various configurations to ensure probabilities always sum to 1
            for num_targets in 1..=5 {
                for times in 1..=4 {
                    let targets: Vec<(usize, usize)> = (0..num_targets).map(|i| (0, i)).collect();
                    let outcomes = enumerate_random_damage_outcomes(&targets, times, 10);

                    let prob_sum: f64 = outcomes.iter().map(|(p, _)| p).sum();
                    assert!(
                        (prob_sum - 1.0).abs() < 1e-9,
                        "Probability sum {} != 1.0 for {} targets, {} times",
                        prob_sum,
                        num_targets,
                        times
                    );
                }
            }
        }
    }
}
