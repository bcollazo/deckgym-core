use crate::{
    actions::{
        abilities::AbilityMechanic, ability_mechanic_from_effect, selectable_status_conditions,
        SimpleAction,
    },
    hooks::is_ultra_beast,
    models::{Card, EnergyType, PlayedCard, TrainerType},
    move_generation::trainer_move_generation_implementation,
    State,
};

// Use the new function in the filter method
pub(crate) fn generate_ability_actions(state: &State) -> Vec<SimpleAction> {
    let current_player = state.current_player;
    let mut actions = vec![];

    for (in_play_idx, card) in state.enumerate_in_play_pokemon(current_player) {
        // Fossils have no ability; their discard option comes from `generate_discard_fossil_actions`.
        if !card.card.is_fossil() && can_use_ability(state, (in_play_idx, card)) {
            actions.push(SimpleAction::UseAbility { in_play_idx });
        }
    }

    actions
}

fn can_use_ability(state: &State, (in_play_index, card): (usize, &PlayedCard)) -> bool {
    if card.ability().is_none() {
        return false;
    }

    let mechanic = card
        .ability()
        .and_then(|a| ability_mechanic_from_effect(&a.effect))
        .unwrap_or_else(|| {
            panic!(
                "Ability seems not implemented for card ID: {}",
                card.card.get_id()
            )
        });

    can_use_ability_by_mechanic(state, mechanic, in_play_index, card)
}

fn can_use_ability_by_mechanic(
    state: &State,
    mechanic: &AbilityMechanic,
    _in_play_index: usize,
    card: &PlayedCard,
) -> bool {
    let is_active = _in_play_index == 0;
    match mechanic {
        AbilityMechanic::VictreebelFragranceTrap => {
            is_active && can_use_victreebel_fragrance_trap(state, card)
        }
        AbilityMechanic::HealAllYourPokemon { .. } => !card.ability_used,
        AbilityMechanic::HealOneYourPokemon { .. } => {
            is_active && can_use_espeon_ex_psychic_healing(state, card)
        }
        AbilityMechanic::HealOneYourPokemonIfHasTool { .. } => {
            can_use_sylveon_soothing_ribbon(state, card)
        }
        AbilityMechanic::HealOneYourPokemonExAndDiscardRandomEnergy { .. } => {
            can_use_heal_one_your_pokemon_ex_and_discard_random_energy(state, card)
        }
        AbilityMechanic::DamageOneOpponentPokemon { .. } => !card.ability_used,
        AbilityMechanic::DamageEachDamagedOpponentPokemon { .. } => {
            !card.ability_used
                && state
                    .enumerate_in_play_pokemon((state.current_player + 1) % 2)
                    .any(|(_, pokemon)| pokemon.is_damaged())
        }
        AbilityMechanic::IncreaseDamageIfArceusInPlay { .. } => false,
        AbilityMechanic::DamageOpponentActiveIfArceusInPlay { .. } => {
            can_use_crobat_cunning_link(state, card)
        }
        AbilityMechanic::SwitchDamagedOpponentBenchToActive => {
            is_active && can_use_umbreon_dark_chase(state, card)
        }
        AbilityMechanic::SwitchThisBenchWithActive => !is_active && !card.ability_used,
        AbilityMechanic::SwitchActiveTypedWithBench { energy_type } => {
            can_use_switch_active_typed_with_bench(state, card, *energy_type)
        }
        AbilityMechanic::SwitchActiveUltraBeastWithBench => {
            can_use_celesteela_ultra_thrusters(state, card)
        }
        AbilityMechanic::MoveTypedEnergyFromBenchToActive { .. } => {
            can_use_vaporeon_wash_out(state)
        }
        AbilityMechanic::MoveAllTypedEnergyFromBenchToActive { energy_type } => {
            !card.ability_used && has_benched_typed_pokemon_with_typed_energy(state, *energy_type)
        }
        AbilityMechanic::AttachEnergyFromZoneToActiveTypedPokemon { energy_type } => {
            can_use_attach_energy_from_zone_to_active_typed(state, card, *energy_type)
        }
        AbilityMechanic::AttachEnergyFromZoneToYourTypedPokemon { .. } => {
            is_active && !card.ability_used
        }
        AbilityMechanic::AttachEnergyFromZoneToSelf { .. } => !card.ability_used,
        AbilityMechanic::AttachEnergyFromZoneToSelfAndEndTurn { .. } => !card.ability_used,
        AbilityMechanic::AttachEnergyFromZoneToSelfAndDamage { .. } => !card.ability_used,
        AbilityMechanic::DamageOpponentActiveOnZoneAttachToSelf { .. } => false,
        AbilityMechanic::EvolveFromDeckOnZoneEnergyAttachToSelf => false,
        AbilityMechanic::AttachEnergyFromDiscardToSelfAndDamage { energy_type, .. } => {
            !card.ability_used && state.discard_energies[state.current_player].contains(energy_type)
        }
        AbilityMechanic::AttachEnergyFromDiscardToActiveFromBench => {
            can_use_dragonair_dragons_blessing(state, _in_play_index, card)
        }
        AbilityMechanic::ReduceDamageFromAttacks { .. } => false,
        AbilityMechanic::ReduceDamageFromAttacksIfArceusInPlay { .. } => false,
        AbilityMechanic::ReduceAttackCostIfArceusInPlay { .. } => false,
        AbilityMechanic::ReduceDamageFromAttacksByAttackerType { .. } => false,
        AbilityMechanic::ReduceOpponentActiveDamage { .. } => false,
        AbilityMechanic::ReduceDamageFromAttacksIfFullHp { .. } => false,
        AbilityMechanic::BuffIfAnotherSameNameInPlay { .. } => false,
        AbilityMechanic::ReduceDamageToAllYourPokemonWithOtherUnown { .. } => false,
        AbilityMechanic::ReduceDamageToYourTypeWhileInPlay { .. } => false,
        AbilityMechanic::IncreaseDamageOfYourPokemonWithOtherUnown { .. } => false,
        AbilityMechanic::IncreaseDamageForEvolvesFromWhileBenched { .. } => false,
        AbilityMechanic::IncreaseDamageWhenRemainingHpAtMost { .. } => false,
        AbilityMechanic::FlipMoreCoinsForNamedAttack { .. } => false,
        AbilityMechanic::IncreaseDamageForTypeInPlay { .. } => false,
        AbilityMechanic::IncreaseDamageForTwoTypesInPlay { .. } => false,
        AbilityMechanic::IncreaseDamageForBasicInPlay { .. } => false,
        AbilityMechanic::StartTurnRandomPokemonToHand { .. } => false,
        AbilityMechanic::SearchRandomPokemonFromDeck => {
            !card.ability_used
                && state
                    .iter_deck_pokemon(state.current_player)
                    .next()
                    .is_some()
        }
        AbilityMechanic::MoveDamageFromOneYourPokemonToThisPokemon => {
            can_use_dusknoir_shadow_void(state, _in_play_index)
        }
        AbilityMechanic::DiscardOpponentActiveToolsAndDiscardSelf => {
            can_use_dismantling_keys(state, _in_play_index, card)
        }
        AbilityMechanic::PreventFirstAttack => false,
        AbilityMechanic::ElectromagneticWall => false,
        AbilityMechanic::InfiltratingInspection => false,
        AbilityMechanic::DiscardTopCardOpponentDeck => {
            !card.ability_used && !state.decks[(state.current_player + 1) % 2].cards.is_empty()
        }
        AbilityMechanic::CoinFlipToPreventDamage => false, // Passive ability
        AbilityMechanic::CoinFlipToReduceDamage { .. } => false, // Passive ability
        AbilityMechanic::CoinFlipToSurviveKnockOut => false, // Passive ability
        AbilityMechanic::MoveAllTypedEnergyToBenchOnKnockout { .. } => false, // Passive (on_knockout)
        AbilityMechanic::CheckupDamageToOpponentActive { .. } => false,       // Passive ability
        AbilityMechanic::CheckupDamageToAllOpponentPokemon { .. } => false,   // Passive ability
        AbilityMechanic::BadDreamsEndOfTurn { .. } => false,                  // Passive ability
        AbilityMechanic::CoinFlipSleepOpponentActive => !card.ability_used,
        AbilityMechanic::DiscardEnergyToIncreaseTypeDamage { discard_energy, .. } => {
            !card.ability_used && card.attached_energy.contains(discard_energy)
        }
        AbilityMechanic::PoisonOpponentActive => _in_play_index == 0 && !card.ability_used,
        AbilityMechanic::DrawCard { require_active, .. } => {
            !card.ability_used
                && (!require_active || is_active)
                && state.hand_room(state.current_player) > 0
                && !state.decks[state.current_player].cards.is_empty()
        }
        AbilityMechanic::ConfuseOpponentActive => _in_play_index == 0 && !card.ability_used,
        AbilityMechanic::BurnOpponentActive => !card.ability_used,
        AbilityMechanic::PutRentalCardInHand { .. } => {
            !card.ability_used && state.hand_room(state.current_player) > 0
        }
        AbilityMechanic::RandomStatusConditionToOpponentActive { options } => {
            !card.ability_used
                && !selectable_status_conditions(
                    state,
                    (state.current_player + 1) % 2,
                    options.as_slice(),
                )
                .is_empty()
        }
        AbilityMechanic::RemoveRandomSpecialConditionFromActive => {
            can_use_remove_random_special_condition_from_active(state, card)
        }
        AbilityMechanic::HealActiveYourPokemon { .. } => !card.ability_used,
        AbilityMechanic::SwitchOutOpponentActiveToBench {
            require_active,
            require_target_basic,
        } => {
            let opponent = (state.current_player + 1) % 2;
            !card.ability_used
                && (!require_active || is_active)
                && (!require_target_basic
                    || state
                        .maybe_get_active(opponent)
                        .is_some_and(|active| active.card.is_basic()))
                && state.enumerate_bench_pokemon(opponent).next().is_some()
        }
        // Information-only; never offered (see `AbilityMechanic::LookAtCardsNoop`).
        AbilityMechanic::LookAtCardsNoop => false,
        AbilityMechanic::UseRandomOpponentSupporterEffect => {
            is_active && !card.ability_used && has_copyable_opponent_supporter(state)
        }
        // Grafaiai's Poison Coating has no Active-Spot restriction.
        AbilityMechanic::CoinFlipPoisonOpponentActive => !card.ability_used,
        AbilityMechanic::CoinFlipSwitchOpponentBenchToActive => {
            let opponent = (state.current_player + 1) % 2;
            !card.ability_used && state.enumerate_bench_pokemon(opponent).next().is_some()
        }
        AbilityMechanic::MoveAllTypedEnergyFromAllYourPokemonToSelf { energy_type } => {
            !card.ability_used
                && state
                    .enumerate_in_play_pokemon(state.current_player)
                    .any(|(idx, pokemon)| {
                        idx != _in_play_index && pokemon.attached_energy.contains(energy_type)
                    })
        }
        AbilityMechanic::SearchRandomToolFromDeck => {
            !card.ability_used
                && state.decks[state.current_player].cards.iter().any(|card| {
                    matches!(card, Card::Trainer(trainer)
                        if trainer.trainer_card_type == TrainerType::Tool)
                })
        }
        AbilityMechanic::DiscardFromHandToDrawCard => {
            !card.ability_used && !state.hands[state.current_player].is_empty()
        }
        AbilityMechanic::ImmuneToStatusConditions => false, // Passive ability
        AbilityMechanic::ImmuneToStatusCondition { .. } => false, // Passive ability
        AbilityMechanic::ExtraToolSlots { .. } => false,    // Passive ability
        AbilityMechanic::PreventOpponentAttackEffectsOnSelf => false, // Passive ability
        AbilityMechanic::NoToolsFromHand => false,          // Passive ability
        AbilityMechanic::BasicPokemonHaveNoAbilities => false, // Passive ability
        AbilityMechanic::ReduceTypedAttackCostIfHasTool { .. } => false, // Passive ability
        AbilityMechanic::IncreaseHpOfYourTypedPokemon { .. } => false, // Passive ability
        AbilityMechanic::NoHealingForAnyone => false,       // Passive ability
        AbilityMechanic::CannotAttackUnlessNamedOnBench { .. } => false, // Passive ability
        AbilityMechanic::SoothingWind { .. } => false,      // Passive ability
        AbilityMechanic::NoOpponentSupportInActive => false,
        AbilityMechanic::NoOpponentStadiumInActive => false, // Passive ability
        AbilityMechanic::DoubleGrassEnergy => false,
        AbilityMechanic::GrantedTypes { .. } => false,
        AbilityMechanic::PreventOpponentActiveEvolution => false,
        AbilityMechanic::ReduceRetreatCostOfYourActiveBasicFromBench { .. } => false,
        AbilityMechanic::ReduceRetreatCostOfYourActiveTypedFromBench { .. } => false,
        AbilityMechanic::NoRetreatIfHasEnergy => false,
        AbilityMechanic::NoRetreatCostIfNamedPokemonInPlay { .. } => false,
        AbilityMechanic::NoRetreatCostForYourActive { .. } => false,
        AbilityMechanic::NoRetreatCostDuringFirstTurn => false,
        AbilityMechanic::NoRetreatCostIfStadiumInPlay => false,
        AbilityMechanic::ReduceRetreatCostIfAnotherSameNameInPlay { .. } => false,
        AbilityMechanic::PreventAllDamageFromEx => false,
        AbilityMechanic::SleepOnZoneAttachToSelfWhileActive => false,
        AbilityMechanic::IncreasePoisonDamage { .. } => false,
        AbilityMechanic::DrawCardsOnEvolve { .. } => false,
        AbilityMechanic::HealTypedPokemonOnEvolve { .. } => false,
        AbilityMechanic::AttachEnergyFromZoneToActiveTypedOnEvolve { .. } => false,
        AbilityMechanic::DamageOpponentActiveOnEvolve { .. } => false,
        AbilityMechanic::CoinFlipParalyzeOpponentActiveOnEvolve => false,
        AbilityMechanic::DiscardRandomEnergyFromOpponentActiveOnEvolve => false,
        AbilityMechanic::PoisonAndBurnOpponentActiveOnEvolve => false,
        AbilityMechanic::MoveRandomEnergyFromOpponentActiveToSelfOnEvolve => false,
        // Offered by the on-evolve / on-bench hooks, not by free ability move generation.
        AbilityMechanic::PutRandomToolsFromDiscardToHandOnEvolve { .. } => false,
        AbilityMechanic::TakeItemsFromTopOfDeckOnEvolve { .. } => false,
        AbilityMechanic::PutRandomNamedFromDeckOnBenchOnEvolve { .. } => false,
        AbilityMechanic::PutSupporterFromDiscardToHandOnEvolve => false,
        AbilityMechanic::OpponentShuffleHandAndDrawPerRemainingPointOnEvolve => false,
        AbilityMechanic::PreventAllDamageAndEffectsOnEvolve => false,
        AbilityMechanic::HealActiveTypedOnBench { .. } => false,
        AbilityMechanic::CanEvolveIntoEeveeEvolution => false,
        AbilityMechanic::CanEvolveOnFirstTurnIfActive => false,
        AbilityMechanic::CounterattackDamage { .. } => false,
        AbilityMechanic::DamageAttackerOnKnockout { .. } => false,
        AbilityMechanic::DamageEachOpponentPokemonOnKnockout { .. } => false,
        AbilityMechanic::CoinFlipKnockOutAttackerOnKnockout => false,
        AbilityMechanic::CoinFlipDenyPointsOnKnockout => false,
        AbilityMechanic::PoisonAttackerOnDamaged => false,
        AbilityMechanic::AttachEnergyFromZoneToBenchedOnDamaged { .. } => false,
        AbilityMechanic::IncreaseAttackCostForOpponentActive { .. } => false,
        AbilityMechanic::IncreaseRetreatCostForOpponentActive { .. } => false,
        AbilityMechanic::PreventDamageWhileBenched => false,
        AbilityMechanic::IncreaseHpPerAttachedEnergy { .. } => false,
        AbilityMechanic::HealSelfOnZoneAttach { .. } => false,
        AbilityMechanic::EndFirstTurnAttachEnergyToSelf { .. } => false,
        AbilityMechanic::EndTurnDrawCardIfActive { .. } => false,
        AbilityMechanic::EndTurnHealSelfIfActive { .. } => false,
        AbilityMechanic::ProtectSelfNextTurnAfterAttackKnockout => false,
        AbilityMechanic::MoveFixedDamageFromActiveToThisBenched { amount } => {
            can_use_accept_pain(state, _in_play_index, card, *amount)
        }
        AbilityMechanic::LegendaryDrive => false, // triggered on bench placement, not via UseAbility
        AbilityMechanic::AncientRoar => false, // triggered on bench placement, not via UseAbility
        AbilityMechanic::FutureSystem => false, // passive ability
        AbilityMechanic::TimeRecall => false,  // passive ability (consumed in attack generation)
        AbilityMechanic::QuickGrowth => false, // triggered at end of opponent's turn
        AbilityMechanic::HealAllYourPokemonDuringCheckup { .. } => false, // passive, during Pokemon Checkup
        // Reactive: only offered via the move-generation stack right after an eligible [R]
        // coin-flip attack, never as a freely-selectable ability.
        AbilityMechanic::VictoryStarReflip | AbilityMechanic::LuxuryCoinReflip => false,
    }
}

/// Smeargle's Portrait is only worth offering when the opponent holds a Supporter whose effect
/// this engine implements and that is playable right now.
fn has_copyable_opponent_supporter(state: &State) -> bool {
    let opponent = (state.current_player + 1) % 2;
    state.hands[opponent].iter().any(|card| match card {
        Card::Trainer(trainer_card) if trainer_card.trainer_card_type == TrainerType::Supporter => {
            trainer_move_generation_implementation(state, trainer_card)
                .is_some_and(|actions| !actions.is_empty())
        }
        _ => false,
    })
}

fn can_use_accept_pain(
    state: &State,
    in_play_index: usize,
    card: &PlayedCard,
    amount: u32,
) -> bool {
    in_play_index != 0
        && !card.ability_used
        && state
            .maybe_get_active(state.current_player)
            .is_some_and(|active| active.get_damage_counters() >= amount)
}

fn can_use_celesteela_ultra_thrusters(state: &State, card: &PlayedCard) -> bool {
    if card.ability_used {
        return false;
    }
    let active = state.get_active(state.current_player);
    if !is_ultra_beast(&active.get_name()) {
        return false;
    }
    state
        .enumerate_bench_pokemon(state.current_player)
        .any(|(_, pokemon)| is_ultra_beast(&pokemon.get_name()))
}

fn can_use_switch_active_typed_with_bench(
    state: &State,
    card: &PlayedCard,
    energy_type: EnergyType,
) -> bool {
    if card.ability_used {
        return false;
    }
    let active = state.get_active(state.current_player);
    if !active.is_type(energy_type) {
        return false;
    }
    state
        .enumerate_bench_pokemon(state.current_player)
        .next()
        .is_some()
}

fn can_use_remove_random_special_condition_from_active(state: &State, card: &PlayedCard) -> bool {
    !card.ability_used
        && state
            .maybe_get_active(state.current_player)
            .is_some_and(|active| {
                active.is_poisoned()
                    || active.is_paralyzed()
                    || active.is_asleep()
                    || active.is_burned()
                    || active.is_confused()
            })
}

fn can_use_heal_one_your_pokemon_ex_and_discard_random_energy(
    state: &State,
    card: &PlayedCard,
) -> bool {
    if card.ability_used {
        return false;
    }
    state
        .enumerate_in_play_pokemon(state.current_player)
        .any(|(_, pokemon)| {
            pokemon.card.is_ex() && pokemon.is_damaged() && !pokemon.attached_energy.is_empty()
        })
}

fn can_use_attach_energy_from_zone_to_active_typed(
    state: &State,
    card: &PlayedCard,
    energy_type: EnergyType,
) -> bool {
    if card.ability_used || !state.can_attach_energy_from_zone(0) {
        return false;
    }
    let active = state.get_active(state.current_player);
    active.is_type(energy_type)
}

fn can_use_dusknoir_shadow_void(state: &State, dusknoir_idx: usize) -> bool {
    state
        .enumerate_in_play_pokemon(state.current_player)
        .any(|(i, p)| p.is_damaged() && i != dusknoir_idx)
}

fn can_use_dismantling_keys(state: &State, in_play_idx: usize, card: &PlayedCard) -> bool {
    if in_play_idx == 0 || card.ability_used {
        return false;
    }
    let opponent = (state.current_player + 1) % 2;
    state
        .maybe_get_active(opponent)
        .is_some_and(|active| active.has_tool_attached())
}

fn can_use_dragonair_dragons_blessing(
    state: &State,
    in_play_idx: usize,
    card: &PlayedCard,
) -> bool {
    if in_play_idx == 0 || card.ability_used {
        return false;
    }
    // "attach an Energy from your discard pile to your Active [N] Pokémon"
    state
        .maybe_get_active(state.current_player)
        .is_some_and(|active| active.is_type(EnergyType::Dragon))
        && !state.discard_energies[state.current_player].is_empty()
}

fn can_use_crobat_cunning_link(state: &State, card: &PlayedCard) -> bool {
    if card.ability_used {
        return false;
    }
    // Check if player has Arceus or Arceus ex in play
    state
        .enumerate_in_play_pokemon(state.current_player)
        .any(|(_, pokemon)| {
            let name = pokemon.get_name();
            name == "Arceus" || name == "Arceus ex"
        })
}

fn can_use_umbreon_dark_chase(state: &State, card: &PlayedCard) -> bool {
    if card.ability_used {
        return false;
    }
    // Must be in the Active Spot (index 0)
    // Opponent must have a benched Pokémon with damage
    let opponent = (state.current_player + 1) % 2;
    state
        .enumerate_bench_pokemon(opponent)
        .any(|(_, pokemon)| pokemon.is_damaged())
}

fn can_use_vaporeon_wash_out(state: &State) -> bool {
    // Check if active Pokémon is Water type
    let active = state.get_active(state.current_player);
    if !active.is_type(EnergyType::Water) {
        return false;
    }
    // Check if there's a benched Water Pokémon with Water energy
    state
        .enumerate_bench_pokemon(state.current_player)
        .any(|(_, pokemon)| {
            pokemon.is_type(EnergyType::Water)
                && pokemon.attached_energy.contains(&EnergyType::Water)
        })
}

/// True if the current player has a benched Pokémon of `energy_type` that has at least one
/// `energy_type` Energy attached (a valid source for Lunala ex's Psychic Connect).
fn has_benched_typed_pokemon_with_typed_energy(state: &State, energy_type: EnergyType) -> bool {
    state
        .enumerate_bench_pokemon(state.current_player)
        .any(|(_, pokemon)| {
            pokemon.is_type(energy_type) && pokemon.attached_energy.contains(&energy_type)
        })
}

fn can_use_victreebel_fragrance_trap(state: &State, card: &PlayedCard) -> bool {
    if card.ability_used {
        return false;
    }
    let opponent = (state.current_player + 1) % 2;
    state
        .enumerate_bench_pokemon(opponent)
        .any(|(_, pokemon)| pokemon.card.is_basic())
}

fn can_use_espeon_ex_psychic_healing(state: &State, card: &PlayedCard) -> bool {
    if card.ability_used {
        return false;
    }
    state
        .enumerate_in_play_pokemon(state.current_player)
        .any(|(_, pokemon)| pokemon.is_damaged())
}

fn can_use_sylveon_soothing_ribbon(state: &State, card: &PlayedCard) -> bool {
    if card.ability_used || !card.has_tool_attached() {
        return false;
    }
    state
        .enumerate_in_play_pokemon(state.current_player)
        .any(|(_, pokemon)| pokemon.is_damaged())
}
