//! Best-five hand evaluator for 5 to 7 cards, ported from the web
//! version's `src/server/evaluator.ts`.
//!
//! The score packs the category in the high bits and the tiebreak ranks
//! in nibbles below it, so a plain numeric comparison orders any two
//! hands correctly.

use crate::cards::{rank_value, validate_distinct, Card};

/// Comparable best-five score for 5 to 7 distinct cards.
pub fn evaluate(cards: &[Card]) -> u32 {
    assert!(
        (5..=7).contains(&cards.len()),
        "Expected 5 to 7 cards"
    );
    validate_distinct(cards).expect("cards must be distinct");
    let mut counts = [0u32; 15];
    let mut suits = [0u32; 4];
    let mut suit_masks = [0u32; 4];
    let mut mask: u32 = 0;
    for &card in cards {
        let rank = rank_value(card) as usize;
        counts[rank] += 1;
        let suit = (card / 13) as usize;
        suits[suit] += 1;
        suit_masks[suit] |= 1 << rank;
        mask |= 1 << rank;
    }
    let mut flush_mask = 0u32;
    for suit in 0..4 {
        if suits[suit] >= 5 {
            flush_mask = suit_masks[suit];
        }
    }
    let straight_flush = straight(flush_mask);
    if straight_flush > 0 {
        return score(8, &[straight_flush]);
    }

    let mut four = 0u32;
    let mut three = 0u32;
    for rank in (2..=14).rev() {
        if counts[rank as usize] == 4 && four == 0 {
            four = rank;
        }
        if counts[rank as usize] >= 3 && three == 0 {
            three = rank;
        }
    }
    if four > 0 {
        return score(7, &[four, highest(mask & !(1 << four))]);
    }
    if three > 0 {
        for rank in (2..=14).rev() {
            if rank != three && counts[rank as usize] >= 2 {
                return score(6, &[three, rank]);
            }
        }
    }
    if flush_mask != 0 {
        return pack_mask(5, flush_mask, 5);
    }
    let st = straight(mask);
    if st > 0 {
        return score(4, &[st]);
    }
    if three > 0 {
        return append(score(3, &[three]), mask & !(1 << three), 2, 1);
    }
    let mut high_pair = 0u32;
    let mut low_pair = 0u32;
    for rank in (2..=14).rev() {
        if counts[rank as usize] >= 2 {
            if high_pair == 0 {
                high_pair = rank;
            } else {
                low_pair = rank;
                break;
            }
        }
    }
    if low_pair > 0 {
        return score(
            2,
            &[
                high_pair,
                low_pair,
                highest(mask & !(1 << high_pair) & !(1 << low_pair)),
            ],
        );
    }
    if high_pair > 0 {
        return append(score(1, &[high_pair]), mask & !(1 << high_pair), 3, 1);
    }
    pack_mask(0, mask, 5)
}

/// The five cards (out of 5 to 7) that form the best hand, in input
/// order. Combinations are enumerated in index order and only a
/// strictly better score replaces the incumbent, so ties keep the
/// first combination found and the result is deterministic.
pub fn best_five_cards(cards: &[Card]) -> Vec<Card> {
    assert!(
        (5..=7).contains(&cards.len()),
        "Expected 5 to 7 cards"
    );
    validate_distinct(cards).expect("cards must be distinct");
    let mut best: Option<Vec<Card>> = None;
    let mut best_score: i64 = -1;
    let mut combo: Vec<Card> = Vec::with_capacity(5);
    fn visit(
        cards: &[Card],
        start: usize,
        combo: &mut Vec<Card>,
        best: &mut Option<Vec<Card>>,
        best_score: &mut i64,
    ) {
        if combo.len() == 5 {
            let value = evaluate(combo) as i64;
            if value > *best_score {
                *best_score = value;
                *best = Some(combo.clone());
            }
            return;
        }
        for i in start..=(cards.len() - (5 - combo.len())) {
            combo.push(cards[i]);
            visit(cards, i + 1, combo, best, best_score);
            combo.pop();
        }
    }
    visit(cards, 0, &mut combo, &mut best, &mut best_score);
    best.expect("Expected 5 to 7 cards")
}

/// Locale-independent category keys; the UI maps them to display names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    HighCard,
    OnePair,
    TwoPair,
    ThreeOfAKind,
    Straight,
    Flush,
    FullHouse,
    FourOfAKind,
    StraightFlush,
    RoyalFlush,
}

const CATEGORIES: [Category; 9] = [
    Category::HighCard,
    Category::OnePair,
    Category::TwoPair,
    Category::ThreeOfAKind,
    Category::Straight,
    Category::Flush,
    Category::FullHouse,
    Category::FourOfAKind,
    Category::StraightFlush,
];

/// Category of the best five cards out of the given 5-7 cards.
pub fn hand_category(cards: &[Card]) -> Category {
    let value = evaluate(cards);
    let category = value >> 20;
    if category == 8 {
        // Straight flush: the top tiebreak nibble is the straight's
        // high card; ace-high is the royal flush.
        let high = (value >> 16) & 0xf;
        return if high == 14 {
            Category::RoyalFlush
        } else {
            Category::StraightFlush
        };
    }
    CATEGORIES[category as usize]
}

/// Category of the hand a player can currently make from their hole
/// cards plus the board dealt so far. Once five or more cards are
/// available this is the best-five category; before the flop only the
/// hole cards count, so a pocket pair reads as one pair and anything
/// else as high card.
pub fn current_hand_category(hole: &[Card], board: &[Card]) -> Category {
    let mut cards: Vec<Card> = Vec::with_capacity(hole.len() + board.len());
    cards.extend_from_slice(hole);
    cards.extend_from_slice(board);
    if cards.len() >= 5 {
        return hand_category(&cards);
    }
    if hole.len() == 2 && hole[0] % 13 == hole[1] % 13 {
        return Category::OnePair;
    }
    Category::HighCard
}

/// English category name (as in the web version).
pub fn category_name_en(category: Category) -> &'static str {
    match category {
        Category::HighCard => "High card",
        Category::OnePair => "One pair",
        Category::TwoPair => "Two pair",
        Category::ThreeOfAKind => "Three of a kind",
        Category::Straight => "Straight",
        Category::Flush => "Flush",
        Category::FullHouse => "Full house",
        Category::FourOfAKind => "Four of a kind",
        Category::StraightFlush => "Straight flush",
        Category::RoyalFlush => "Royal flush",
    }
}

/// Japanese category name (as in the web version's Japanese UI).
pub fn category_name_ja(category: Category) -> &'static str {
    match category {
        Category::HighCard => "ハイカード",
        Category::OnePair => "ワンペア",
        Category::TwoPair => "ツーペア",
        Category::ThreeOfAKind => "スリーカード",
        Category::Straight => "ストレート",
        Category::Flush => "フラッシュ",
        Category::FullHouse => "フルハウス",
        Category::FourOfAKind => "フォーカード",
        Category::StraightFlush => "ストレートフラッシュ",
        Category::RoyalFlush => "ロイヤルフラッシュ",
    }
}

fn highest(mask: u32) -> u32 {
    31 - mask.leading_zeros()
}

fn straight(mask_in: u32) -> u32 {
    let mut mask = mask_in;
    if mask & (1 << 14) != 0 {
        mask |= 1 << 1; // the wheel: ace plays low
    }
    for high in (5..=14).rev() {
        if (mask & (31 << (high - 4))) == 31 << (high - 4) {
            return high;
        }
    }
    0
}

fn score(category: u32, ranks: &[u32]) -> u32 {
    let mut result = category << 20;
    for (i, &rank) in ranks.iter().enumerate() {
        result |= rank << (16 - i * 4);
    }
    result
}

fn pack_mask(category: u32, mask: u32, count: usize) -> u32 {
    append(category << 20, mask, count, 0)
}

fn append(base: u32, mask_in: u32, count: usize, offset: usize) -> u32 {
    let mut result = base;
    let mut mask = mask_in;
    for i in 0..count {
        let rank = highest(mask);
        result |= rank << (16 - (offset + i) * 4);
        mask &= !(1 << rank);
    }
    result
}
