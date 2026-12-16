// This code is initially generated from the database.json by card_enum_generator.rs.
// but needs to be manually filled in with actual implementations.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::{
    actions::attacks::{
        AttackCostCondition, BenchSide, CopyAttackSource, Mechanic, RevealCriterion,
    },
    card_ids::CardId,
    effects::{CardEffect, TurnEffect},
    models::{EnergyType, StatusCondition, TrainerType},
};

/// Map from attack effect text to its implementation.
pub static EFFECT_MECHANIC_MAP: LazyLock<HashMap<&'static str, Mechanic>> = LazyLock::new(|| {
    let mut map: HashMap<&'static str, Mechanic> = HashMap::new();
    // Mew ex
    map.insert("Flip 3 coins. Take an amount of [P] Energy from your Energy Zone equal to the number of heads and attach it to your Benched [P] Pokémon in any way you like.", Mechanic::CoinFlipsAttachEnergyToTypedBench { num_coins: 3, energy_type: EnergyType::Psychic });
    // Mega Tyranitar ex
    map.insert(
        "Discard the top 2 cards of your deck.",
        Mechanic::DiscardTopSelfDeck { count: 2 },
    );
    // Mega Skarmory ex
    map.insert(
        "Flip a coin until you get tails. This attack does 50 more damage for each heads.",
        Mechanic::FlipUntilTailsBonusDamage {
            damage_per_heads: 50,
        },
    );
    // Mega Mewtwo Y ex
    map.insert("Flip a coin for each [P] Energy attached to this Pokémon. This attack does 60 damage for each heads.", Mechanic::CoinFlipPerSpecificEnergyType { energy_type: EnergyType::Psychic, include_fixed_damage: false, damage_per_heads: 60 });
    // Mega Dragonite ex
    map.insert(
        "1 of your opponent's Pokémon is chosen at random. Do 250 damage to it.",
        Mechanic::RandomSpreadDamage {
            times: 1,
            damage_per_hit: 250,
            include_own_bench: false,
        },
    );
    // Fuecoco ex
    map.insert(
        "If this Pokémon has damage on it, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 70,
            opponent: false,
        },
    );
    // Alolan Exeggutor ex
    map.insert("1 of your opponent's Benched Pokémon is chosen at random. This attack also does 50 damage to it.", Mechanic::RandomBenchDamage { times: 1, damage_per_hit: 50 });
    // Alolan Muk ex - Chemical Panic
    map.insert(
        "1 Special Condition from among Asleep, Burned, Confused, Paralyzed, and Poisoned is chosen at random, and your opponent's Active Pokémon is now affected by that Special Condition. Any Special Conditions already affecting that Pokémon will not be chosen.",
        Mechanic::RandomStatusFromAmong {
            conditions: vec![
                StatusCondition::Asleep,
                StatusCondition::Burned,
                StatusCondition::Confused,
                StatusCondition::Paralyzed,
                StatusCondition::Poisoned,
            ],
        },
    );
    map.insert(
        "1 of your opponent's Benched Pokémon is chosen at random 3 times. For each time a Pokémon was chosen, also do 20 damage to it.",
        Mechanic::MegaAmpharosExLightningLancer,
    );
    // Ampharos - Zapping Bullet
    map.insert(
        "1 of your opponent's Benched Pokémon is chosen at random. This attack also does 20 damage to it.",
        Mechanic::RandomBenchDamage { times: 1, damage_per_hit: 20 },
    );
    // Draco Meteor variants (opponent only)
    map.insert(
        "1 of your opponent's Pokémon is chosen at random 3 times. For each time a Pokémon was chosen, do 50 damage to it.",
        Mechanic::RandomSpreadDamage { times: 3, damage_per_hit: 50, include_own_bench: false },
    );
    // Noivern - Draco Meteor
    map.insert(
        "1 of your opponent's Pokémon is chosen at random 3 times. For each time a Pokémon was chosen, do 60 damage to it.",
        Mechanic::RandomSpreadDamage { times: 3, damage_per_hit: 60, include_own_bench: false },
    );
    map.insert(
        "1 of your opponent's Pokémon is chosen at random 4 times. For each time a Pokémon was chosen, do 40 damage to it.",
        Mechanic::RandomSpreadDamage { times: 4, damage_per_hit: 40, include_own_bench: false },
    );
    map.insert(
        "1 of your opponent's Pokémon is chosen at random 4 times. For each time a Pokémon was chosen, do 50 damage to it.",
        Mechanic::RandomSpreadDamage { times: 4, damage_per_hit: 50, include_own_bench: false },
    );
    // Hoopa - Devilish Hands
    map.insert(
        "1 of your opponent's Pokémon is chosen at random 6 times. For each time a Pokémon was chosen, do 20 damage to it.",
        Mechanic::RandomSpreadDamage { times: 6, damage_per_hit: 20, include_own_bench: false },
    );
    map.insert(
        "1 of your opponent's Pokémon is chosen at random. Do 30 damage to it.",
        Mechanic::RandomSpreadDamage {
            times: 1,
            damage_per_hit: 30,
            include_own_bench: false,
        },
    );
    // Magcargo Spurt Fire (any other Pokemon, including own bench)
    map.insert(
        "1 other Pokémon (either yours or your opponent's) is chosen at random 3 times. For each time a Pokémon was chosen, do 50 damage to it.",
        Mechanic::RandomSpreadDamage { times: 3, damage_per_hit: 50, include_own_bench: true },
    );
    map.insert(
        "At the end of your opponent's next turn, do 90 damage to the Defending Pokémon.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::DelayedDamage { amount: 90 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "Before doing damage, discard all Pokémon Tools from your opponent's Active Pokémon.",
        Mechanic::DiscardOpponentActiveToolsBeforeDamage,
    );
    map.insert(
        "Both Active Pokémon are now Asleep.",
        Mechanic::InflictStatusConditionsOnBothActive {
            conditions: vec![StatusCondition::Asleep],
        },
    );
    map.insert(
        "Both Active Pokémon are now Confused.",
        Mechanic::InflictStatusConditionsOnBothActive {
            conditions: vec![StatusCondition::Confused],
        },
    );
    map.insert(
        "Change the type of a random Energy attached to your opponent's Active Pokémon to 1 of the following at random: [G], [R], [W], [L], [P], [F], [D], or [M].",
        Mechanic::RandomizeOpponentActiveEnergyType,
    );
    map.insert(
        "Change the type of the next Energy that will be generated for your opponent to 1 of the following at random: [G], [R], [W], [L], [P], [F], [D], or [M].",
        Mechanic::RandomizeOpponentNextEnergy,
    );
    map.insert(
        "Choose 1 of your opponent's Active Pokémon's attacks and use it as this attack.",
        Mechanic::CopyAttack {
            source: CopyAttackSource::OpponentActive,
            require_attacker_energy_match: false,
            coin_flip: false,
        },
    );
    map.insert(
        "Choose 1 of your opponent's Pokémon's attacks and use it as this attack. If this Pokémon doesn't have the necessary Energy to use that attack, this attack does nothing.",
        Mechanic::CopyAttack {
            source: CopyAttackSource::OpponentInPlay,
            require_attacker_energy_match: true,
            coin_flip: false,
        },
    );
    map.insert(
        "Choose 2 of your Benched Pokémon. For each of those Pokémon, take a [W] Energy from your Energy Zone and attach it to that Pokémon.",
        Mechanic::AttachEnergyFromZoneToTwoBenched { energy_type: EnergyType::Water },
    );
    map.insert(
        "Choose 2 of your Benched Pokémon. For each of those Pokémon, take a [P] Energy from your Energy Zone and attach it to that Pokémon.",
        Mechanic::AttachEnergyFromZoneToTwoBenched { energy_type: EnergyType::Psychic },
    );
    map.insert(
        "Choose either Poisoned or Confused. Your opponent's Active Pokémon is now affected by that Special Condition.",
        Mechanic::ChooseStatusToInflict {
            options: vec![StatusCondition::Poisoned, StatusCondition::Confused],
        },
    );
    map.insert(
        "Discard 2 [L] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Lightning, EnergyType::Lightning],
        },
    );
    map.insert(
        "Discard 2 [M] Energy from this Pokémon. During your opponent's next turn, this Pokémon takes -50 damage from attacks.",
        Mechanic::SelfDiscardEnergyAndCardEffect {
            energies: vec![EnergyType::Metal, EnergyType::Metal],
            effect: CardEffect::ReducedDamage { amount: 50 },
            duration: 1,
        },
    );
    map.insert(
        "Discard 2 [P] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Psychic, EnergyType::Psychic],
        },
    );
    map.insert(
        "Discard 2 [R] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Fire, EnergyType::Fire],
        },
    );
    map.insert(
        "Discard 2 [R] Energy from this Pokémon. This attack does 80 damage to 1 of your opponent's Pokémon.",
        Mechanic::SelfDiscardEnergyAndDamageAnyOpponentPokemon {
            energies: vec![EnergyType::Fire, EnergyType::Fire],
            damage: 80,
        },
    );
    map.insert(
        "Discard 2 cards from your hand. If you can't discard 2 cards, this attack does nothing.",
        Mechanic::DiscardHandCards { count: 2 },
    );
    map.insert(
        "Discard 2 random Energy from this Pokémon.",
        Mechanic::SelfDiscardRandomEnergy { count: 2 },
    );
    map.insert("Discard 3 [W] Energy from this Pokémon. This attack also does 20 damage to each of your opponent's Benched Pokémon.", Mechanic::PalkiaExDimensionalStorm);
    map.insert(
        "Discard Fire[R] Energy from this Pokémon. Your opponent's Active Pokémon is now Burned.",
        Mechanic::SelfDiscardEnergyAndInflictStatus {
            energies: vec![EnergyType::Fire],
            conditions: vec![StatusCondition::Burned],
        },
    );
    map.insert(
        "Discard a [F] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Fighting],
        },
    );
    map.insert(
        "Discard a [L] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Lightning],
        },
    );
    map.insert(
        "Discard a [L] Energy from your opponent's Active Pokémon.",
        Mechanic::DiscardOpponentActiveEnergyOfType {
            energy_type: EnergyType::Lightning,
        },
    );
    map.insert(
        "Discard a [M] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Metal],
        },
    );
    map.insert(
        "Discard a [G] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Grass],
        },
    );
    map.insert(
        "Discard a [R] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Fire],
        },
    );
    map.insert(
        "Discard a [R], [W], and [L] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Fire, EnergyType::Water, EnergyType::Lightning],
        },
    );
    map.insert(
        "Discard a card from your hand. If you can't, this attack does nothing.",
        Mechanic::DiscardHandCards { count: 1 },
    );
    map.insert(
        "Discard a random Energy from among the Energy attached to all Pokémon (both yours and your opponent's).",
        Mechanic::DiscardRandomGlobalEnergy { count: 1 },
    );
    map.insert(
        "Discard a random Energy from both Active Pokémon.",
        Mechanic::DiscardRandomEnergyBothActive,
    );
    map.insert(
        "Discard a random Energy from this Pokémon.",
        Mechanic::SelfDiscardRandomEnergy { count: 1 },
    );
    map.insert(
        "Discard a random Energy from your opponent's Active Pokémon.",
        Mechanic::DiscardEnergyFromOpponentActive,
    );
    map.insert(
        "Discard a random Item card from your opponent's hand.",
        Mechanic::DiscardRandomOpponentHandCard {
            trainer_type: Some(TrainerType::Item),
        },
    );
    map.insert(
        "Discard a random Pokémon Tool card from your opponent's hand.",
        Mechanic::DiscardRandomOpponentHandCard {
            trainer_type: Some(TrainerType::Tool),
        },
    );
    map.insert(
        "Discard a random card from your opponent's hand.",
        Mechanic::DiscardRandomOpponentHandCard { trainer_type: None },
    );
    map.insert(
        "Discard all Energy attached to this Pokémon. Your opponent's Active Pokémon is now Paralyzed.",
        Mechanic::SelfDiscardAllEnergyAndInflictStatus {
            conditions: vec![StatusCondition::Paralyzed],
        },
    );
    map.insert(
        "Discard all Energy from this Pokémon.",
        Mechanic::SelfDiscardAllEnergy,
    );
    map.insert(
        "Discard all Pokémon Tools from your opponent's Active Pokémon.",
        Mechanic::DiscardOpponentActiveToolsBeforeDamage,
    );
    map.insert(
        "Discard all [L] Energy from this Pokémon. This attack does 120 damage to 1 of your opponent's Pokémon.",
        Mechanic::SelfDiscardAllTypeEnergyAndDamageAnyOpponentPokemon {
            energy_type: EnergyType::Lightning,
            damage: 120,
        },
    );
    map.insert(
        "Discard all [R] Energy from this Pokémon.",
        Mechanic::SelfDiscardAllTypeEnergy {
            energy_type: EnergyType::Fire,
        },
    );
    map.insert(
        "Discard the top 3 cards of your deck.",
        Mechanic::DiscardTopSelfDeck { count: 3 },
    );
    map.insert(
        "Discard the top 3 cards of your opponent's deck.",
        Mechanic::DamageAndDiscardOpponentDeck { discard_count: 3 },
    );
    map.insert(
        "Discard the top 5 cards of each player's deck.",
        Mechanic::DiscardTopEachPlayerDeck { count: 5 },
    );
    map.insert(
        "Discard the top card of your deck. If that card is a [F] Pokémon, this attack does 60 more damage.",
        Mechanic::DiscardTopSelfDeckExtraDamageIfMatch {
            trainer_type: None,
            energy_type: Some(EnergyType::Fighting),
            extra_damage: 60,
        },
    );
    map.insert(
        "Discard the top card of your opponent's deck.",
        Mechanic::DamageAndDiscardOpponentDeck { discard_count: 1 },
    );
    map.insert(
        "Discard up to 2 Pokémon Tool cards from your hand. This attack does 50 damage for each card you discarded in this way.",
        Mechanic::DiscardToolsFromHandForDamage {
            max_cards: 2,
            damage_per_card: 50,
        },
    );
    map.insert("Draw a card.", Mechanic::DrawCard { amount: 1 });
    map.insert("Each player draws a card.", Mechanic::EachPlayerDrawsCard);
    map.insert(
        "Look at your opponent's hand, and this attack does 40 damage for each Trainer card you find there.",
        Mechanic::DamagePerTrainerInOpponentHand { damage_per_trainer: 40 },
    );
    map.insert(
        "Draw a card for each Poochyena you have in play.",
        Mechanic::DrawPerPokemonWithName {
            name: "Poochyena".to_string(),
        },
    );
    map.insert(
        "Draw cards until you have the same number of cards in your hand as your opponent.",
        Mechanic::DrawUntilHandMatchesOpponent,
    );
    map.insert(
        "During your next turn, this Pokémon can't attack.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::CannotAttack,
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon can't use Big Beat.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::CannotUseAttack("Big Beat".to_string()),
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon can't use Slashing Strike.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::CannotUseAttack("Slashing Strike".to_string()),
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, this Pokémon has no Weakness.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::NoWeakness,
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon can't use Frenzy Plant.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::CannotUseAttack("Frenzy Plant".to_string()),
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon can't use Sacred Sword.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::CannotUseAttack("Sacred Sword".to_string()),
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon's Gear Spinner attack does +70 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Gear Spinner".to_string(),
                amount: 70,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon's Insatiable Striking attack does +40 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Insatiable Striking".to_string(),
                amount: 40,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon's Overacceleration attack does +20 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Overacceleration".to_string(),
                amount: 20,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon's Overdrive Smash attack does +30 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Overdrive Smash".to_string(),
                amount: 30,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon's Overdrive Smash attack does +60 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Overdrive Smash".to_string(),
                amount: 60,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, this Pokémon's Rolling Spin attack does +60 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Rolling Spin".to_string(),
                amount: 60,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, attacks used by the Defending Pokémon cost 1 [C] more, and its Retreat Cost is 1 [C] more.",
        Mechanic::DamageAndMultipleCardEffects {
            opponent: true,
            effects: vec![
                CardEffect::IncreasedAttackCost { amount: 1 },
                CardEffect::IncreasedRetreatCost { amount: 1 },
            ],
            duration: 1,
        },
    );
    map.insert(
        "During your opponent's next turn, attacks used by the Defending Pokémon cost 1 [C] more.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::IncreasedAttackCost { amount: 1 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, attacks used by the Defending Pokémon do -20 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::ReducedAttackDamage { amount: 20 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, attacks used by the Defending Pokémon do -30 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::ReducedAttackDamage { amount: 30 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, if they attach Energy from their Energy Zone to the Defending Pokémon, that Pokémon will be Asleep.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::AsleepWhenEnergyAttachedFromZone,
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, if this Pokémon is damaged by an attack, do 20 damage to the Attacking Pokémon.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::Counterattack { amount: 20 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, if this Pokémon is damaged by an attack, do 30 damage to the Attacking Pokémon.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::Counterattack { amount: 30 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, if this Pokémon is damaged by an attack, do 40 damage to the Attacking Pokémon.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::Counterattack { amount: 40 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, prevent all damage done to this Pokémon by attacks if that damage is 40 or less.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::PreventDamageIfLessOrEqual { threshold: 40 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, the Defending Pokémon can't attack.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::CannotAttack,
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, the Defending Pokémon can't retreat.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::NoRetreat,
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, they can't get any points.",
        Mechanic::DamageAndOpponentCantGetPointsNextTurn,
    );
    map.insert(
        "During your opponent's next turn, they can't play any Item cards from their hand.",
        Mechanic::DamageAndTurnEffect {
            effect: TurnEffect::NoItemCards,
            duration: 1,
        },
    );
    map.insert(
        "During your opponent's next turn, they can't take any Energy from their Energy Zone to attach to their Active Pokémon.",
        Mechanic::DamageAndTurnEffect {
            effect: TurnEffect::NoEnergyFromZoneToActive,
            duration: 1,
        },
    );
    map.insert(
        "During your opponent's next turn, this Pokémon takes +30 damage from attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedVulnerability { amount: 30 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, this Pokémon takes -20 damage from attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::ReducedDamage { amount: 20 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, this Pokémon takes -30 damage from attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::ReducedDamage { amount: 30 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, this Pokémon takes -50 damage from attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::ReducedDamage { amount: 50 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "Flip 2 coins. For each heads, discard a random Energy from your opponent's Active Pokémon. If both of them are tails, this attack does nothing.",
        Mechanic::CoinFlipsDiscardEnergyFromOpponentActiveOrNothing { num_coins: 2 },
    );
    map.insert(
        "Flip 2 coins. If both of them are heads, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfBothHeads { extra_damage: 70 },
    );
    map.insert(
        "Flip 2 coins. If both of them are heads, this attack does 80 more damage.",
        Mechanic::ExtraDamageIfBothHeads { extra_damage: 80 },
    );
    map.insert(
        "Flip 2 coins. If both of them are heads, this attack does 100 more damage.",
        Mechanic::ExtraDamageIfBothHeads { extra_damage: 100 },
    );
    map.insert(
        "Flip 2 coins. If both of them are heads, your opponent's Active Pokémon is Knocked Out.",
        Mechanic::AllHeadsKnockOutOpponentActive { num_coins: 2 },
    );
    map.insert(
        "Flip 2 coins. If both of them are tails, this attack does nothing.",
        Mechanic::NoDamageIfAllTails { num_coins: 2 },
    );
    map.insert(
        "Flip 2 coins. This attack does 100 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 100,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 110 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 110,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 20 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 20,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 20 more damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: true,
            damage_per_head: 20,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 30 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 30,
            num_coins: 2,
        },
    );
    map.insert("Flip 2 coins. This attack does 30 damage for each heads. If this Pokémon has Lucky Mittens attached, flip 4 coins instead.",
        Mechanic::ExtraDamageForEachHeadsWithToolBoost {
            num_coins: 2,
            damage_per_head: 30,
            boosted_num_coins: 4,
            tool: CardId::B1220LuckyMittens
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 30 more damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: true,
            damage_per_head: 30,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 40 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 40,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 50 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 50,
            num_coins: 2,
        },
    );
    map.insert("Flip 2 coins. This attack does 70 damage for each heads. If at least 1 of them is heads, your opponent's Active Pokémon is now Burned.", Mechanic::ExtraDamageForEachHeadsWithStatusAtLeast { num_coins: 2, damage_per_head: 70, status: StatusCondition::Burned, min_heads: 1 });
    map.insert(
        "Flip 2 coins. This attack does 70 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 70,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 80 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 80,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 60 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 60,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 3 coins. This attack does 80 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 80,
            num_coins: 3,
        },
    );
    map.insert("Flip 3 coins. For each heads, a card is chosen at random from your opponent's hand. Your opponent reveals that card and shuffles it into their deck.", Mechanic::CoinFlipsShuffleOpponentHandCards { num_coins: 3 });
    map.insert("Flip 3 coins. Take an amount of [R] Energy from your Energy Zone equal to the number of heads and attach it to your Benched [R] Pokémon in any way you like.", Mechanic::MoltresExInfernoDance);
    map.insert(
        "Flip 3 coins. For each heads, produce a [R] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::CoinFlipsAttachEnergyToSelf {
            num_coins: 3,
            energy_type: EnergyType::Fire,
        },
    );
    map.insert(
        "Flip 3 coins. This attack does 10 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 10,
            num_coins: 3,
        },
    );
    map.insert(
        "Flip 3 coins. This attack does 20 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 20,
            num_coins: 3,
        },
    );
    map.insert(
        "Flip 3 coins. This attack does 40 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 40,
            num_coins: 3,
        },
    );
    map.insert(
        "Flip 3 coins. This attack does 50 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 50,
            num_coins: 3,
        },
    );
    map.insert(
        "Flip 3 coins. This attack does 50 more damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: true,
            damage_per_head: 50,
            num_coins: 3,
        },
    );
    map.insert(
        "Flip 3 coins. This attack does 60 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 60,
            num_coins: 3,
        },
    );
    map.insert(
        "Flip 3 coins. This attack does 60 damage for each heads. This Pokémon is now Confused.",
        Mechanic::ExtraDamageForEachHeadsSelfStatus {
            num_coins: 3,
            damage_per_head: 60,
            status: StatusCondition::Confused,
        },
    );
    map.insert(
        "Flip 4 coins. This attack does 20 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 20,
            num_coins: 4,
        },
    );
    map.insert(
        "Flip 4 coins. This attack does 40 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 40,
            num_coins: 4,
        },
    );
    map.insert("Flip 4 coins. This attack does 40 damage for each heads. If at least 2 of them are heads, your opponent's Active Pokémon is now Poisoned.", Mechanic::ExtraDamageForEachHeadsWithStatusAtLeast { num_coins: 4, damage_per_head: 40, status: StatusCondition::Poisoned, min_heads: 2 });
    map.insert(
        "Flip 4 coins. This attack does 50 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 50,
            num_coins: 4,
        },
    );
    map.insert(
        "Flip 9 coins. This attack does 20 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 20,
            num_coins: 9,
        },
    );
    map.insert("Flip a coin for each Energy attached to this Pokémon. This attack does 50 damage for each heads.", Mechanic::CelebiExPowerfulBloom);
    map.insert(
        "Flip a coin for each Pokémon you have in play. This attack does 30 damage for each heads.",
        Mechanic::CoinFlipPerPokemonInPlay {
            damage_per_head: 30,
        },
    );
    map.insert(
        "Flip a coin for each Pokémon you have in play. This attack does 20 damage for each heads.",
        Mechanic::CoinFlipPerPokemonInPlay {
            damage_per_head: 20,
        },
    );
    map.insert(
        "Flip a coin for each Pokémon you have in play. This attack does 40 damage for each heads.",
        Mechanic::CoinFlipPerPokemonInPlay {
            damage_per_head: 40,
        },
    );
    map.insert(
        "Flip a coin for each [M] Energy attached to this Pokémon. This attack does 50 damage for each heads.",
        Mechanic::CoinFlipPerSpecificEnergyType {
            energy_type: EnergyType::Metal,
            include_fixed_damage: false,
            damage_per_heads: 50,
        },
    );
    map.insert("Flip a coin until you get tails. For each heads, discard a random Energy from your opponent's Active Pokémon.", Mechanic::VaporeonHyperWhirlpool);
    map.insert(
        "Flip a coin until you get tails. This attack does 20 damage for each heads.",
        Mechanic::FlipUntilTailsDamage {
            damage_per_heads: 20,
        },
    );
    map.insert(
        "Flip a coin until you get tails. This attack does 30 more damage for each heads.",
        Mechanic::FlipUntilTailsBonusDamage {
            damage_per_heads: 30,
        },
    );
    map.insert(
        "Flip a coin until you get tails. This attack does 40 damage for each heads.",
        Mechanic::FlipUntilTailsDamage {
            damage_per_heads: 40,
        },
    );
    map.insert(
        "Flip a coin until you get tails. This attack does 40 more damage for each heads.",
        Mechanic::FlipUntilTailsBonusDamage {
            damage_per_heads: 40,
        },
    );
    map.insert(
        "Flip a coin until you get tails. This attack does 60 damage for each heads.",
        Mechanic::FlipUntilTailsDamage {
            damage_per_heads: 60,
        },
    );
    map.insert(
        "Flip a coin until you get tails. This attack does 70 damage for each heads.",
        Mechanic::FlipUntilTailsDamage {
            damage_per_heads: 70,
        },
    );
    map.insert(
        "Flip a coin. If heads, choose 1 of your opponent's Active Pokémon's attacks and use it as this attack.",
        Mechanic::CopyAttack {
            source: CopyAttackSource::OpponentActive,
            require_attacker_energy_match: false,
            coin_flip: true,
        },
    );
    map.insert(
        "Flip a coin. If heads, discard a random Energy from your opponent's Active Pokémon.",
        Mechanic::CoinFlipDiscardEnergyFromOpponentActive,
    );
    map.insert(
        "Flip a coin. If heads, discard a random card from your opponent's hand.",
        Mechanic::CoinFlipDiscardRandomOpponentHandCard,
    );
    map.insert(
        "Flip a coin. If heads, during your opponent's next turn, prevent all damage done to this Pokémon by attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::PreventAllDamageAndEffects,
            duration: 1,
            coin_flip: true,
        },
    );
    map.insert("Flip a coin. If heads, during your opponent's next turn, prevent all damage from—and effects of—attacks done to this Pokémon.", Mechanic::DamageAndCardEffect {
        opponent: false,
        effect: CardEffect::PreventAllDamageAndEffects,
        duration: 1,
        coin_flip: true,
    });
    map.insert(
        "Flip a coin. If heads, put your opponent's Active Pokémon into their hand.",
        Mechanic::CoinFlipReturnOpponentActiveToHand,
    );
    map.insert(
        "Flip a coin. If heads, switch in 1 of your opponent's Benched Pokémon to the Active Spot.",
        Mechanic::CoinFlipKnockBackOpponentActive,
    );
    map.insert(
        "Flip a coin. If heads, your opponent shuffles their Active Pokémon into their deck.",
        Mechanic::ShuffleOpponentActiveIntoDeck,
    );
    map.insert("Flip a coin. If heads, the Defending Pokémon can't attack during your opponent's next turn.", Mechanic::DamageAndCardEffect {
        opponent: true,
        effect: CardEffect::CannotAttack,
        duration: 1,
        coin_flip: true,
    });
    map.insert(
        "Flip a coin. If heads, this attack does 20 more damage.",
        Mechanic::CoinFlipExtraDamage { extra_damage: 20 },
    );
    map.insert(
        "Flip a coin. If heads, this attack does 30 more damage.",
        Mechanic::CoinFlipExtraDamage { extra_damage: 30 },
    );
    map.insert(
        "Flip a coin. If heads, this attack does 40 more damage.",
        Mechanic::CoinFlipExtraDamage { extra_damage: 40 },
    );
    map.insert("Flip a coin. If heads, this attack does 40 more damage. If tails, this Pokémon also does 20 damage to itself.", Mechanic::CoinFlipExtraDamageOrSelfDamage {
        extra_damage: 40,
        self_damage: 20,
    });
    map.insert("Flip a coin. If heads, this attack does 50 more damage. If tails, this Pokémon also does 50 damage to itself.", Mechanic::CoinFlipExtraDamageOrSelfDamage {
        extra_damage: 50,
        self_damage: 50,
    });
    map.insert(
        "Flip a coin. If heads, this attack does 50 more damage.",
        Mechanic::CoinFlipExtraDamage { extra_damage: 50 },
    );
    map.insert(
        "Flip a coin. If heads, this attack does 60 more damage.",
        Mechanic::CoinFlipExtraDamage { extra_damage: 60 },
    );
    map.insert(
        "Flip a coin. If heads, this attack does 60 more damage. If tails, this Pokémon also does 20 damage to itself.",
        Mechanic::CoinFlipExtraDamageOrSelfDamage {
            extra_damage: 60,
            self_damage: 20,
        },
    );
    map.insert(
        "Flip a coin. If heads, this attack does 70 more damage.",
        Mechanic::CoinFlipExtraDamage { extra_damage: 70 },
    );
    map.insert(
        "Flip a coin. If heads, this attack does 80 more damage.",
        Mechanic::CoinFlipExtraDamage { extra_damage: 80 },
    );
    map.insert("Flip a coin. If heads, your opponent reveals a random card from their hand and shuffles it into their deck.", Mechanic::CoinFlipShuffleRandomOpponentHandCardIntoDeck);
    map.insert(
        "Flip a coin. If heads, your opponent reveals their hand. Choose a Supporter card you find there and discard it.",
        Mechanic::OminousClaw,
    );
    map.insert(
        "Flip a coin. If heads, your opponent's Active Pokémon is now Burned.",
        Mechanic::ChanceStatusAttack {
            condition: StatusCondition::Burned,
        },
    );
    map.insert(
        "Flip a coin. If heads, your opponent's Active Pokémon is now Confused.",
        Mechanic::ChanceStatusAttack {
            condition: StatusCondition::Confused,
        },
    );
    map.insert(
        "Flip a coin. If heads, your opponent's Active Pokémon is now Confused. If tails, this Pokémon is now Confused.",
        Mechanic::CoinFlipStatusSelfOrOpponent {
            status: StatusCondition::Confused,
        },
    );
    map.insert(
        "Flip a coin. If heads, your opponent's Active Pokémon is now Paralyzed.",
        Mechanic::ChanceStatusAttack {
            condition: StatusCondition::Paralyzed,
        },
    );
    map.insert(
        "Flip a coin. If heads, your opponent's Active Pokémon is now Paralyzed. If tails, your opponent's Active Pokémon is now Confused.",
        Mechanic::CoinFlipStatusOutcome {
            heads_status: StatusCondition::Paralyzed,
            tails_status: StatusCondition::Confused,
        },
    );
    map.insert(
        "Flip a coin. If heads, your opponent's Active Pokémon is now Poisoned and Paralyzed.",
        Mechanic::ChanceMultipleStatusAttack {
            conditions: vec![StatusCondition::Poisoned, StatusCondition::Paralyzed],
        },
    );
    map.insert(
        "Flip a coin. If heads, your opponent's Active Pokémon's remaining HP is now 10.",
        Mechanic::CoinFlipSetOpponentHpTo { hp: 10 },
    );
    map.insert(
        "Flip a coin. If tails, discard 2 random Energy from this Pokémon.",
        Mechanic::CoinFlipSelfDiscardRandomEnergy { count: 2 },
    );
    map.insert(
        "Flip a coin. If tails, during your next turn, this Pokémon can't attack.",
        Mechanic::CoinFlipTailsSelfCardEffect {
            effect: CardEffect::CannotAttack,
            duration: 2,
        },
    );
    map.insert(
        "Flip a coin. If tails, this Pokémon also does 20 damage to itself.",
        Mechanic::CoinFlipSelfDamage { self_damage: 20 },
    );
    map.insert(
        "Flip a coin. If tails, this Pokémon also does 30 damage to itself.",
        Mechanic::CoinFlipSelfDamage { self_damage: 30 },
    );
    map.insert(
        "Flip a coin. If tails, this attack does nothing.",
        Mechanic::CoinFlipNoEffect,
    );
    map.insert("Flip a coin. If tails, this attack does nothing. If heads, during your opponent's next turn, prevent all damage from—and effects of—attacks done to this Pokémon.", Mechanic::CoinFlipNoDamageOrDamageAndCardEffect {
        opponent: false,
        effect: CardEffect::PreventAllDamageAndEffects,
        duration: 1,
    });
    map.insert(
        "Flip a coin. If tails, this attack does nothing. If heads, your opponent's Active Pokémon is now Paralyzed.",
        Mechanic::CoinFlipNoDamageOrStatusAttack {
            status: StatusCondition::Paralyzed,
        },
    );
    map.insert(
        "Halve your opponent's Active Pokémon's remaining HP, rounded down.",
        Mechanic::HalveOpponentActiveHp,
    );
    map.insert(
        "Heal 10 damage from this Pokémon.",
        Mechanic::SelfHeal { amount: 10 },
    );
    map.insert(
        "Heal 20 damage from each of your Pokémon.",
        Mechanic::HealAllYourPokemon {
            amount: 20,
            energy_type: None,
        },
    );
    map.insert(
        "Heal 20 damage from this Pokémon.",
        Mechanic::SelfHeal { amount: 20 },
    );
    map.insert(
        "Heal 30 damage from each of your Benched Basic Pokémon.",
        Mechanic::HealAllBenchedPokemon {
            amount: 30,
            only_basic: true,
        },
    );
    map.insert(
        "Heal 30 damage from this Pokémon.",
        Mechanic::SelfHeal { amount: 30 },
    );
    map.insert(
        "Heal 30 damage from this Pokémon. During your opponent's next turn, the Defending Pokémon can't retreat.",
        Mechanic::SelfHealAndCardEffect {
            heal_amount: 30,
            opponent: true,
            effect: CardEffect::NoRetreat,
            duration: 1,
        },
    );
    map.insert(
        "Heal 40 damage from this Pokémon.",
        Mechanic::SelfHeal { amount: 40 },
    );
    map.insert(
        "Heal 50 damage from 1 of your Benched Pokémon.",
        Mechanic::HealOneYourBenchedPokemon { amount: 50 },
    );
    map.insert("Heal from this Pokémon the same amount of damage you did to your opponent's Active Pokémon.", Mechanic::HealEqualToDamageDealt);
    map.insert(
        "If 1 of your Pokémon used Sweets Relay during your last turn, this attack does 20 more damage.",
        Mechanic::ExtraDamageIfAttackUsedDuringOwnLastTurn {
            attack_name: "Sweets Relay".to_string(),
            extra_damage: 20,
        },
    );
    map.insert(
        "If 1 of your Pokémon used Sweets Relay during your last turn, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfAttackUsedDuringOwnLastTurn {
            attack_name: "Sweets Relay".to_string(),
            extra_damage: 30,
        },
    );
    map.insert(
        "If 1 of your Pokémon used Sweets Relay during your last turn, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfAttackUsedDuringOwnLastTurn {
            attack_name: "Sweets Relay".to_string(),
            extra_damage: 60,
        },
    );
    map.insert(
        "If Durant is on your Bench, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfPokemonOnBench {
            pokemon_name: "Durant".to_string(),
            extra_damage: 40,
        },
    );
    map.insert(
        "If Latios is on your Bench, this attack does 20 more damage.",
        Mechanic::ExtraDamageIfPokemonOnBench {
            pokemon_name: "Latios".to_string(),
            extra_damage: 20,
        },
    );
    map.insert(
        "If Passimian is on your Bench, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfPokemonOnBench {
            pokemon_name: "Passimian".to_string(),
            extra_damage: 40,
        },
    );
    map.insert(
        "If any of your Benched Pokémon have damage on them, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfAnyBenchedDamaged { extra_damage: 50 },
    );
    map.insert("If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 60 more damage.", Mechanic::ExtraDamageIfKnockedOutLastTurn { energy_type: None, extra_damage: 60, status: None });
    map.insert("If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 40 more damage.", Mechanic::ExtraDamageIfKnockedOutLastTurn { energy_type: None, extra_damage: 40, status: None });
    map.insert("If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 50 more damage.", Mechanic::ExtraDamageIfKnockedOutLastTurn { energy_type: None, extra_damage: 50, status: None });
    map.insert("If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 70 more damage.", Mechanic::ExtraDamageIfKnockedOutLastTurn { energy_type: None, extra_damage: 70, status: None });
    map.insert("If the Defending Pokémon is a Basic Pokémon, it can't attack during your opponent's next turn.", Mechanic::BlockBasicAttack);
    // Octillery - Octazooka. The effect lasts until the Defending Pokemon leaves the Active
    // Spot, which `u8::MAX` models: effects are cleared whenever a Pokemon leaves the Active
    // Spot, and no game lasts 255 turns. It does not stack, but stacking would be a no-op
    // anyway since the block check only asks whether the effect is present.
    map.insert(
        "If the Defending Pokémon tries to use an attack, your opponent flips a coin. If tails, that attack doesn't happen. This effect lasts until the Defending Pokémon leaves the Active Spot, and it doesn't stack.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::CoinFlipToBlockAttack,
            duration: u8::MAX,
            coin_flip: false,
        },
    );
    map.insert(
        "If this Pokémon evolved during this turn, this attack does 20 more damage.",
        Mechanic::ExtraDamageIfEvolvedThisTurn { extra_damage: 20 },
    );
    map.insert(
        "If this Pokémon has 2 or more different types of Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfDifferentEnergyTypesAttached {
            minimum_types: 2,
            extra_damage: 60,
        },
    );
    map.insert(
        "If this Pokémon has a Pokémon Tool attached, this attack does 20 more damage.",
        Mechanic::ExtraDamageIfToolAttached { extra_damage: 20 },
    );
    map.insert(
        "If this Pokémon has a Pokémon Tool attached, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfToolAttached { extra_damage: 30 },
    );
    map.insert(
        "If this Pokémon has a Pokémon Tool attached, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfToolAttached { extra_damage: 40 },
    );
    map.insert(
        "If this Pokémon has a Pokémon Tool attached, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfToolAttached { extra_damage: 50 },
    );
    map.insert(
        "This attack does 30 damage for each Pokémon Tool attached to all of your Pokémon.",
        Mechanic::DamagePerOwnToolAttached { damage_per: 30 },
    );
    map.insert(
        "This attack does 40 damage for each Pokémon Tool attached to all of your Pokémon.",
        Mechanic::DamagePerOwnToolAttached { damage_per: 40 },
    );
    map.insert(
        "If this Pokémon has any [W] Energy attached, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfSelfHasTypeEnergy {
            energy_type: EnergyType::Water,
            extra_damage: 40,
        },
    );
    map.insert(
        "If this Pokémon has any [W] Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfSelfHasTypeEnergy {
            energy_type: EnergyType::Water,
            extra_damage: 60,
        },
    );
    map.insert("If this Pokémon has at least 1 extra [W] Energy attached, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Water],
            extra_damage: 40,
        },
    );
    map.insert("If this Pokémon has at least 2 extra [F] Energy attached, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Fighting, EnergyType::Fighting],
            extra_damage: 50,
        },
    );
    map.insert("If this Pokémon has at least 2 extra [F] Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Fighting, EnergyType::Fighting],
            extra_damage: 60,
        },
    );
    map.insert("If this Pokémon has at least 2 extra [L] Energy attached, this attack does 80 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Lightning, EnergyType::Lightning],
            extra_damage: 80,
        },
    );
    map.insert("If this Pokémon has at least 2 extra [R] Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Fire, EnergyType::Fire],
            extra_damage: 60,
        },
    );
    map.insert("If this Pokémon has at least 2 extra [W] Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Water, EnergyType::Water],
            extra_damage: 60,
        },
    );
    map.insert("If this Pokémon has at least 3 extra [G] Energy attached, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Grass, EnergyType::Grass, EnergyType::Grass],
            extra_damage: 70,
        },
    );
    map.insert("If this Pokémon has at least 3 extra [W] Energy attached, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Water, EnergyType::Water, EnergyType::Water],
            extra_damage: 70,
        },
    );
    map.insert(
        "If this Pokémon has damage on it, this attack can be used for 1 [L] Energy.",
        Mechanic::AlternateAttackCost {
            condition: AttackCostCondition::SelfHasDamage,
            cost: vec![EnergyType::Lightning],
        },
    );
    map.insert(
        "If this Pokémon has damage on it, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 40,
            opponent: false,
        },
    );
    map.insert(
        "If this Pokémon has damage on it, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 50,
            opponent: false,
        },
    );
    map.insert(
        "If this Pokémon has damage on it, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 60,
            opponent: false,
        },
    );
    map.insert(
        "If this Pokémon has no damage on it, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfUndamaged { extra_damage: 40 },
    );
    map.insert(
        "If this Pokémon has damage on it, this attack does -100 damage.",
        Mechanic::ReducedDamageIfSelfDamaged { reduction: 100 },
    );
    map.insert(
        "During this turn, if this Pokémon moved from your Bench to the Active Spot, your opponent's Active Pokémon is now Paralyzed.",
        Mechanic::DamageAndStatusIfMovedFromBench {
            condition: StatusCondition::Paralyzed,
        },
    );
    map.insert(
        "If this Pokémon moved from your Bench to the Active Spot this turn, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfMovedFromBench { extra_damage: 50 },
    );
    map.insert(
        "If this Pokémon moved from your Bench to the Active Spot this turn, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfMovedFromBench { extra_damage: 60 },
    );
    map.insert(
        "If this is the first time this Pokémon has used an attack after coming into play, this attack does 20 more damage, and your opponent's Active Pokémon is now Paralyzed.",
        Mechanic::FirstAttackBonusDamageAndStatus {
            extra_damage: 20,
            conditions: vec![StatusCondition::Paralyzed],
        },
    );
    map.insert(
        "If this is the first time this Pokémon has used an attack after coming into play, during your opponent's next turn, they can't use any Trainer cards from their hand.",
        Mechanic::FirstAttackBonusTurnEffect {
            effect: TurnEffect::NoTrainerCards,
            duration: 1,
        },
    );
    map.insert(
        "If this Pokémon was damaged by an attack during your opponent's last turn while it was in the Active Spot, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfDamagedWhileActiveLastTurn { extra_damage: 50 },
    );
    map.insert(
        "If this Pokémon's remaining HP is 30 or less, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfSelfHpAtMost {
            threshold: 30,
            extra_damage: 60,
        },
    );
    map.insert(
        "If you have exactly 1, 3, or 5 cards in your hand, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfHandSizeIn {
            hand_sizes: vec![1, 3, 5],
            extra_damage: 60,
        },
    );
    map.insert(
        "If you have exactly 2, 4, or 6 cards in your hand, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfHandSizeIn {
            hand_sizes: vec![2, 4, 6],
            extra_damage: 30,
        },
    );
    map.insert(
        "If you played a Supporter card from your hand during this turn, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfSupportPlayedThisTurn { extra_damage: 50 },
    );
    // Rotom - Assault Laser
    map.insert(
        "If your opponent's Active Pokémon has a Pokémon Tool attached, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfDefenderToolAttached { extra_damage: 30 },
    );
    map.insert(
        "If your opponent's Active Pokémon has an Ability, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfOpponentActiveHasAbility { extra_damage: 40 },
    );
    map.insert(
        "If your opponent's Active Pokémon has damage on it, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 30,
            opponent: true,
        },
    );
    // Team Rocket's Scyther - Second Strike
    map.insert(
        "If your opponent's Active Pokémon has damage on it, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 70,
            opponent: true,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon has damage on it, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 40,
            opponent: true,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon has damage on it, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 50,
            opponent: true,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon has damage on it, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 60,
            opponent: true,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon has more remaining HP than this Pokémon, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfOpponentHpMoreThanSelf { extra_damage: 50 },
    );
    // Swalot - Swallow Up
    map.insert(
        "If your opponent's Active Pokémon has less remaining HP than this Pokémon, this attack does 80 more damage.",
        Mechanic::ExtraDamageIfOpponentHpLessThanSelf { extra_damage: 80 },
    );
    // Marowak - Punish
    map.insert(
        "If your opponent's Active Pokémon has \u{201c}Team Rocket\u{201d} in its name, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfDefenderNameContains {
            substring: "Team Rocket".to_string(),
            extra_damage: 70,
        },
    );
    // Heatmor - Roasting Heat
    map.insert(
        "If your opponent's Active Pokémon is Burned, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfDefenderBurned { extra_damage: 60 },
    );
    map.insert(
        "If your opponent's Active Pokémon is Poisoned, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfDefenderPoisoned { extra_damage: 40 },
    );
    map.insert(
        "If your opponent's Active Pokémon is Poisoned, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfDefenderPoisoned { extra_damage: 50 },
    );
    map.insert(
        "If your opponent's Active Pokémon is Poisoned, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfDefenderPoisoned { extra_damage: 60 },
    );
    map.insert(
        "If your opponent's Active Pokémon is Poisoned, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfDefenderPoisoned { extra_damage: 70 },
    );
    // Team Rocket's Muk - Poison Absorption
    map.insert(
        "If your opponent's Active Pokémon is Poisoned, heal 60 damage from this Pokémon.",
        Mechanic::SelfHealIfDefenderPoisoned { amount: 60 },
    );
    // Seviper - Fateful Fang
    map.insert(
        "If your opponent's Active Pokémon is Zangoose, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfDefenderNamed {
            name: "Zangoose".to_string(),
            extra_damage: 40,
        },
    );
    // Araquanid - Dangerous Claws
    map.insert(
        "If your opponent's Active Pokémon is a Basic Pokémon, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfDefenderIsBasic { extra_damage: 60 },
    );
    // Stoutland - Dangerous Bite
    map.insert(
        "If your opponent's Active Pokémon is a Basic Pokémon, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfDefenderIsBasic { extra_damage: 70 },
    );
    map.insert(
        "If your opponent's Active Pokémon is a Pokémon ex, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfEx { extra_damage: 30 },
    );
    map.insert(
        "If your opponent's Active Pokémon is a Pokémon ex, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfEx { extra_damage: 40 },
    );
    map.insert(
        "If your opponent's Active Pokémon is a Pokémon ex, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfEx { extra_damage: 70 },
    );
    map.insert(
        "If your opponent's Active Pokémon is a Pokémon ex, this attack does 80 more damage.",
        Mechanic::ExtraDamageIfEx { extra_damage: 80 },
    );
    // Silvally - Gold Breaker
    map.insert(
        "If your opponent's Active Pokémon is a Pokémon ex, this attack does 90 more damage.",
        Mechanic::ExtraDamageIfEx { extra_damage: 90 },
    );
    // Hawlucha - Justified Press
    map.insert(
        "If your opponent's Active Pokémon is a [D] Pokémon, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfDefenderType {
            energy_type: EnergyType::Darkness,
            extra_damage: 30,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon is a [F] Pokémon, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfDefenderType {
            energy_type: EnergyType::Fighting,
            extra_damage: 30,
        },
    );
    // Sealeo - Frozen Splash
    map.insert(
        "If your opponent's Active Pokémon is a [F] Pokémon, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfDefenderType {
            energy_type: EnergyType::Fighting,
            extra_damage: 70,
        },
    );
    // Fearow - Peck Bugs
    map.insert(
        "If your opponent's Active Pokémon is a [G] Pokémon, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfDefenderType {
            energy_type: EnergyType::Grass,
            extra_damage: 40,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon is a [G] Pokémon, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfDefenderType {
            energy_type: EnergyType::Grass,
            extra_damage: 50,
        },
    );
    // Mawile - Iron Beam Breaker
    map.insert(
        "If your opponent's Active Pokémon is a [M] Pokémon, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfDefenderType {
            energy_type: EnergyType::Metal,
            extra_damage: 30,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon is affected by a Special Condition, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfOpponentHasSpecialCondition { extra_damage: 60 },
    );
    // Kangaskhan - Cross-Cut
    map.insert(
        "If your opponent's Active Pokémon is an Evolution Pokémon, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfDefenderIsEvolution { extra_damage: 40 },
    );
    // Celebi - Temporal Leaves
    map.insert(
        "If your opponent's Active Pokémon is an evolved Pokémon, devolve it by putting the highest Stage Evolution card on it into your opponent's hand.",
        Mechanic::DevolveOpponentActive,
    );
    map.insert("If your opponent's Pokémon is Knocked Out by damage from this attack, this Pokémon also does 50 damage to itself.", Mechanic::RecoilIfKo { self_damage: 50 });
    // Swanna - Feathery Cyclone
    map.insert(
        "Move all Energy from this Pokémon to 1 of your Benched Pokémon.",
        Mechanic::MoveEnergyToOneBenched { amount: None },
    );
    map.insert(
        "Move all [P] Energy from this Pokémon to 1 of your Benched Pokémon.",
        Mechanic::MoveAllEnergyTypeToBench {
            energy_type: EnergyType::Psychic,
        },
    );
    map.insert(
        "Prevent all damage done to this Pokémon by attacks from Basic Pokémon during your opponent's next turn.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::PreventDamageFromBasic,
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "Put 1 random Basic Pokémon from your deck onto your Bench.",
        Mechanic::SearchToBenchBasic,
    );
    map.insert(
        "Put 1 random Koffing from your deck onto your Bench.",
        Mechanic::SearchToBenchByName {
            name: "Koffing".to_string(),
        },
    );
    map.insert(
        "Put 1 random Nidoran♂ from your deck onto your Bench.",
        Mechanic::SearchToBenchByName {
            name: "Nidoran♂".to_string(),
        },
    );
    map.insert(
        "Put 1 random Poliwag from your deck onto your Bench.",
        Mechanic::SearchToBenchByName {
            name: "Poliwag".to_string(),
        },
    );
    map.insert(
        "Put 1 random Weedle from your deck onto your Bench.",
        Mechanic::SearchToBenchByName {
            name: "Weedle".to_string(),
        },
    );
    map.insert(
        "Put 1 random Starly from your deck onto your Bench.",
        Mechanic::SearchToBenchByName {
            name: "Starly".to_string(),
        },
    );
    // Wishiwashi - Call for Family
    map.insert(
        "Put 1 random Wishiwashi or Wishiwashi ex from your deck onto your Bench.",
        Mechanic::SearchToBenchByNames {
            names: vec!["Wishiwashi".to_string(), "Wishiwashi ex".to_string()],
            count: 1,
        },
    );
    map.insert(
        "Put 1 random [G] Pokémon from your deck into your hand.",
        Mechanic::SearchToHandByEnergy {
            energy_type: EnergyType::Grass,
        },
    );
    map.insert(
        "Put a random Supporter card from your deck into your hand.",
        Mechanic::SearchToHandSupporterCard,
    );
    map.insert(
        "Put a random Pokémon from your deck into your hand.",
        Mechanic::SearchRandomPokemonToHand,
    );
    map.insert("Put a random card from your deck that evolves from this Pokémon onto this Pokémon to evolve it.", Mechanic::MagikarpWaterfallEvolution);
    map.insert(
        "Put a random card that evolves from Rockruff from your deck into your hand.",
        Mechanic::SearchToHandByEvolvesFrom {
            name: "Rockruff".to_string(),
        },
    );
    // Vespiquen - Honey Rush
    map.insert(
        "Reveal all of the Sweet Honey in your hand, and this attack does 50 damage for each card you revealed in this way.",
        Mechanic::DamagePerNamedCardInHand {
            card_name: "Sweet Honey".to_string(),
            damage_per_card: 50,
        },
    );
    // Golurk - Heavy Rocket
    map.insert(
        "Reveal the top 3 cards of your deck. This attack does 60 damage for each Pokémon with a Retreat Cost of 3 or more you find there. Shuffle the revealed cards back into your deck.",
        Mechanic::RevealTopDamagePerMatch {
            count: 3,
            damage_per_match: 60,
            criterion: RevealCriterion::PokemonWithRetreatCostAtLeast(3),
        },
    );
    // Team Rocket's Wobbuffet - Rocket Frenzy
    map.insert(
        "Reveal the top 6 cards of your deck. This attack does 30 damage for each Pokémon you find there that has \u{201c}Team Rocket\u{201d} in its name. Shuffle the revealed cards back into your deck.",
        Mechanic::RevealTopDamagePerMatch {
            count: 6,
            damage_per_match: 30,
            criterion: RevealCriterion::PokemonWithNameContaining("Team Rocket".to_string()),
        },
    );
    // Chatot - Mimic / Mime Jr. - Mime-y Shuffle
    map.insert(
        "Shuffle your hand into your deck. Draw a card for each card in your opponent's hand.",
        Mechanic::ShuffleHandAndDrawPerOpponentHandCard,
    );
    map.insert(
        "Switch out your opponent's Active Pokémon to the Bench. (Your opponent chooses the new Active Pokémon.)",
        Mechanic::KnockBackOpponentActive,
    );
    map.insert(
        "Switch this Pokémon with 1 of your Benched Pokémon.",
        Mechanic::SwitchSelfWithBench,
    );
    map.insert(
        "You may switch this Pokémon with 1 of your Benched Pokémon.",
        Mechanic::MaySwitchSelfWithBench,
    );
    // Tapu Koko - Volt Switch
    map.insert(
        "Switch this Pokémon with 1 of your Benched [L] Pokémon.",
        Mechanic::SwitchSelfWithBenchOfType {
            energy_type: EnergyType::Lightning,
        },
    );
    map.insert(
        "Take 2 [M] Energy from your Energy Zone and attach it to 1 of your Benched Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Metal, EnergyType::Metal],
            target_benched_type: None,
        },
    );
    map.insert(
        "Take 2 [G] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Grass, EnergyType::Grass],
        },
    );
    map.insert(
        "Take 3 [R] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Fire, EnergyType::Fire, EnergyType::Fire],
        },
    );
    map.insert(
        "Take a [C] Energy from your Energy Zone and attach it to 1 of your Benched Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Colorless],
            target_benched_type: None,
        },
    );
    map.insert(
        "Take a [C] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Colorless],
        },
    );
    map.insert(
        "Take a [G] Energy from your Energy Zone and attach it to 1 of your Benched [G] Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Grass],
            target_benched_type: Some(EnergyType::Grass),
        },
    );
    map.insert(
        "Take a [G] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Grass],
        },
    );
    map.insert(
        "Take a [L] Energy from your Energy Zone and attach it to 1 of your Benched Basic Pokémon.",
        Mechanic::AttachEnergyToBenchedBasic {
            energy_type: EnergyType::Lightning,
        },
    );
    map.insert(
        "Take a [L] Energy from your Energy Zone and attach it to 1 of your Benched [L] Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Lightning],
            target_benched_type: Some(EnergyType::Lightning),
        },
    );
    map.insert(
        "Take a [L] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Lightning],
        },
    );
    map.insert(
        "Take a [M] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Metal],
        },
    );
    // Uxie - Mind Boost
    map.insert(
        "Take a [P] Energy from your Energy Zone and attach it to Mesprit or Azelf.",
        Mechanic::AttachEnergyFromZoneToNamed {
            energy_type: EnergyType::Psychic,
            names: vec!["Mesprit".to_string(), "Azelf".to_string()],
        },
    );
    map.insert(
        "Take a [P] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Psychic],
        },
    );
    map.insert(
        "Take a [R] Energy from your Energy Zone and attach it to 1 of your Benched Basic Pokémon.",
        Mechanic::AttachEnergyToBenchedBasic {
            energy_type: EnergyType::Fire,
        },
    );
    map.insert(
        "Take a [R] Energy from your Energy Zone and attach it to 1 of your Benched Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Fire],
            target_benched_type: None,
        },
    );
    map.insert(
        "Take a [R] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Fire],
        },
    );
    map.insert(
        "Take a [R], [W], and [L] Energy from your Energy Zone and attach them to your Benched Basic Pokémon in any way you like.",
        Mechanic::AttachEnergiesAnyWayToBenchedBasic {
            energies: vec![EnergyType::Fire, EnergyType::Water, EnergyType::Lightning],
        },
    );
    map.insert(
        "Take a [W] Energy from your Energy Zone and attach it to 1 of your Benched Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Water],
            target_benched_type: None,
        },
    );
    map.insert(
        "Take a [W] Energy from your Energy Zone and attach it to 1 of your Benched Basic Pokémon.",
        Mechanic::AttachEnergyToBenchedBasic {
            energy_type: EnergyType::Water,
        },
    );
    map.insert(
        "Take a [F] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Fighting],
        },
    );
    map.insert(
        "Take a [W] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Water],
        },
    );
    map.insert(
        "This Pokémon also does 10 damage to itself.",
        Mechanic::SelfDamage { amount: 10 },
    );
    map.insert(
        "This Pokémon also does 20 damage to itself.",
        Mechanic::SelfDamage { amount: 20 },
    );
    map.insert(
        "This Pokémon also does 30 damage to itself.",
        Mechanic::SelfDamage { amount: 30 },
    );
    map.insert(
        "This Pokémon also does 40 damage to itself.",
        Mechanic::SelfDamage { amount: 40 },
    );
    map.insert(
        "This Pokémon also does 50 damage to itself.",
        Mechanic::SelfDamage { amount: 50 },
    );
    map.insert(
        "This Pokémon also does 60 damage to itself.",
        Mechanic::SelfDamage { amount: 60 },
    );
    map.insert(
        "This Pokémon also does 70 damage to itself.",
        Mechanic::SelfDamage { amount: 70 },
    );
    map.insert(
        "This Pokémon is now Asleep.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Asleep],
            target_opponent: false,
        },
    );
    map.insert(
        "This Pokémon is now Asleep. Heal 30 damage from it.",
        Mechanic::SelfAsleepAndHeal { amount: 30 },
    );
    map.insert(
        "This Pokémon is now Confused.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Confused],
            target_opponent: false,
        },
    );
    map.insert(
        "This attack also does 10 damage to 1 of your Benched Pokémon.",
        Mechanic::AlsoChoiceBenchDamage {
            opponent: false,
            damage: 10,
        },
    );
    map.insert(
        "This attack also does 10 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::AlsoChoiceBenchDamage {
            opponent: true,
            damage: 10,
        },
    );
    map.insert(
        "This attack also does 10 damage to each of your Benched Pokémon.",
        Mechanic::AlsoBenchDamage {
            opponent: false,
            damage: 10,
            must_have_energy: false,
        },
    );
    map.insert(
        "This attack also does 10 damage to each of your opponent's Benched Pokémon.",
        Mechanic::AlsoBenchDamage {
            opponent: true,
            damage: 10,
            must_have_energy: false,
        },
    );
    map.insert(
        "This attack also does 20 damage to 1 of your Benched Pokémon.",
        Mechanic::AlsoChoiceBenchDamage {
            opponent: false,
            damage: 20,
        },
    );
    // Mimikyu - Shadow Hit
    map.insert(
        "This attack also does 20 damage to 1 of your Pokémon.",
        Mechanic::AlsoChoiceOwnPokemonDamage { damage: 20 },
    );
    map.insert(
        "This attack also does 20 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::AlsoChoiceBenchDamage {
            opponent: true,
            damage: 20,
        },
    );
    map.insert(
        "This attack also does 20 damage to each of your Benched Pokémon.",
        Mechanic::AlsoBenchDamage {
            opponent: false,
            damage: 20,
            must_have_energy: false,
        },
    );
    map.insert("This attack also does 20 damage to each of your opponent's Benched Pokémon that has any Energy attached.",
        Mechanic::AlsoBenchDamage {
            opponent: true,
            damage: 20,
            must_have_energy: true,
        },
    );
    map.insert(
        "This attack also does 20 damage to each of your opponent's Benched Pokémon.",
        Mechanic::AlsoBenchDamage {
            opponent: true,
            damage: 20,
            must_have_energy: false,
        },
    );
    map.insert(
        "This attack also does 30 damage to 1 of your Benched Pokémon.",
        Mechanic::AlsoChoiceBenchDamage {
            opponent: false,
            damage: 30,
        },
    );
    map.insert(
        "This attack also does 30 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::AlsoChoiceBenchDamage {
            opponent: true,
            damage: 30,
        },
    );
    map.insert(
        "This attack does 10 damage for each of your Benched [L] Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: false,
            damage_per: 10,
            energy_type: Some(EnergyType::Lightning),
            bench_side: BenchSide::YourBench,
        },
    );
    map.insert(
        "This attack does 10 damage to 1 of your opponent's Pokémon.",
        Mechanic::DirectDamage {
            damage: 10,
            bench_only: false,
        },
    );
    map.insert(
        "This attack does 10 damage to each of your opponent's Pokémon.",
        Mechanic::DamageAllOpponentPokemon { damage: 10 },
    );
    map.insert(
        "This attack does 20 damage to each of your opponent's Pokémon.",
        Mechanic::DamageAllOpponentPokemon { damage: 20 },
    );
    map.insert(
        "This attack does 30 damage for each [W] Energy attached to this Pokémon.",
        Mechanic::DamagePerSpecificEnergy {
            energy_type: EnergyType::Water,
            damage_per_energy: 30,
        },
    );
    map.insert(
        "This attack does 40 damage to each of your opponent's Pokémon.",
        Mechanic::DamageAllOpponentPokemon { damage: 40 },
    );
    map.insert(
        "This attack does 10 more damage for each [W] Energy attached to this Pokémon.",
        Mechanic::ExtraDamagePerSpecificEnergy {
            energy_type: EnergyType::Water,
            damage_per_energy: 10,
        },
    );
    map.insert(
        "This attack does 100 damage to 1 of your opponent's Pokémon that have damage on them.",
        Mechanic::DirectDamageIfDamaged { damage: 100 },
    );
    map.insert(
        "This attack does 20 damage for each Benched Pokémon (both yours and your opponent's).",
        Mechanic::BenchCountDamage {
            include_fixed_damage: false,
            damage_per: 20,
            energy_type: None,
            bench_side: BenchSide::BothBenches,
        },
    );
    map.insert(
        "This attack does 20 damage for each Energy attached to all of your opponent's Pokémon.",
        Mechanic::DamagePerEnergyAll {
            include_fixed_damage: false,
            opponent: true,
            damage_per_energy: 20,
        },
    );
    map.insert(
        "This attack does 20 more damage for each Energy attached to all of your opponent's Pokémon.",
        Mechanic::DamagePerEnergyAll {
            include_fixed_damage: true,
            opponent: true,
            damage_per_energy: 20,
        },
    );
    map.insert(
        "This attack does 20 damage for each of your Benched Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: false,
            damage_per: 20,
            energy_type: None,
            bench_side: BenchSide::YourBench,
        },
    );
    map.insert(
        "This attack does 20 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::DirectDamage {
            damage: 20,
            bench_only: true,
        },
    );
    map.insert(
        "This attack does 20 damage to 1 of your opponent's Pokémon for each Energy attached to that Pokémon.",
        Mechanic::DamageToAnyOpponentPerTargetEnergy { damage_per_energy: 20 },
    );
    map.insert(
        "This attack does 20 damage to 1 of your opponent's Pokémon.",
        Mechanic::DirectDamage {
            damage: 20,
            bench_only: false,
        },
    );
    // Archeops - Wild Spin
    map.insert(
        "This attack does 20 damage to each of your opponent's Pokémon. During your next turn, this Pokémon's Wild Spin attack does +20 damage to each of your opponent's Pokémon.",
        Mechanic::DamageAllOpponentPokemonEscalating {
            attack_name: "Wild Spin".to_string(),
            damage: 20,
            increment: 20,
        },
    );
    map.insert(
        "This attack does 20 more damage for each type of Energy attached to this Pokémon.",
        Mechanic::ExtraDamagePerEnergyType {
            damage_per_type: 20,
        },
    );
    map.insert(
        "This attack does 20 more damage for each Energy attached to this Pokémon.",
        Mechanic::ExtraDamagePerEnergy {
            include_fixed_damage: true,
            opponent: false,
            damage_per_energy: 20,
        },
    );
    map.insert(
        "This attack does 20 damage for each Energy attached to your opponent's Active Pokémon.",
        Mechanic::ExtraDamagePerEnergy {
            include_fixed_damage: false,
            opponent: true,
            damage_per_energy: 20,
        },
    );
    map.insert("This attack does 20 more damage for each Energy attached to your opponent's Active Pokémon.",
        Mechanic::ExtraDamagePerEnergy {
            include_fixed_damage: true,
            opponent: true,
            damage_per_energy: 20,
        },
    );
    map.insert(
        "This attack does 20 more damage for each [L] Energy attached to this Pokémon.",
        Mechanic::ExtraDamagePerSpecificEnergy {
            energy_type: EnergyType::Lightning,
            damage_per_energy: 20,
        },
    );
    map.insert(
        "This attack does 20 more damage for each [M] Energy attached to this Pokémon.",
        Mechanic::ExtraDamagePerSpecificEnergy {
            energy_type: EnergyType::Metal,
            damage_per_energy: 20,
        },
    );
    // Leafeon - Leaf Blast
    map.insert(
        "This attack does 20 more damage for each [G] Energy attached to this Pokémon.",
        Mechanic::ExtraDamagePerSpecificEnergy {
            energy_type: EnergyType::Grass,
            damage_per_energy: 20,
        },
    );
    map.insert(
        "This attack does 20 more damage for each [P] Energy attached to all of your Pokémon.",
        Mechanic::ExtraDamagePerSpecificEnergyAllYours {
            energy_type: EnergyType::Psychic,
            damage_per_energy: 20,
        },
    );
    map.insert(
        "This attack does 20 more damage for each of your Benched Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: true,
            damage_per: 20,
            energy_type: None,
            bench_side: BenchSide::YourBench,
        },
    );
    map.insert(
        "This attack does 20 more damage for each of your opponent's Benched Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: true,
            damage_per: 20,
            energy_type: None,
            bench_side: BenchSide::OpponentBench,
        },
    );
    map.insert(
        "This attack does 30 more damage for each of your opponent's Benched Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: true,
            damage_per: 30,
            energy_type: None,
            bench_side: BenchSide::OpponentBench,
        },
    );
    map.insert(
        "This attack does 30 damage for each of your Benched Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: false,
            damage_per: 30,
            energy_type: None,
            bench_side: BenchSide::YourBench,
        },
    );
    map.insert(
        "This attack does 30 damage for each of your Benched [L] Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: false,
            damage_per: 30,
            energy_type: Some(EnergyType::Lightning),
            bench_side: BenchSide::YourBench,
        },
    );
    map.insert(
        "This attack does 30 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::DirectDamage {
            damage: 30,
            bench_only: true,
        },
    );
    map.insert(
        "This attack does 30 damage to 1 of your opponent's Pokémon.",
        Mechanic::DirectDamage {
            damage: 30,
            bench_only: false,
        },
    );
    map.insert(
        "This attack does 30 more damage for each Energy attached to your opponent's Active Pokémon.",
        Mechanic::ExtraDamagePerEnergy {
            include_fixed_damage: true,
            opponent: true,
            damage_per_energy: 30,
        },
    );
    map.insert(
        "This attack does 30 more damage for each Energy in your opponent's Active Pokémon's Retreat Cost.",
        Mechanic::ExtraDamagePerRetreatCost {
            damage_per_energy: 30,
        },
    );
    map.insert(
        "This attack does 30 more damage for each Evolution Pokémon on your Bench.",
        Mechanic::EvolutionBenchCountDamage {
            include_fixed_damage: true,
            damage_per: 30,
        },
    );
    map.insert(
        "This attack does 30 more damage for each of your Benched Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: true,
            damage_per: 30,
            energy_type: None,
            bench_side: BenchSide::YourBench,
        },
    );
    map.insert(
        "This attack does 40 damage for each time your Pokémon used Sweets Relay during this game.",
        Mechanic::DamagePerAttackUsedThisGame {
            attack_name: "Sweets Relay".to_string(),
            damage_per_use: 40,
        },
    );
    map.insert(
        "This attack does 20 damage for each card in your hand.",
        Mechanic::DamagePerOwnHandCard {
            damage_per_card: 20,
        },
    );
    map.insert(
        "This attack does 40 damage to 1 of your opponent's Pokémon.",
        Mechanic::DirectDamage {
            damage: 40,
            bench_only: false,
        },
    );
    // Tangrowth - Grass Knot
    map.insert(
        "This attack does 40 more damage for each Energy in your opponent's Active Pokémon's Retreat Cost.",
        Mechanic::ExtraDamagePerRetreatCost {
            damage_per_energy: 40,
        },
    );
    // Wishiwashi ex - School Storm
    map.insert(
        "This attack does 40 more damage for each of your Benched Wishiwashi and Wishiwashi ex.",
        Mechanic::ExtraDamagePerPokemonWithNamesOnBench {
            pokemon_names: vec!["Wishiwashi".to_string(), "Wishiwashi ex".to_string()],
            damage_per: 40,
        },
    );
    map.insert(
        "This attack does 40 more damage for each of your opponent's Pokémon in play that has an Ability.",
        Mechanic::ExtraDamagePerOpponentPokemonWithAbility { damage_per: 40 },
    );
    map.insert(
        "This attack does 50 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::DirectDamage {
            damage: 50,
            bench_only: true,
        },
    );
    map.insert(
        "This attack also does 50 damage to 1 of your opponent's Benched Pokémon that has damage on it.",
        Mechanic::AlsoChoiceBenchDamageIfDamaged {
            opponent: true,
            damage: 50,
        },
    );
    map.insert(
        "This attack does 50 damage to 1 of your opponent's Pokémon.",
        Mechanic::DirectDamage {
            damage: 50,
            bench_only: false,
        },
    );
    map.insert(
        "This attack does 50 more damage for each of your Benched Nidoking.",
        Mechanic::ExtraDamagePerPokemonWithNameOnBench {
            pokemon_name: "Nidoking".to_string(),
            damage_per: 50,
        },
    );
    map.insert(
        "This attack does 60 damage to 1 of your opponent's Pokémon.",
        Mechanic::DirectDamage {
            damage: 60,
            bench_only: false,
        },
    );
    map.insert(
        "This attack does 70 damage to 1 of your opponent's Pokémon.",
        Mechanic::DirectDamage {
            damage: 70,
            bench_only: false,
        },
    );
    map.insert("This attack does damage to your opponent's Active Pokémon equal to the damage this Pokémon has on it.", Mechanic::DamageEqualToSelfDamage);
    map.insert(
        "This attack does more damage equal to the damage this Pokémon has on it.",
        Mechanic::ExtraDamageEqualToSelfDamage,
    );
    map.insert(
        "This attack's damage isn't affected by Weakness.",
        Mechanic::DamageUnaffectedByWeakness,
    );
    map.insert(
        "This attack's damage isn't affected by any effects on your opponent's Active Pokémon.",
        Mechanic::DamageUnaffectedByOpponentActiveEffects,
    );
    // Miltank - Rolling Frenzy
    map.insert(
        "Until this Pokémon leaves the Active Spot, this Pokémon's Rolling Frenzy attack does +30 damage. This effect stacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Rolling Frenzy".to_string(),
                amount: 30,
            },
            duration: u8::MAX,
            coin_flip: false,
        },
    );
    // Mesprit - Supreme Blast
    map.insert(
        "You can use this attack only if you have Uxie and Azelf on your Bench. Discard all Energy from this Pokémon.",
        Mechanic::RequireBenchedNamesThenDiscardAllEnergy {
            required_bench_names: vec!["Uxie".to_string(), "Azelf".to_string()],
        },
    );
    // Gyarados - Wild Swing
    map.insert(
        "You may discard any number of your Benched [W] Pokémon. This attack does 40 more damage for each Benched Pokémon you discarded in this way.",
        Mechanic::OptionalDiscardBenchedTypeForExtraDamage {
            energy_type: EnergyType::Water,
            damage_per: 40,
        },
    );
    map.insert(
        "Your opponent can't use any Supporter cards from their hand during their next turn.",
        Mechanic::DamageAndTurnEffect {
            effect: TurnEffect::NoSupportCards,
            duration: 1,
        },
    );
    // Tsareena - Kick Down
    map.insert(
        "Your opponent reveals a random card from their hand and shuffles it into their deck.",
        Mechanic::ShuffleRandomOpponentHandCardIntoDeck,
    );
    // Mew - Psy Report / Noctowl - Silent Wing. `State` is fully observable in this engine, so
    // revealing a hand has no mechanical effect: the attack is just its damage.
    map.insert(
        "Your opponent reveals their hand.",
        Mechanic::RevealOpponentHand,
    );

    // ------------------------------------------------------------------------------------------
    // Attacks whose effect text is not present in the generated skeleton above.
    map.insert(
        "Look at a random card from your opponent's hand and shuffle it into their deck.",
        Mechanic::ShuffleRandomOpponentHandCardIntoDeck,
    );
    // ------------------------------------------------------------------------------------------
    map.insert(
        "Before doing damage, shuffle all Pokémon Tools from each of your opponent's Pokémon into their deck.",
        Mechanic::ShuffleOpponentToolsIntoDeckBeforeDamage,
    );
    map.insert(
        "Discard 2 [W] Energy from this Pokémon, and this attack does 60 damage to 2 of your opponent's Pokémon.",
        Mechanic::SelfDiscardEnergyAndDamageTwoOpponentPokemon {
            energies: vec![EnergyType::Water, EnergyType::Water],
            damage: 60,
        },
    );
    // Dragapult - Dragon Darts
    map.insert(
        "This attack does 60 damage to 2 of your opponent's Pokémon.",
        Mechanic::SelfDiscardEnergyAndDamageTwoOpponentPokemon {
            energies: vec![],
            damage: 60,
        },
    );
    map.insert(
        "Discard 3 [W] Energy from this Pokémon, and this attack does 50 damage to each of your opponent's Pokémon.",
        Mechanic::SelfDiscardEnergyAndDamageAllOpponentPokemon {
            energies: vec![EnergyType::Water, EnergyType::Water, EnergyType::Water],
            damage: 50,
        },
    );
    map.insert(
        "Discard all Energy from this Pokémon. Choose a spot from among your opponent's Active Spot and Bench. At the end of your opponent's next turn, Knock Out the Pokémon in the spot you chose.",
        Mechanic::SelfDiscardAllEnergyAndDelayedSpotKnockOut,
    );
    map.insert(
        "Discard all Energy from this Pokémon. At the end of your opponent's next turn, Knock Out the Defending Pokémon.",
        Mechanic::SelfDiscardAllEnergyAndDelayedKnockOut,
    );
    map.insert(
        "Discard the top card of your deck, and if that card is an Item, this attack does 20 more damage.",
        Mechanic::DiscardTopSelfDeckExtraDamageIfMatch {
            trainer_type: Some(TrainerType::Item),
            energy_type: None,
            extra_damage: 20,
        },
    );
    map.insert(
        "Flip 2 coins. If both of them are heads, discard your opponent's Active Pokémon.",
        Mechanic::AllHeadsDiscardOpponentActive { num_coins: 2 },
    );
    map.insert(
        "During your next turn, this Pokémon's Overacceleration attack does +70 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Overacceleration".to_string(),
                amount: 70,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your next turn, the Defending Pokémon takes +50 damage from attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::IncreasedVulnerability { amount: 50 },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, this Pokémon takes +50 damage from attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedVulnerability { amount: 50 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, attacks used by the Defending Pokémon cost 2 [C] more, and its Retreat Cost is 2 [C] more.",
        Mechanic::DamageAndMultipleCardEffects {
            opponent: true,
            effects: vec![
                CardEffect::IncreasedAttackCost { amount: 2 },
                CardEffect::IncreasedRetreatCost { amount: 2 },
            ],
            duration: 1,
        },
    );
    map.insert(
        "Your opponent reveals their hand. Choose a Supporter card you find there and discard it.",
        Mechanic::DarknessClaw,
    );
    // Purugly - Interrupt
    map.insert(
        "Your opponent reveals their hand. Choose a card you find there and shuffle it into your opponent's deck.",
        Mechanic::ChooseOpponentHandCardToShuffleIntoDeck,
    );
    map.insert(
        "Your opponent's Active Pokémon is now Asleep.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Asleep],
            target_opponent: true,
        },
    );
    map.insert(
        "Your opponent's Active Pokémon is now Burned.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Burned],
            target_opponent: true,
        },
    );
    map.insert(
        "Your opponent's Active Pokémon is now Confused.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Confused],
            target_opponent: true,
        },
    );
    // Salazzle - Heated Poison / Team Rocket's Houndoom - Toxfire Fang
    map.insert(
        "Your opponent's Active Pokémon is now Poisoned and Burned.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Poisoned, StatusCondition::Burned],
            target_opponent: true,
        },
    );
    // Mega Delphox ex - Mystic Flare
    map.insert(
        "Your opponent's Active Pokémon is now Burned and Confused.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Burned, StatusCondition::Confused],
            target_opponent: true,
        },
    );
    map.insert(
        "Your opponent's Active Pokémon is now Poisoned and Asleep.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Poisoned, StatusCondition::Asleep],
            target_opponent: true,
        },
    );
    map.insert(
        "Your opponent's Active Pokémon is now Poisoned.",
        Mechanic::InflictStatusConditions {
            conditions: vec![StatusCondition::Poisoned],
            target_opponent: true,
        },
    );
    map.insert(
        "Discard a random Energy from among the Energy attached to all Pokémon (both yours and your opponent's).",
        Mechanic::DiscardRandomGlobalEnergy { count: 1 },
    );
    // Toxicroak - Toxic
    map.insert(
        "Your opponent's Active Pokémon is now Poisoned. Do 20 damage to this Pokémon instead of the usual amount for this Special Condition.",
        Mechanic::InflictPoisonWithDamage { poison_damage: 20 },
    );
    map.insert(
        "If this Pokémon has at least 2 extra [W] Energy attached, this attack also does 50 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::ConditionalBenchDamage {
            required_extra_energy: vec![EnergyType::Water, EnergyType::Water],
            bench_damage: 50,
            num_bench_targets: 1,
            opponent: true,
        },
    );
    map.insert(
        "If this Pokémon has at least 3 extra [W] Energy attached, this attack also does 50 damage to 2 of your opponent's Benched Pokémon.",
        Mechanic::ConditionalBenchDamage {
            required_extra_energy: vec![EnergyType::Water, EnergyType::Water, EnergyType::Water],
            bench_damage: 50,
            num_bench_targets: 2,
            opponent: true,
        },
    );
    map.insert(
        "Flip 2 coins. This attack does 90 damage for each heads. Your opponent's Active Pokémon is now Confused.",
        Mechanic::ExtraDamageForEachHeadsWithStatus {
            include_fixed_damage: false,
            damage_per_head: 90,
            num_coins: 2,
            status: StatusCondition::Confused,
        },
    );
    map.insert(
        "During your opponent's next turn, this Pokémon takes -20 damage from attacks and has no Weakness.",
        Mechanic::DamageAndMultipleCardEffects {
            opponent: false,
            effects: vec![
                CardEffect::ReducedDamage { amount: 20 },
                CardEffect::NoWeakness,
            ],
            duration: 1,
        },
    );
    map.insert(
        "This attack's damage is reduced by the amount of damage this Pokémon has on it.",
        Mechanic::DamageReducedBySelfDamage,
    );
    map.insert(
        "This attack does 20 more damage for each Trainer card in your opponent's deck.",
        Mechanic::ExtraDamagePerTrainerInOpponentDeck {
            damage_per_trainer: 20,
        },
    );
    map.insert(
        "If Quick-Grow Extract is in your discard pile, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfCardInDiscard {
            card_name: "Quick-Grow Extract".to_string(),
            extra_damage: 30,
        },
    );
    map.insert(
        "During your opponent's next turn, if the Defending Pokémon tries to use an attack, your opponent flips a coin. If tails, that attack doesn't happen.",
        Mechanic::CoinFlipToBlockAttackNextTurn,
    );
    // NEW MECHANICS INTRODUCES IN B2
    map.insert(
        "1 other Pokémon (either yours or your opponent's) is chosen at random 1 time. Do 100 damage to the chosen Pokémon.",
        Mechanic::RandomSpreadDamage { times: 1, damage_per_hit: 100, include_own_bench: true },
    );
    map.insert(
        "Choose 1 of your Benched Pokémon's attacks, except any Pokémon ex, and use it as this attack. If this Pokémon doesn't have the necessary Energy to use that attack, this attack does nothing.",
        Mechanic::CopyAttack {
            source: CopyAttackSource::OwnBenchNonEx,
            require_attacker_energy_match: true,
            coin_flip: false,
        },
    );
    map.insert(
        "Discard 2 random Energy from among the Energy attached to all Pokémon (both yours and your opponent's).",
        Mechanic::DiscardRandomGlobalEnergy { count: 2 },
    );
    map.insert(
        "Discard 3 [R] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Fire, EnergyType::Fire, EnergyType::Fire],
        },
    );
    // The database text renders the cost as "Water2 [W]", i.e. 2 [W] Energy.
    map.insert(
        "Discard Water2 [W] Energy from this Pokémon. Your opponent's Active Pokémon is now Paralyzed.",
        Mechanic::SelfDiscardEnergyAndInflictStatus {
            energies: vec![EnergyType::Water, EnergyType::Water],
            conditions: vec![StatusCondition::Paralyzed],
        },
    );
    map.insert("Discard a Stadium in play.", Mechanic::DiscardStadiumInPlay);
    map.insert(
        "If your opponent has a Stadium in play, discard it.",
        Mechanic::DiscardOpponentStadiumInPlay,
    );
    map.insert(
        "During your next turn, attacks used by your Pokémon do +20 damage to your opponent's Active Pokémon.",
        Mechanic::DamageAndTurnEffect {
            effect: TurnEffect::IncreasedDamage { amount: 20 },
            duration: 1,
        },
    );
    map.insert(
        "During your opponent's next turn, if this Pokémon is damaged by an attack, do 80 damage to the Attacking Pokémon.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::Counterattack { amount: 80 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, if this Pokémon is in the Active Spot when your opponent's Active Pokémon retreats, this attack does 40 damage to the new Active Pokémon.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::DamageNewActiveOnOpponentRetreat { amount: 40 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, this Pokémon takes -80 damage from attacks from your opponent's Pokémon ex.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::ReducedDamageFromEx { amount: 80 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "Flip 2 coins. If both of them are heads, this attack does 20 more damage.",
        Mechanic::ExtraDamageIfBothHeads { extra_damage: 20 },
    );
    map.insert(
        "Flip 2 coins. This attack does 40 more damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: true,
            damage_per_head: 40,
            num_coins: 2,
        },
    );
    map.insert(
        "Flip 3 coins. For each heads, discard a random Energy from your opponent's Active Pokémon. If all of them are tails, this attack does nothing.",
        Mechanic::CoinFlipsDiscardEnergyFromOpponentActiveOrNothing { num_coins: 3 },
    );
    map.insert(
        "Flip 3 coins. This attack does 30 damage for each heads.",
        Mechanic::ExtraDamageForEachHeads {
            include_fixed_damage: false,
            damage_per_head: 30,
            num_coins: 3,
        },
    );
    map.insert(
        "Flip a coin for each Tandemaus and Maushold you have in play. This attack does 60 damage for each heads.",
        Mechanic::CoinFlipPerNamedPokemonInPlay {
            names: vec!["Tandemaus".to_string(), "Maushold".to_string()],
            damage_per_head: 60,
        },
    );
    map.insert(
        "Flip a coin. If heads, discard your opponent's Active Pokémon.",
        Mechanic::CoinFlipDiscardOpponentActive,
    );
    map.insert(
        "Flip a coin. If heads, during your opponent's next turn, this Pokémon takes -100 damage from attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::ReducedDamage { amount: 100 },
            duration: 1,
            coin_flip: true,
        },
    );
    map.insert("Flip a coin. If heads, look at a random card from your opponent's hand and shuffle it into their deck.", Mechanic::CoinFlipShuffleRandomOpponentHandCardIntoDeck);
    map.insert(
        "Flip a coin. If heads, take 2 [R] Energy from your Energy Zone and attach it to 1 of your Benched Pokémon.",
        Mechanic::CoinFlipChargeBench {
            energies: vec![EnergyType::Fire, EnergyType::Fire],
            target_benched_type: None,
        },
    );
    map.insert(
        "Flip a coin. If heads, this attack also does 40 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::CoinFlipAlsoChoiceBenchDamage { opponent: true, damage: 40 },
    );
    map.insert(
        "Flip a coin. If heads, this attack does 70 damage to your opponent's Active Pokémon. If tails, heal 30 damage from your opponent's Active Pokémon.",
        Mechanic::CoinFlipDamageOrHealOpponent { damage: 70, heal: 30 },
    );
    map.insert(
        "Flip a coin. If tails, this Pokémon also does 50 damage to itself.",
        Mechanic::CoinFlipSelfDamage { self_damage: 50 },
    );
    map.insert(
        "Heal 20 damage from 1 of your Pokémon.",
        Mechanic::HealOneYourPokemon { amount: 20 },
    );
    map.insert(
        "If Plusle is on your Bench, this attack also does 10 damage to each of your opponent's Benched Pokémon.",
        Mechanic::AlsoBenchDamageIfPokemonOnBench {
            pokemon_name: "Plusle".to_string(),
            bench_damage: 10,
        },
    );
    map.insert(
        "If the amount of Energy attached to both Active Pokémon is 5 or more, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfCombinedActiveEnergyAtLeast { threshold: 5, extra_damage: 60 },
    );
    map.insert(
        "If this Pokémon has any [P] Energy attached, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfSelfHasTypeEnergy {
            energy_type: EnergyType::Psychic,
            extra_damage: 50,
        },
    );
    map.insert(
        "If this Pokémon has more Energy attached than your opponent's Active Pokémon, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfMoreEnergyThanOpponent { extra_damage: 50 },
    );
    map.insert(
        "If this Pokémon moved from your Bench to the Active Spot this turn, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfMovedFromBench { extra_damage: 40 },
    );
    map.insert(
        "If you have 5 or more [P] Energy in play, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfTypeEnergyInPlay {
            energy_type: EnergyType::Psychic,
            minimum_count: 5,
            extra_damage: 60,
        },
    );
    map.insert(
        "If you have fewer Pokémon in play than your opponent, this attack does 80 more damage.",
        Mechanic::ExtraDamageIfFewerPokemonInPlay { extra_damage: 80 },
    );
    // Buzzwole - Ground Beat
    map.insert(
        "If your opponent has gotten exactly 1 points, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfOpponentPointsEqual {
            points: 1,
            extra_damage: 40,
        },
    );
    map.insert(
        "Put 3 random cards from among Tandemaus and Maushold from your deck onto your Bench.",
        Mechanic::SearchToBenchByNames {
            names: vec!["Tandemaus".to_string(), "Maushold".to_string()],
            count: 3,
        },
    );
    map.insert(
        "Put a random card that evolves from Spewpa from your deck into your hand.",
        Mechanic::SearchToHandByEvolvesFrom {
            name: "Spewpa".to_string(),
        },
    );
    map.insert(
        "Take 2 [P] Energy from your Energy Zone and attach it to 1 of your Benched [P] Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Psychic, EnergyType::Psychic],
            target_benched_type: Some(EnergyType::Psychic),
        },
    );
    map.insert(
        "Take 3 [P] Energy from your Energy Zone and attach it to your [P] Pokémon in any way you like.",
        Mechanic::ChargeYourTypeAnyWay {
            energy_type: EnergyType::Psychic,
            count: 3,
        },
    );
    map.insert(
        "This attack also does 30 damage to each of your opponent's Benched Pokémon that has damage on it.",
        Mechanic::AlsoBenchDamageIfDamaged {
            opponent: true,
            damage: 30,
        },
    );
    // Gigalith ex - Megaton Cannon
    map.insert(
        "This attack does 140 damage to 1 of your opponent's Pokémon. During your next turn, this Pokémon can't attack.",
        Mechanic::DirectDamageAndSelfCardEffect {
            damage: 140,
            bench_only: false,
            effect: CardEffect::CannotAttack,
            duration: 2,
        },
    );
    map.insert(
        "This attack does 20 more damage for each Supporter card in your discard pile.",
        Mechanic::ExtraDamagePerTrainerTypeInDiscard {
            trainer_type: TrainerType::Supporter,
            damage_per_card: 20,
        },
    );
    // Indeedee - Zen Shard
    map.insert(
        "This attack does 70 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::DirectDamage {
            damage: 70,
            bench_only: true,
        },
    );
    map.insert(
        "This attack is used twice in a row. The second attack does 40 damage.(If the first attack Knocks Out your opponent's Active Pokémon, the second attack is used after your opponent chooses a new Active Pokémon.)",
        Mechanic::MegaKangaskhanExDoublePunchingFamily,
    );
    // Ledian / Staryu / Starmie - Swift
    map.insert(
        "This attack's damage isn't affected by Weakness or by any effects on your opponent's Active Pokémon.",
        Mechanic::DamageUnaffectedByWeaknessAndOpponentActiveEffects,
    );
    map.insert(
        "Until this Pokémon leaves the Active Spot, this Pokémon's Heat-Up Crunch attack does +30 damage. This effect stacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Heat-Up Crunch".to_string(),
                amount: 30,
            },
            duration: u8::MAX,
            coin_flip: false,
        },
    );
    // Eldegoss - Float Up / Dunsparce - Bop 'n' Burrow
    map.insert(
        "You may shuffle this Pokémon and all attached cards into your deck.",
        Mechanic::MayShuffleSelfIntoDeck,
    );
    // Liepard - Snatch and Flee
    map.insert(
        "Your opponent reveals a random card from their hand and shuffles it into their deck. Shuffle this Pokémon into your deck.",
        Mechanic::ShuffleRandomOpponentHandCardIntoDeckAndSelfIntoDeck,
    );
    // Roserade - Poison Ring
    map.insert(
        "Your opponent's Active Pokémon is now Poisoned. During your opponent's next turn, that Pokémon can't retreat.",
        Mechanic::InflictStatusConditionsAndCardEffect {
            conditions: vec![StatusCondition::Poisoned],
            effect: CardEffect::NoRetreat,
            duration: 1,
        },
    );

    // New Mechanics from B2a
    map.insert(
        "1 of your opponent's Pokémon is chosen at random for each [M] Energy attached to this Pokémon. For each time a Pokémon was chosen, do 40 damage to it.",
        Mechanic::RandomDamageToOpponentPokemonPerSelfEnergy {
            energy_type: EnergyType::Metal,
            damage_per_hit: 40,
        },
    );
    map.insert(
        "Choose a spot from among your opponent's Active Spot and Bench. At the end of your opponent's next turn, do 70 damage to the Pokémon in the spot you chose.",
        Mechanic::DelayedSpotDamage { amount: 70 },
    );
    map.insert(
        "Discard 2 [F] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Fighting, EnergyType::Fighting],
        },
    );
    map.insert(
        "Discard all [W] Energy from this Pokémon. This attack does 130 damage to 1 of your opponent's Pokémon.",
        Mechanic::SelfDiscardAllTypeEnergyAndDamageAnyOpponentPokemon {
            energy_type: EnergyType::Water,
            damage: 130,
        },
    );
    map.insert(
        "During your next turn, this Pokémon can't use Gigaton Hammer.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::CannotUseAttack("Gigaton Hammer".to_string()),
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, attacks used by the Defending Pokémon cost 2 [C] more.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::IncreasedAttackCost { amount: 2 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert("Flip 3 coins. For each heads, discard a random Energy from your opponent's Active Pokémon.", Mechanic::CoinFlipsDiscardEnergyFromOpponentActive { num_coins: 3 });
    map.insert("Flip 2 coins. For each heads, discard a random Energy from your opponent's Active Pokémon.", Mechanic::CoinFlipsDiscardEnergyFromOpponentActive { num_coins: 2 });
    map.insert(
        "If this Pokémon's remaining HP is 60 or less, this attack does nothing.",
        Mechanic::NoDamageIfSelfHpAtMost { threshold: 60 },
    );
    map.insert(
        "If you have 4 or more [L] Energy in play, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfTypeEnergyInPlay {
            energy_type: EnergyType::Lightning,
            minimum_count: 4,
            extra_damage: 70,
        },
    );
    map.insert(
        "If you have no cards in your deck, this attack can be used for 1 [W] Energy.",
        Mechanic::AlternateAttackCost {
            condition: AttackCostCondition::EmptyDeck,
            cost: vec![EnergyType::Water],
        },
    );
    // Cyclizar - Driving Buddy
    map.insert(
        "If you played a Supporter card from your hand during this turn, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfSupportPlayedThisTurn { extra_damage: 60 },
    );
    // Grafaiai - Colorful Attack
    map.insert(
        "If your Pokémon in play have 3 or more different types of Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfDifferentEnergyTypesInPlay {
            minimum_types: 3,
            extra_damage: 60,
        },
    );
    // Scovillain - Red-Hot Headbutt
    map.insert(
        "If your opponent's Active Pokémon is a [G] or [M] Pokémon, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfDefenderTypeIn {
            energy_types: vec![EnergyType::Grass, EnergyType::Metal],
            extra_damage: 40,
        },
    );
    map.insert(
        "Take a [M] Energy from your Energy Zone and attach it to 1 of your Benched Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Metal],
            target_benched_type: None,
        },
    );
    // Palafin - Jet Punch
    map.insert(
        "This attack also does 50 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::AlsoChoiceBenchDamage {
            opponent: true,
            damage: 50,
        },
    );
    map.insert(
        "This attack does 20 more damage for each Pokémon in your discard pile.",
        Mechanic::ExtraDamagePerPokemonInDiscard {
            damage_per_pokemon: 20,
        },
    );
    map.insert(
        "This attack does 20 more damage for each [P] Pokémon in your discard pile.",
        Mechanic::ExtraDamagePerPokemonTypeInDiscard {
            energy_type: EnergyType::Psychic,
            damage_per_pokemon: 20,
        },
    );

    // Promo-B
    map.insert(
        "If this Pokémon has any [P] Energy attached, this attack does 40 more damage. This attack's damage isn't affected by any effects on your opponent's Active Pokémon.",
        Mechanic::ExtraDamageIfSelfHasTypeEnergy {
            energy_type: EnergyType::Psychic,
            extra_damage: 40,
        },
    );

    // B2b
    map.insert(
        "Discard a [W] and a [L] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Water, EnergyType::Lightning],
        },
    );
    map.insert(
        "During your opponent's next turn, they can't play any Trainer cards from their hand.",
        Mechanic::DamageAndTurnEffect {
            effect: TurnEffect::NoTrainerCards,
            duration: 1,
        },
    );
    map.insert(
        "Flip 3 coins. This attack also does 20 damage for each heads to each of your opponent's Benched Pokémon.",
        Mechanic::FlipCoinsBenchDamagePerHead { num_coins: 3, bench_damage_per_head: 20 },
    );
    map.insert(
        "If Electivire is on your Bench, this attack also does 20 damage to each of your opponent's Benched Pokémon.",
        Mechanic::AlsoBenchDamageIfPokemonOnBench {
            pokemon_name: "Electivire".to_string(),
            bench_damage: 20,
        },
    );
    map.insert(
        "If Magmortar is on your Bench, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfPokemonOnBench {
            pokemon_name: "Magmortar".to_string(),
            extra_damage: 70,
        },
    );
    map.insert(
        "If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, your opponent's Active Pokémon is now Paralyzed.",
        Mechanic::ExtraDamageIfKnockedOutLastTurn {
            energy_type: None,
            extra_damage: 0,
            status: Some(StatusCondition::Paralyzed),
        },
    );
    map.insert(
        "If this Pokémon's remaining HP is 110 or less, this attack does 80 more damage.",
        Mechanic::ExtraDamageIfSelfHpAtMost {
            threshold: 110,
            extra_damage: 80,
        },
    );
    // Grumpig - Swaying Dance
    map.insert(
        "If your opponent has exactly 2, 4, or 6 cards in their hand, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfOpponentHandSizeIn {
            sizes: vec![2, 4, 6],
            extra_damage: 40,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon has more remaining HP than this Pokémon, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfOpponentHpMoreThanSelf { extra_damage: 60 },
    );
    // Illumise - Mental Crush / Oricorio - Pester the Dizzy
    map.insert(
        "If your opponent's Active Pokémon is Confused, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfDefenderConfused { extra_damage: 40 },
    );
    map.insert(
        "Move 2 [D] Energy from this Pokémon to 1 of your Benched Pokémon.",
        Mechanic::MoveFixedEnergyTypeToBench {
            energy_type: EnergyType::Darkness,
            amount: 2,
        },
    );
    map.insert(
        "Take a [W] Energy from your Energy Zone and attach it to 1 of your Benched [W] Pokémon.",
        Mechanic::ChargeBench {
            energies: vec![EnergyType::Water],
            target_benched_type: Some(EnergyType::Water),
        },
    );
    map.insert(
        "Take a [W] and a [L] Energy from your Energy Zone and attach them to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Water, EnergyType::Lightning],
        },
    );
    // Forretress - Enormous Explosion
    map.insert(
        "This Pokémon also does 100 damage to itself and 50 damage to all Benched Pokémon (both yours and your opponent's).",
        Mechanic::SelfDamageAndAllBenchDamage {
            self_damage: 100,
            bench_damage: 50,
        },
    );
    map.insert(
        "This attack does 20 more damage for each Benched Pokémon (both yours and your opponent's).",
        Mechanic::BenchCountDamage {
            include_fixed_damage: true,
            damage_per: 20,
            energy_type: None,
            bench_side: BenchSide::BothBenches,
        },
    );
    map.insert(
        "This attack does 30 more damage for each point you have gotten.",
        Mechanic::ExtraDamagePerOwnPoint {
            damage_per_point: 30,
        },
    );
    map.insert(
        "This attack does 50 more damage for each point your opponent has gotten.",
        Mechanic::ExtraDamagePerOpponentPoint {
            damage_per_point: 50,
        },
    );

    // B3 Mechanics
    // Mew - Miraculous Memory
    map.insert(
        "1 attack from among the Pokémon in your opponent's hand and deck is chosen at random, and you use the chosen attack as this attack.",
        Mechanic::CopyAttack {
            source: CopyAttackSource::OpponentHandAndDeckRandom,
            require_attacker_energy_match: false,
            coin_flip: false,
        },
    );
    map.insert(
        "1 of your opponent's Pokémon is chosen at random. Do 160 damage to it.",
        Mechanic::RandomSpreadDamage {
            times: 1,
            damage_per_hit: 160,
            include_own_bench: false,
        },
    );
    map.insert(
        "Discard 2 random Energy from among the Energy attached to all of your Pokémon.",
        Mechanic::DiscardRandomEnergyFromAllYourPokemon { count: 2 },
    );
    map.insert(
        "Discard Grass[G] Energy from this Pokémon. Your opponent's Active Pokémon is now Poisoned.",
        Mechanic::SelfDiscardEnergyAndInflictStatus {
            energies: vec![EnergyType::Grass],
            conditions: vec![StatusCondition::Poisoned],
        },
    );
    map.insert(
        "Discard a [D] Energy from this Pokémon.",
        Mechanic::SelfDiscardEnergy {
            energies: vec![EnergyType::Darkness],
        },
    );
    map.insert(
        "Discard a [R] Energy from your opponent's Active Pokémon.",
        Mechanic::DiscardOpponentActiveEnergyOfType {
            energy_type: EnergyType::Fire,
        },
    );
    map.insert(
        "Discard a [W] Energy from this Pokémon, and this attack also does 30 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::SelfDiscardEnergyAndChoiceBenchDamage {
            energies: vec![EnergyType::Water],
            opponent: true,
            bench_damage: 30,
        },
    );
    map.insert(
        "Discard a [W] Energy from this Pokémon, and this attack also does 40 damage to 1 of your opponent's Benched Pokémon.",
        Mechanic::SelfDiscardEnergyAndChoiceBenchDamage {
            energies: vec![EnergyType::Water],
            opponent: true,
            bench_damage: 40,
        },
    );
    map.insert(
        "Discard the top card of your deck.",
        Mechanic::DiscardTopSelfDeck { count: 1 },
    );
    // Meloetta's Inspiring Dance, the [F]-only analogue of Oricorio's Inspiring Dance above.
    map.insert(
        "During your next turn, attacks used by your [F] Pokémon do +30 damage to your opponent's Active Pokémon.",
        Mechanic::DamageAndTurnEffect {
            effect: TurnEffect::IncreasedDamageForType {
                amount: 30,
                energy_type: EnergyType::Fighting,
            },
            duration: 1,
        },
    );
    map.insert(
        "During your next turn, this Pokémon's Psych Up attack does +30 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Psych Up".to_string(),
                amount: 30,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    map.insert(
        "During your opponent's next turn, they can't play any Pokémon from their hand to evolve their Pokémon.",
        Mechanic::PreventOpponentEvolutionNextTurn,
    );
    map.insert(
        "During your opponent's next turn, this Pokémon takes +20 damage from attacks.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedVulnerability { amount: 20 },
            duration: 1,
            coin_flip: false,
        },
    );
    map.insert(
        "Flip 3 coins. For each heads, discard a [R] Energy from this Pokémon. This attack does 30 more damage for each [R] Energy you discarded in this way.",
        Mechanic::DiscardSelfEnergyPerHeadsExtraDamage {
            num_coins: 3,
            energy_type: EnergyType::Fire,
            damage_per_discarded_energy: 30,
        },
    );
    map.insert(
        "Flip a coin for each [R] Energy attached to this Pokémon. This attack does 30 more damage for each heads.",
        Mechanic::CoinFlipPerSpecificEnergyType {
            energy_type: EnergyType::Fire,
            include_fixed_damage: true,
            damage_per_heads: 30,
        },
    );
    map.insert(
        "Flip a coin until you get tails. For each heads, discard the top card of your opponent's deck.",
        Mechanic::FlipUntilTailsDiscardOpponentDeck,
    );
    map.insert(
        "Flip a coin. If heads, take 2 [R] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::CoinFlipSelfChargeActive {
            energies: vec![EnergyType::Fire, EnergyType::Fire],
        },
    );
    map.insert(
        "Flip a coin. If tails, this Pokémon also does 60 damage to itself.",
        Mechanic::CoinFlipSelfDamage { self_damage: 60 },
    );
    map.insert(
        "Heal 10 damage from each of your Pokémon.",
        Mechanic::HealAllYourPokemon {
            amount: 10,
            energy_type: None,
        },
    );
    map.insert(
        "Heal 10 damage from each of your Benched Pokémon.",
        Mechanic::HealAllBenchedPokemon {
            amount: 10,
            only_basic: false,
        },
    );
    map.insert(
        "Heal 20 damage from each of your [P] Pokémon.",
        Mechanic::HealAllYourPokemon {
            amount: 20,
            energy_type: Some(EnergyType::Psychic),
        },
    );
    map.insert(
        "Heal 30 damage from 1 of your Benched Pokémon.",
        Mechanic::HealOneYourBenchedPokemon { amount: 30 },
    );
    map.insert(
        "Heal 30 damage from 1 of your Pokémon.",
        Mechanic::HealOneYourPokemon { amount: 30 },
    );
    map.insert(
        "Flip a coin. If heads, heal 60 damage from this Pokémon.",
        Mechanic::CoinFlipSelfHeal { amount: 60 },
    );
    map.insert(
        "Heal 30 damage from each of your Pokémon.",
        Mechanic::HealAllYourPokemon {
            amount: 30,
            energy_type: None,
        },
    );
    map.insert(
        "If Durant is on your Bench, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfPokemonOnBench {
            pokemon_name: "Durant".to_string(),
            extra_damage: 30,
        },
    );
    map.insert(
        "If a Stadium is in play, heal 20 damage from this Pokémon.",
        Mechanic::SelfHealIfStadiumInPlay { amount: 20 },
    );
    map.insert(
        "If a Stadium is in play, this attack does 20 more damage.",
        Mechanic::ExtraDamageIfStadiumInPlay { extra_damage: 20 },
    );
    map.insert(
        "If a Stadium is in play, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfStadiumInPlay { extra_damage: 40 },
    );
    map.insert(
        "If a Stadium is in play, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfStadiumInPlay { extra_damage: 70 },
    );
    map.insert(
        "If a Stadium is in play, your opponent's Active Pokémon is now Asleep.",
        Mechanic::InflictStatusIfStadiumInPlay {
            status: StatusCondition::Asleep,
        },
    );
    map.insert(
        "If a Stadium is in play, your opponent's Active Pokémon is now Burned.",
        Mechanic::InflictStatusIfStadiumInPlay {
            status: StatusCondition::Burned,
        },
    );
    map.insert(
        "If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 60 more damage, and your opponent's Active Pokémon is now Paralyzed.",
        Mechanic::ExtraDamageIfKnockedOutLastTurn {
            energy_type: None,
            extra_damage: 60,
            status: Some(StatusCondition::Paralyzed),
        },
    );
    map.insert("If any of your [D] Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does 80 more damage.", Mechanic::ExtraDamageIfKnockedOutLastTurn { energy_type: Some(EnergyType::Darkness), extra_damage: 80, status: None });
    map.insert(
        "If this Pokémon evolved from Poliwhirl during this turn, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfEvolvedFromThisTurn {
            pokemon_name: "Poliwhirl".to_string(),
            extra_damage: 50,
        },
    );
    map.insert(
        "If this Pokémon has any [F] Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfSelfHasTypeEnergy {
            energy_type: EnergyType::Fighting,
            extra_damage: 60,
        },
    );
    map.insert(
        "If this Pokémon has at least 1 extra [F] Energy attached, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Fighting],
            extra_damage: 50,
        },
    );
    map.insert(
        "If this Pokémon has no damage on it, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfUndamaged { extra_damage: 30 },
    );
    map.insert(
        "If you have any Stage 2 Pokémon on your Bench, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfStage2OnBench { extra_damage: 50 },
    );
    // Bronzong - Psychic Resonance
    map.insert(
        "If your opponent has any [P] Pokémon in play, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfOpponentHasTypeInPlay {
            energy_type: EnergyType::Psychic,
            extra_damage: 50,
        },
    );
    map.insert(
        "If your opponent's Active Pokémon is Asleep, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfDefenderAsleep { extra_damage: 60 },
    );
    map.insert(
        "If your opponent's Active Pokémon is Confused, this attack does 70 more damage.",
        Mechanic::ExtraDamageIfDefenderConfused { extra_damage: 70 },
    );
    // Regice - Reflect Energy
    map.insert(
        "Move 2 random Energy from this Pokémon to 1 of your Benched Pokémon.",
        Mechanic::MoveEnergyToOneBenched { amount: Some(2) },
    );
    map.insert(
        "Reveal all of your Pokémon in play and in your hand that have the Puppy Pile attack, and this attack does 20 damage for each Pokémon you revealed in this way.",
        Mechanic::DamagePerOwnPokemonWithAttackName {
            attack_name: "Puppy Pile".to_string(),
            damage_per: 20,
        },
    );
    // Budew - Prickly Powder. Leaving the Active Spot clears a Pokémon's effects, so a very long
    // duration expresses "until the Defending Pokémon leaves the Active Spot".
    map.insert(
        "The Defending Pokémon loses all Abilities. This effect lasts until the Defending Pokémon leaves the Active Spot.",
        Mechanic::DamageAndCardEffect {
            opponent: true,
            effect: CardEffect::AbilitiesDisabled,
            duration: u8::MAX,
            coin_flip: false,
        },
    );
    map.insert(
        "This attack does 30 damage for each of your Benched [D] Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: false,
            damage_per: 30,
            energy_type: Some(EnergyType::Darkness),
            bench_side: BenchSide::YourBench,
        },
    );
    // Mandibuzz - Blindside
    map.insert(
        "This attack does 60 damage to 1 of your opponent's Pokémon that have damage on them.",
        Mechanic::DirectDamageIfDamaged { damage: 60 },
    );

    // B3a Mechanics
    map.insert(
        "Flip 3 coins. If 1 of them is heads, this attack does 20 more damage. If 2 of them are heads, this attack does 50 more damage. If all of them are heads, this attack does 120 more damage.",
        Mechanic::TieredCoinFlipDamage {
            num_coins: 3,
            extra_damage_by_heads: vec![0, 20, 50, 120],
        },
    );
    // Walking Wake - Sweeping Billow
    map.insert(
        "Discard an Energy from this Pokémon, and this attack also does 20 damage to each of your opponent's Benched Pokémon.",
        Mechanic::SelfDiscardRandomEnergyAndBenchDamage {
            count: 1,
            opponent: true,
            bench_damage: 20,
        },
    );
    // Gouging Fire - Scorching Interruption
    map.insert(
        "Discard 2 Energy from this Pokémon. During your opponent's next turn, this Pokémon takes -30 damage from attacks.",
        Mechanic::SelfDiscardRandomEnergyAndCardEffect {
            count: 2,
            effect: CardEffect::ReducedDamage { amount: 30 },
            duration: 1,
        },
    );
    // Raging Bolt - Baneful Boom
    map.insert(
        "Discard all Energy from this Pokémon. Knock Out your opponent's Active Pokémon.",
        Mechanic::SelfDiscardAllEnergyAndKnockOutOpponentActive,
    );

    // B4 Mechanics
    // Vespiquen ex - Chase Order
    map.insert(
        "You may discard 1 of your Benched Basic [G] Pokémon. If you do, this attack does 70 more damage.",
        Mechanic::OptionalDiscardBenchedBasicForExtraDamage {
            energy_type: EnergyType::Grass,
            extra_damage: 70,
        },
    );
    // Mega Rayquaza ex - Mega Burst
    map.insert(
        "Discard all [R] and [L] Energy from this Pokémon, and this attack does 50 damage for each Energy you discarded in this way.",
        Mechanic::SelfDiscardAllTypesEnergyDamagePerDiscarded {
            energy_types: vec![EnergyType::Fire, EnergyType::Lightning],
            damage_per_energy: 50,
        },
    );
    // Wailord ex - Wondrous Waves
    map.insert(
        "This Pokémon recovers from all Special Conditions.",
        Mechanic::SelfCureStatusConditions,
    );
    // Rotom ex - Junk Spark
    map.insert(
        "This attack does 10 more damage for each Item card in your discard pile.",
        Mechanic::ExtraDamagePerTrainerTypeInDiscard {
            trainer_type: TrainerType::Item,
            damage_per_card: 10,
        },
    );
    // Silcoon & Cascoon - Cocoon Collector
    map.insert(
        "Put 3 random cards from among Silcoon and Cascoon from your deck onto your Bench.",
        Mechanic::SearchToBenchByNames {
            names: vec!["Silcoon".to_string(), "Cascoon".to_string()],
            count: 3,
        },
    );
    // Mega Metagross ex - Gatling Slug
    map.insert(
        "This attack does 10 more damage for each [M] Energy attached to this Pokémon.",
        Mechanic::ExtraDamagePerSpecificEnergy {
            energy_type: EnergyType::Metal,
            damage_per_energy: 10,
        },
    );
    // ---------------------------------------------------------------------------------------
    // Coverage batch: attacks-d
    // ---------------------------------------------------------------------------------------
    // Galarian Obstagoon - Bass Control
    map.insert(
        "This attack does 80 damage to 1 of your opponent's Pokémon.",
        Mechanic::DirectDamage {
            damage: 80,
            bench_only: false,
        },
    );
    // Mewtwo - Psychic
    map.insert(
        "This attack does 40 more damage for each Energy attached to your opponent's Active Pokémon.",
        Mechanic::ExtraDamagePerEnergy {
            include_fixed_damage: true,
            opponent: true,
            damage_per_energy: 40,
        },
    );
    // Team Rocket's Arbok - Shadow Seeker
    map.insert(
        "This attack does 10 more damage for each Energy in your opponent's Active Pokémon's Retreat Cost.",
        Mechanic::ExtraDamagePerRetreatCost {
            damage_per_energy: 10,
        },
    );
    // Team Rocket's Persian - Dangerous Rogue
    map.insert(
        "This attack does 40 more damage for each of your opponent's Benched Pokémon.",
        Mechanic::BenchCountDamage {
            include_fixed_damage: true,
            damage_per: 40,
            energy_type: None,
            bench_side: BenchSide::OpponentBench,
        },
    );
    // Sableye - Jeweled Gift
    map.insert(
        "Take a random Energy from among [G], [R], [W], [L], [P], [F], [D], and [M] Energy from your Energy Zone and attach it to 1 of your Benched Pokémon.",
        Mechanic::AttachRandomBasicEnergyToBenched,
    );
    // Team Rocket's Magmar - Derisive Roasting
    map.insert(
        "This attack does 50 more damage for each Special Condition affecting your opponent's Active Pokémon.",
        Mechanic::ExtraDamagePerOpponentSpecialCondition { damage_per: 50 },
    );
    // Teal Mask Ogerpon - Ogre's Whip
    map.insert(
        "This attack does damage to your opponent's Active Pokémon equal to this Pokémon's remaining HP.",
        Mechanic::DamageEqualToSelfRemainingHp,
    );
    // Accelgor - Deck and Cover
    map.insert(
        "Your opponent's Active Pokémon is now Poisoned and Paralyzed. Shuffle this Pokémon and all attached cards into your deck.",
        Mechanic::InflictStatusConditionsAndShuffleSelfIntoDeck {
            conditions: vec![StatusCondition::Poisoned, StatusCondition::Paralyzed],
        },
    );
    // Mega Victreebel ex - Noxious Acid
    map.insert(
        "Your opponent's Active Pokémon is now Poisoned. Do 30 damage to this Pokémon instead of the usual amount for this Special Condition.",
        Mechanic::InflictPoisonWithDamage { poison_damage: 30 },
    );
    // Toxapex - Severe Poison
    map.insert(
        "Your opponent's Active Pokémon is now Poisoned. Do 40 damage to this Pokémon instead of the usual amount for this Special Condition.",
        Mechanic::InflictPoisonWithDamage { poison_damage: 40 },
    );
    // Kingambit - Overlord's Blade
    map.insert(
        "This attack does 40 more damage for each time your Pokémon have been Knocked Out during this game.",
        Mechanic::ExtraDamagePerOwnKnockoutThisGame { damage_per: 40 },
    );
    // Hisuian Basculegion - Soul Counter
    map.insert(
        "This attack does 50 more damage for each point your opponent got during their last turn.",
        Mechanic::ExtraDamagePerOpponentPointLastTurn { damage_per: 50 },
    );
    // Delcatty - Energy Blender
    map.insert(
        "You may move any amount of Energy from your Pokémon in play to your other Pokémon in any way you like.",
        Mechanic::MoveOwnEnergyAnyWay,
    );

    // ---------------------------------------------------------------------------------------
    // Coverage batch B
    // ---------------------------------------------------------------------------------------
    // Furfrou - Continuous Steps
    map.insert(
        "Flip a coin until you get tails. This attack does 30 damage for each heads.",
        Mechanic::FlipUntilTailsDamage {
            damage_per_heads: 30,
        },
    );
    // Illumise - Ire-Fly
    map.insert(
        "If Volbeat is in your discard pile, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfCardInDiscard {
            card_name: "Volbeat".to_string(),
            extra_damage: 60,
        },
    );
    // Weavile - Raid
    map.insert(
        "If this Pokémon evolved from Sneasel during this turn, this attack does 20 more damage.",
        Mechanic::ExtraDamageIfEvolvedFromThisTurn {
            pokemon_name: "Sneasel".to_string(),
            extra_damage: 20,
        },
    );
    // Archaludon - Raging Blade
    map.insert(
        "If this Pokémon has damage on it, this attack does 80 more damage.",
        Mechanic::ExtraDamageIfHurt {
            extra_damage: 80,
            opponent: false,
        },
    );
    // Mr. Mime - Synchro Dance
    map.insert(
        "If this Pokémon and your opponent's Active Pokémon have the same amount of Energy attached, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfSameEnergyCountAsOpponent { extra_damage: 40 },
    );
    // Enamorus - Smitten Strike
    map.insert(
        "If this Pokémon and your opponent's Active Pokémon have 1 or more of the same type of Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfSharedEnergyTypeWithOpponent { extra_damage: 60 },
    );
    // Kecleon - Samesies Slap
    map.insert(
        "If this Pokémon and your opponent's Active Pokémon have 1 or more of the same type of Energy attached, this attack does 30 more damage.",
        Mechanic::ExtraDamageIfSharedEnergyTypeWithOpponent { extra_damage: 30 },
    );
    // Team Rocket's Lapras - Ruthless Whirlpool
    map.insert(
        "If this Pokémon has more Energy attached than your opponent's Active Pokémon, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfMoreEnergyThanOpponent { extra_damage: 40 },
    );
    // Chimecho - Extrasensory
    map.insert(
        "If you have the same number of cards in your hand as your opponent, this attack does 40 more damage.",
        Mechanic::ExtraDamageIfSameHandSizeAsOpponent { extra_damage: 40 },
    );
    // Pheromosa - Prelude
    map.insert(
        "If you haven't gotten any points, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfNoPoints { extra_damage: 60 },
    );
    // Flutter Mane - Hexing Flight
    map.insert(
        "If this Pokémon didn't move from the Bench to the Active Spot this turn, this attack does nothing.",
        Mechanic::DamageOnlyIfMovedFromBench,
    );
    // Dudunsparce - Sudden Drilling
    map.insert(
        "If this Pokémon evolved from Dunsparce during this turn, discard 2 random Energy from your opponent's Active Pokémon.",
        Mechanic::DiscardOpponentEnergyIfEvolvedFromThisTurn {
            pokemon_name: "Dunsparce".to_string(),
            count: 2,
        },
    );
    // Quagsire - Amnesia
    map.insert(
        "1 of your opponent's Active Pokémon's attacks is chosen at random. During your opponent's next turn, that Pokémon can't use the chosen attack.",
        Mechanic::DisableRandomOpponentActiveAttack,
    );
    // Team Rocket's Slowpoke - Scavenge
    map.insert(
        "Put a random Item card from your discard pile into your hand.",
        Mechanic::RandomCardFromDiscardToHand {
            trainer_type: Some(TrainerType::Item),
            coin_flip: false,
        },
    );
    // Lechonk - Follow the Scent
    map.insert(
        "Flip a coin. If heads, put a random card from your discard pile into your hand.",
        Mechanic::RandomCardFromDiscardToHand {
            trainer_type: None,
            coin_flip: true,
        },
    );
    // Sandy Shocks - Pull In and Pound / Team Rocket's Hypno - Entrap
    map.insert(
        "Switch in 1 of your opponent's Benched Pokémon to the Active Spot. If you do, this attack does 50 damage to the new Active Pokémon.",
        Mechanic::SwitchOpponentBenchInAndDamage { damage: 50 },
    );
    // Braixen - Alluring Fireball
    map.insert(
        "Switch in 1 of your opponent's Benched Pokémon to the Active Spot. If you do, this attack does 40 damage to the new Active Pokémon.",
        Mechanic::SwitchOpponentBenchInAndDamage { damage: 40 },
    );
    // Espeon - Brainwave
    map.insert(
        "This attack does 20 more damage for each [P] Energy attached to this Pokémon.",
        Mechanic::ExtraDamagePerSpecificEnergy {
            energy_type: EnergyType::Psychic,
            damage_per_energy: 20,
        },
    );
    // Umbreon - Moonlit Raid
    map.insert(
        "If your opponent's Active Pokémon is a Basic Pokémon, this attack does 50 more damage.",
        Mechanic::ExtraDamageIfDefenderIsBasic { extra_damage: 50 },
    );
    // Pidgeot - Clean Hit
    map.insert(
        "If your opponent's Active Pokémon is an Evolution Pokémon, this attack does 80 more damage.",
        Mechanic::ExtraDamageIfDefenderIsEvolution { extra_damage: 80 },
    );
    // Whiscash - Power Press
    map.insert(
        "If this Pokémon has at least 3 extra [F] Energy attached, this attack does 60 more damage.",
        Mechanic::ExtraDamageIfExtraEnergy {
            required_extra_energy: vec![EnergyType::Fighting; 3],
            extra_damage: 60,
        },
    );
    // Porygon-Z - Overdrive Smash
    map.insert(
        "During your next turn, this Pokémon's Overdrive Smash attack does +50 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::IncreasedDamageForAttack {
                attack_name: "Overdrive Smash".to_string(),
                amount: 50,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    // Pupitar - Amass
    map.insert(
        "Take 2 [F] Energy from your Energy Zone and attach it to this Pokémon.",
        Mechanic::SelfChargeActive {
            energies: vec![EnergyType::Fighting, EnergyType::Fighting],
        },
    );
    // Electrode - Self-Destruct
    map.insert(
        "This Pokémon also does 90 damage to itself.",
        Mechanic::SelfDamage { amount: 90 },
    );
    // Eevee - Signs of Evolution
    map.insert(
        "Put a random card that evolves from Eevee from your deck into your hand.",
        Mechanic::SearchToHandByEvolvesFrom {
            name: "Eevee".to_string(),
        },
    );
    // Malamar - Pester the Dizzy
    map.insert(
        "If your opponent's Active Pokémon is Confused, this attack does 90 more damage.",
        Mechanic::ExtraDamageIfDefenderConfused { extra_damage: 90 },
    );
    // Pidgey - Find a Friend
    map.insert(
        "Put 1 random [C] Pokémon from your deck into your hand.",
        Mechanic::SearchToHandByEnergy {
            energy_type: EnergyType::Colorless,
        },
    );
    // Jigglypuff - Soothing Lullaby
    map.insert(
        "Your opponent's Active Pokémon is now Asleep. Your opponent flips 2 coins for this Special Condition, and if any of them are tails, that Pokémon is still Asleep.",
        Mechanic::InflictSleepWithCoins { num_coins: 2 },
    );
    // Deoxys - Psycho Boost
    map.insert(
        "During your next turn, this Pokémon's Psycho Boost does -50 damage.",
        Mechanic::DamageAndCardEffect {
            opponent: false,
            effect: CardEffect::ReducedDamageForAttack {
                attack_name: "Psycho Boost".to_string(),
                amount: 50,
            },
            duration: 2,
            coin_flip: false,
        },
    );
    // Lunala - Wings of the Moone
    map.insert(
        "Move all Energy from this Pokémon to your Benched Pokémon in any way you like.",
        Mechanic::MoveAllEnergyToBenchAnyWay,
    );
    map
});
