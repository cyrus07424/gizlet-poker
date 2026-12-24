//! Tests for the display-equity helpers: equity against a random
//! hand (the live badge) and against a known hand (showdown /
//! runout badges). The known-hand cases are checked against exact
//! values wherever the remaining board can be enumerated.

use poker_core::cards::{parse_card, Card};
use poker_core::equity::{equity_vs_hand, equity_vs_random};

fn cards(cs: &[&str]) -> Vec<Card> {
    cs.iter().map(|c| parse_card(c).unwrap()).collect()
}

#[test]
fn vs_random_rates_aces_far_above_rag_preflop() {
    let aces = equity_vs_random(&cards(&["As", "Ah"]), &[], 4000);
    let rag = equity_vs_random(&cards(&["7c", "2d"]), &[], 4000);
    assert!(aces > 0.78, "aces vs random {aces}");
    assert!(rag < 0.42, "72o vs random {rag}");
    assert!(aces > rag);
}

#[test]
fn vs_random_is_deterministic_for_the_same_spot() {
    let hole = cards(&["Ks", "Qh"]);
    let board = cards(&["Js", "9d", "3c"]);
    let a = equity_vs_random(&hole, &board, 2000);
    let b = equity_vs_random(&hole, &board, 2000);
    assert_eq!(a, b, "same spot must give the same value");
    assert!((0.0..=1.0).contains(&a));
}

#[test]
fn vs_random_on_the_river_with_the_nuts_is_certain() {
    // Royal flush on the board's suit: no random hand can win or tie
    // unless it also plays the board; hero's hand is the nuts.
    let eq = equity_vs_random(
        &cards(&["As", "Ks"]),
        &cards(&["Qs", "Js", "Ts", "2c", "3d"]),
        2000,
    );
    assert!(eq > 0.99, "nut straight flush draw completed: {eq}");
}

#[test]
fn vs_hand_river_is_exact() {
    let board = cards(&["Qs", "Jd", "9c", "4h", "2s"]);
    // Hero has two pair (queens and jacks) over villain's pair of 2s
    // plus the board: hero wins outright.
    let win = equity_vs_hand(&cards(&["Qh", "Jc"]), &cards(&["2c", "3d"]), &board, 500);
    assert_eq!(win, 1.0);
    let loss = equity_vs_hand(&cards(&["2c", "3d"]), &cards(&["Qh", "Jc"]), &board, 500);
    assert_eq!(loss, 0.0);
    // Both play the board exactly the same way: a made straight on
    // the board with no better hand possible from either hole pair.
    let board2 = cards(&["Ts", "Jc", "Qd", "Kh", "As"]);
    let tie = equity_vs_hand(&cards(&["2c", "3d"]), &cards(&["4c", "5d"]), &board2, 500);
    assert_eq!(tie, 0.5);
}

#[test]
fn vs_hand_turn_matches_hand_counted_outs() {
    // Hero Ah Kh vs villain's pocket 2s on Qh Jh 4c 5d: hero wins
    // with any of the 9 remaining hearts (flush), any of the 3
    // non-heart tens (broadway), or any of the 6 non-heart aces and
    // kings (higher pair): 18 of the 44 remaining cards, no ties.
    let eq = equity_vs_hand(
        &cards(&["Ah", "Kh"]),
        &cards(&["2c", "2d"]),
        &cards(&["Qh", "Jh", "4c", "5d"]),
        500,
    );
    let expected = 18.0 / 44.0;
    assert!((eq - expected).abs() < 1e-9, "turn equity {eq} != {expected}");
    // And the villain's view is the exact complement.
    let other = equity_vs_hand(
        &cards(&["2c", "2d"]),
        &cards(&["Ah", "Kh"]),
        &cards(&["Qh", "Jh", "4c", "5d"]),
        500,
    );
    assert!((eq + other - 1.0).abs() < 1e-9);
}

#[test]
fn vs_hand_flop_enumeration_is_exact_and_symmetric() {
    // Flop: 990 runouts, enumerated exactly, so the two sides must
    // sum to exactly 1.
    let board = cards(&["Qs", "7h", "2c"]);
    let a = equity_vs_hand(&cards(&["As", "Kd"]), &cards(&["Qc", "Qd"]), &board, 500);
    let b = equity_vs_hand(&cards(&["Qc", "Qd"]), &cards(&["As", "Kd"]), &board, 500);
    assert!((a + b - 1.0).abs() < 1e-9, "flop equities {a} + {b}");
    assert!(b > a, "trips should lead over ace high: {b} vs {a}");
}

#[test]
fn vs_hand_preflop_monte_carlo_is_deterministic_and_sane() {
    let a = equity_vs_hand(&cards(&["As", "Ah"]), &cards(&["Kc", "Kd"]), &[], 4000);
    let b = equity_vs_hand(&cards(&["As", "Ah"]), &cards(&["Kc", "Kd"]), &[], 4000);
    assert_eq!(a, b, "same spot must give the same value");
    assert!(a > 0.72 && a < 0.92, "AA vs KK preflop {a}");
}
