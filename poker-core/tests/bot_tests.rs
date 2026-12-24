//! Ported from the web version's `tests/bot.test.ts`.

use poker_core::bot::{BotDecision, BotView, PokerBot};
use poker_core::cards::{parse_card, Card, Rng};
use poker_core::equity::{estimate_equity, preflop_tier, PreflopTier};

fn cards(cs: &[&str]) -> Vec<Card> {
    cs.iter().map(|c| parse_card(c).unwrap()).collect()
}

#[test]
fn pocket_aces_rate_far_above_a_weak_hand_preflop() {
    let mut rng = Rng::new(1);
    let (aces, _) = estimate_equity(&cards(&["As", "Ah"]), &[], 1, 0.0, &mut rng, 400);
    let mut rng = Rng::new(1);
    let (weak, _) = estimate_equity(&cards(&["7c", "2d"]), &[], 1, 0.0, &mut rng, 400);
    assert!(aces > 0.75, "aces equity {aces}");
    assert!(weak < 0.4, "weak equity {weak}");
    assert!(aces > weak);
}

#[test]
fn tightness_weighting_keeps_aces_on_top() {
    let mut rng = Rng::new(7);
    let (aces, _) = estimate_equity(&cards(&["As", "Ah"]), &[], 1, 0.3, &mut rng, 300);
    let mut rng = Rng::new(7);
    let (weak, _) = estimate_equity(&cards(&["7c", "2d"]), &[], 1, 0.3, &mut rng, 300);
    assert!(aces > weak);
    assert!(aces > 0.7, "aces equity {aces}");
}

#[test]
fn preflop_tiers_bucket_hands() {
    assert_eq!(preflop_tier(&cards(&["As", "Ah"])), PreflopTier::Strong);
    assert_eq!(preflop_tier(&cards(&["7c", "2d"])), PreflopTier::Weak);
    assert!(matches!(
        preflop_tier(&cards(&["Ts", "9s"])),
        PreflopTier::Strong | PreflopTier::Medium | PreflopTier::Weak
    ));
}

#[test]
fn made_flush_has_high_river_equity() {
    let mut rng = Rng::new(3);
    let (equity, _) = estimate_equity(
        &cards(&["Ah", "Kh"]),
        &cards(&["Qh", "Jh", "4h", "2c", "3d"]),
        1,
        0.0,
        &mut rng,
        300,
    );
    assert!(equity > 0.85, "flush equity {equity}");
}

#[test]
fn bot_returns_only_legal_shaped_decisions() {
    let mut bot = PokerBot::new(123, 200);
    let hole = cards(&["As", "Kd"]);
    let decision = bot.decide(&BotView {
        hole: [hole[0], hole[1]],
        board: vec![],
        pot: 30,
        stack: 990,
        committed_street: 10,
        to_call: 10,
        min_raise_to: 40,
        max_raise_to: 1000,
        can_fold: true,
        can_check: false,
        can_call: true,
        can_raise: true,
        is_button: true,
    });
    match decision {
        BotDecision::Fold | BotDecision::Call => {}
        BotDecision::RaiseTo(to) => {
            assert!((40..=1000).contains(&to), "raise to {to}");
        }
        BotDecision::Check => panic!("cannot check when facing a bet"),
    }
}
