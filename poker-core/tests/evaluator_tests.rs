//! Ported from the web version's `tests/evaluator.test.ts`.

use poker_core::cards::{format_card, parse_card};
use poker_core::evaluator::{
    best_five_cards, current_hand_category, evaluate, hand_category, Category,
};

fn ev(cards: &[&str]) -> u32 {
    evaluate(&cards.iter().map(|c| parse_card(c).unwrap()).collect::<Vec<_>>())
}

fn key(cards: &[&str]) -> Category {
    hand_category(&cards.iter().map(|c| parse_card(c).unwrap()).collect::<Vec<_>>())
}

#[test]
fn orders_categories_correctly() {
    let scores = [
        ev(&["As", "Ks", "Qs", "Js", "Ts"]),
        ev(&["9c", "9d", "9h", "9s", "2c"]),
        ev(&["9c", "9d", "9h", "2s", "2c"]),
        ev(&["Ah", "Jh", "8h", "5h", "2h"]),
        ev(&["9c", "8d", "7h", "6s", "5c"]),
        ev(&["9c", "9d", "9h", "Ks", "2c"]),
        ev(&["9c", "9d", "Kh", "Ks", "2c"]),
        ev(&["9c", "9d", "Ah", "Ks", "2c"]),
        ev(&["Ac", "Kd", "9h", "6s", "2c"]),
    ];
    for pair in scores.windows(2) {
        assert!(pair[0] > pair[1], "{:?}", scores);
    }
}

#[test]
fn wheel_is_the_lowest_straight() {
    let wheel = ev(&["Ac", "2d", "3h", "4s", "5c"]);
    let six_high = ev(&["2c", "3d", "4h", "5s", "6c"]);
    let pair = ev(&["Ac", "Ad", "Kh", "Qs", "Jc"]);
    assert!(wheel < six_high);
    assert!(wheel > pair);
}

#[test]
fn kickers_break_ties() {
    let ace_kicker = ev(&["Kc", "Kd", "Ah", "5s", "2c"]);
    let queen_kicker = ev(&["Kh", "Ks", "Qd", "5h", "2d"]);
    assert!(ace_kicker > queen_kicker);
}

#[test]
fn picks_the_best_five_out_of_seven() {
    let seven = ev(&["As", "Ks", "Qs", "Js", "Ts", "2c", "3d"]);
    let five = ev(&["As", "Ks", "Qs", "Js", "Ts"]);
    assert_eq!(seven, five);
    assert_eq!(
        key(&["As", "Ks", "Qs", "Js", "Ts", "2c", "3d"]),
        Category::RoyalFlush
    );
}

#[test]
fn identical_strength_hands_tie() {
    assert_eq!(
        ev(&["As", "Kd", "Qh", "Jc", "9s"]),
        ev(&["Ah", "Ks", "Qd", "Jh", "9c"])
    );
}

#[test]
fn classifies_every_category() {
    assert_eq!(key(&["As", "Ks", "Qs", "Js", "Ts"]), Category::RoyalFlush);
    assert_eq!(key(&["9s", "8s", "7s", "6s", "5s"]), Category::StraightFlush);
    // The wheel straight flush is not a royal flush.
    assert_eq!(key(&["As", "2s", "3s", "4s", "5s"]), Category::StraightFlush);
    assert_eq!(key(&["9c", "9d", "9h", "9s", "2c"]), Category::FourOfAKind);
    assert_eq!(key(&["9c", "9d", "9h", "2s", "2c"]), Category::FullHouse);
    assert_eq!(key(&["Ah", "Jh", "8h", "5h", "2h"]), Category::Flush);
    assert_eq!(key(&["9c", "8d", "7h", "6s", "5c"]), Category::Straight);
    assert_eq!(key(&["9c", "9d", "9h", "Ks", "2c"]), Category::ThreeOfAKind);
    assert_eq!(key(&["9c", "9d", "Kh", "Ks", "2c"]), Category::TwoPair);
    assert_eq!(key(&["9c", "9d", "Ah", "Ks", "2c"]), Category::OnePair);
    assert_eq!(key(&["Ac", "Kd", "9h", "6s", "2c"]), Category::HighCard);
    // Best five out of seven still classifies correctly.
    assert_eq!(
        key(&["9c", "9d", "Kh", "Ks", "2c", "3h", "4d"]),
        Category::TwoPair
    );
}

#[test]
fn best_five_cards_returns_the_making_cards() {
    let best = |cards: &[&str]| -> Vec<String> {
        let parsed: Vec<_> = cards.iter().map(|c| parse_card(c).unwrap()).collect();
        best_five_cards(&parsed)
            .iter()
            .map(|&c| format_card(c))
            .collect()
    };
    assert_eq!(
        best(&["9c", "Kd", "9d", "9h", "2s", "2c", "3h"]),
        ["9c", "9d", "9h", "2s", "2c"]
    );
    assert_eq!(
        best(&["Ah", "Kh", "9h", "5h", "3h", "2h", "Qd"]),
        ["Ah", "Kh", "9h", "5h", "3h"]
    );
    assert_eq!(
        best(&["Ac", "2d", "3h", "4s", "5c", "Kd", "Qh"]),
        ["Ac", "2d", "3h", "4s", "5c"]
    );
    assert_eq!(
        best(&["Kc", "Kd", "Qh", "Qs", "9c", "5d", "2h"]),
        ["Kc", "Kd", "Qh", "Qs", "9c"]
    );
    assert_eq!(
        best(&["9c", "9d", "9h", "9s", "Kc", "2d", "3h"]),
        ["9c", "9d", "9h", "9s", "Kc"]
    );
    assert_eq!(
        best(&["As", "Ks", "Qs", "Js", "Ts"]),
        ["As", "Ks", "Qs", "Js", "Ts"]
    );
}

#[test]
fn best_five_scores_the_same_as_the_full_seven() {
    let hands: &[&[&str]] = &[
        &["9c", "Kd", "9d", "9h", "2s", "2c", "3h"],
        &["Ah", "Kh", "9h", "5h", "3h", "2h", "Qd"],
        &["Ac", "2d", "3h", "4s", "5c", "Kd", "Qh"],
        &["Kc", "Kd", "Qh", "Qs", "9c", "5d", "2h"],
        &["7c", "8d", "9h", "Ts", "Jc", "Qd", "2h"],
    ];
    for hand in hands {
        let cards: Vec<_> = hand.iter().map(|c| parse_card(c).unwrap()).collect();
        let best = best_five_cards(&cards);
        assert_eq!(best.len(), 5);
        assert_eq!(evaluate(&best), evaluate(&cards));
    }
}

#[test]
fn current_hand_category_from_hole_plus_board_so_far() {
    let cur = |hole: &[&str], board: &[&str]| {
        let h: Vec<_> = hole.iter().map(|c| parse_card(c).unwrap()).collect();
        let b: Vec<_> = board.iter().map(|c| parse_card(c).unwrap()).collect();
        current_hand_category(&h, &b)
    };
    // Preflop: only the two hole cards count.
    assert_eq!(cur(&["As", "Ad"], &[]), Category::OnePair);
    assert_eq!(cur(&["As", "Kd"], &[]), Category::HighCard);
    // Flop onward: the best five out of everything available.
    assert_eq!(cur(&["As", "Kd"], &["Ah", "7c", "2d"]), Category::OnePair);
    assert_eq!(
        cur(&["As", "Kd"], &["Ah", "Ac", "2d"]),
        Category::ThreeOfAKind
    );
    assert_eq!(cur(&["9h", "2h"], &["7h", "6h", "Ah"]), Category::Flush);
    assert_eq!(
        cur(&["9c", "9d"], &["9h", "2s", "2c", "3h", "4d"]),
        Category::FullHouse
    );
}

#[test]
fn display_rank_shows_10_never_t() {
    use poker_core::cards::{display_rank, parse_card};
    assert_eq!(display_rank(parse_card("Ts").unwrap()), "10");
    assert_eq!(display_rank(parse_card("As").unwrap()), "A");
    assert_eq!(display_rank(parse_card("9s").unwrap()), "9");
}
