//! The hit back left by an attack is that attack's damage, so it is worked out like one.
//!
//! Mega Sableye ex's Cursed Jewel (and Spike Armor, Bristling Spikes, Needle Lariat, Shell Trap)
//! reads: "During your opponent's next turn, if this Pokémon is damaged by an attack, do X damage
//! to the Attacking Pokémon." Cursed Jewel and Spike Armor do 40, Bristling Spikes does 30.
//! Togekiss's Cheering Tailwind reads: "As long as this Pokémon is in play, attacks used by your
//! Basic Pokémon do +30 damage to your opponent's Active Pokémon."
//! The totals marked "recorded" were seen in game.

use deckgym::{
    actions::{Action, SimpleAction},
    card_ids::CardId,
    database::get_card_by_enum,
    effects::CardEffect,
    models::{EnergyType, PlayedCard},
    test_support::{attack_action, get_test_game_with_board},
};

/// `holder` uses its first attack, with `bench` behind it. Then `attacker` hits it with its own
/// first attack. Returns the damage `attacker` took back.
fn hit_back(
    holder: (CardId, Vec<EnergyType>),
    bench: &[CardId],
    attacker: PlayedCard,
    attacker_id: CardId,
) -> u32 {
    let (holder_id, energy) = holder;
    let mut holders_side = vec![PlayedCard::from_id(holder_id).with_energy(energy)];
    holders_side.extend(bench.iter().map(|id| PlayedCard::from_id(*id)));
    // The holder attacks a stand-in, so only the hit back damages `attacker`.
    let mut game = get_test_game_with_board(
        holders_side,
        vec![PlayedCard::from_id(CardId::A1211Snorlax)],
    );
    for action in [attack_action(holder_id, 0), SimpleAction::EndTurn] {
        game.apply_action(&Action {
            actor: 0,
            action,
            is_stack: false,
        });
    }
    let mut state = game.get_state_clone();
    let hp_before = attacker.get_remaining_hp();
    state.in_play_pokemon[1][0] = Some(attacker);
    game.set_state(state);
    game.apply_action(&Action {
        actor: 1,
        action: attack_action(attacker_id, 0),
        is_stack: false,
    });
    hp_before - game.get_state_clone().get_remaining_hp(1, 0)
}

fn mega_sableye() -> (CardId, Vec<EnergyType>) {
    (
        CardId::B3b041MegaSableyeEx,
        vec![EnergyType::Darkness, EnergyType::Darkness],
    )
}

fn snorlax() -> PlayedCard {
    PlayedCard::from_id(CardId::A1211Snorlax).with_energy(vec![EnergyType::Colorless; 3])
}

#[test]
fn test_hit_back_gets_the_bonuses_of_its_holders_side() {
    let togekiss = CardId::C2041Togekiss;
    for (bench, expected) in [
        (vec![], 40),
        (vec![togekiss], 70), // recorded
        (vec![togekiss, togekiss], 100),
    ] {
        assert_eq!(
            hit_back(mega_sableye(), &bench, snorlax(), CardId::A1211Snorlax),
            expected,
            "Cursed Jewel's 40 with {} Togekiss in play",
            bench.len()
        );
    }
}

#[test]
fn test_hit_back_bonus_follows_the_text_of_the_card_that_gives_it() {
    // Alolan Sandslash is a Stage 1: Cheering Tailwind is for Basic Pokémon only.
    let sandslash = (
        CardId::A3039AlolanSandslash,
        vec![EnergyType::Water, EnergyType::Water],
    );
    assert_eq!(
        hit_back(
            sandslash,
            &[CardId::C2041Togekiss],
            snorlax(),
            CardId::A1211Snorlax
        ),
        40
    );
    // Aegislash's Cursed Metal: "Attacks used by your [P] Pokémon and [M] Pokémon do +30 damage
    // to your opponent's Active Pokémon." Togedemaru is [M].
    let togedemaru = (
        CardId::A3b048Togedemaru,
        vec![EnergyType::Metal, EnergyType::Metal],
    );
    assert_eq!(
        hit_back(
            togedemaru,
            &[CardId::B1172Aegislash],
            snorlax(),
            CardId::A1211Snorlax
        ),
        30 + 30
    );
}

#[test]
fn test_hit_back_bonus_comes_with_weakness() {
    // Mewtwo is weak to [D], Mega Sableye ex's type. 40 + 30 + 20 = 90 was recorded.
    let mewtwo = PlayedCard::from_id(CardId::A1128Mewtwo).with_energy(vec![
        EnergyType::Psychic,
        EnergyType::Psychic,
        EnergyType::Colorless,
    ]);
    assert_eq!(
        hit_back(
            mega_sableye(),
            &[CardId::C2041Togekiss],
            mewtwo,
            CardId::A1128Mewtwo
        ),
        90
    );
}

#[test]
fn test_rocky_helmet_recoil_gets_no_bonus() {
    // Rocky Helmet's 20 is a Tool's damage, not an attack's.
    let mut game = get_test_game_with_board(
        vec![
            PlayedCard::from_id(CardId::B3b041MegaSableyeEx)
                .with_tool(get_card_by_enum(CardId::A2148RockyHelmet)),
            PlayedCard::from_id(CardId::C2041Togekiss),
        ],
        vec![snorlax()],
    );
    let hp_before = game.get_state_clone().get_remaining_hp(1, 0);
    game.apply_action(&Action {
        actor: 1,
        action: attack_action(CardId::A1211Snorlax, 0),
        is_stack: false,
    });
    assert_eq!(
        hp_before - game.get_state_clone().get_remaining_hp(1, 0),
        20
    );
}

#[test]
fn test_hit_back_is_cut_by_the_attacking_pokemons_heavy_helmet() {
    // Heavy Helmet: "... takes −20 damage from attacks from your opponent's Pokémon."
    let with_helmet = || snorlax().with_tool(get_card_by_enum(CardId::B1219HeavyHelmet));
    let togekiss = CardId::C2041Togekiss;
    assert_eq!(
        hit_back(
            mega_sableye(),
            &[togekiss, togekiss],
            with_helmet(),
            CardId::A1211Snorlax
        ),
        80, // recorded: 40 + 30 + 30 - 20
    );
    let togedemaru = (
        CardId::A3b048Togedemaru,
        vec![EnergyType::Metal, EnergyType::Metal],
    );
    assert_eq!(
        hit_back(togedemaru, &[], with_helmet(), CardId::A1211Snorlax),
        10, // recorded: 30 - 20
    );
}

#[test]
fn test_hit_back_is_cut_by_the_attacking_pokemons_eviolite() {
    // Eviolite: "The Basic Pokémon this card is attached to takes −20 damage from attacks from
    // your opponent's Pokémon."
    let mega_diancie = PlayedCard::from_id(CardId::B3b032MegaDiancieEx)
        .with_energy(vec![EnergyType::Psychic; 3])
        .with_tool(get_card_by_enum(CardId::C1123Eviolite));
    assert_eq!(
        hit_back(
            mega_sableye(),
            &[],
            mega_diancie,
            CardId::B3b032MegaDiancieEx
        ),
        20, // recorded: 40 - 20
    );
}

#[test]
fn test_hit_back_is_cut_by_the_attacking_pokemons_intimidating_fang() {
    // Intimidating Fang: "As long as this Pokémon is in the Active Spot, attacks used by your
    // opponent's Active Pokémon do −20 damage."
    let luxray = PlayedCard::from_id(CardId::A3a015Luxray).with_energy(vec![
        EnergyType::Lightning,
        EnergyType::Lightning,
        EnergyType::Colorless,
    ]);
    assert_eq!(
        hit_back(mega_sableye(), &[], luxray, CardId::A3a015Luxray),
        40 - 20
    );
}

#[test]
fn test_hit_back_of_a_pokemon_ex_is_prevented_by_safeguard() {
    // Safeguard: "Prevent all damage done to this Pokémon by attacks from your opponent's
    // Pokémon ex."
    let oricorio = || {
        PlayedCard::from_id(CardId::A3066Oricorio)
            .with_energy(vec![EnergyType::Lightning, EnergyType::Colorless])
    };
    assert_eq!(
        hit_back(mega_sableye(), &[], oricorio(), CardId::A3066Oricorio),
        0, // recorded
    );
    assert_eq!(
        hit_back(
            mega_sableye(),
            &[CardId::C2041Togekiss],
            oricorio(),
            CardId::A3066Oricorio
        ),
        0
    );
    // Togedemaru is not a Pokémon ex.
    let togedemaru = (
        CardId::A3b048Togedemaru,
        vec![EnergyType::Metal, EnergyType::Metal],
    );
    assert_eq!(
        hit_back(togedemaru, &[], oricorio(), CardId::A3066Oricorio),
        30
    );
}

#[test]
fn test_hit_back_is_prevented_by_stance() {
    // Stance works from the turn Samurott evolves: "... prevent all damage from—and effects of—
    // attacks from your opponent's Pokémon done to this Pokémon until the end of your opponent's
    // next turn."
    let mut samurott = PlayedCard::from_id(CardId::B4044Samurott)
        .with_energy(vec![EnergyType::Water, EnergyType::Water]);
    samurott.add_effect(CardEffect::PreventAllDamageAndEffects, 1);
    assert_eq!(
        hit_back(mega_sableye(), &[], samurott, CardId::B4044Samurott),
        0
    );
}
