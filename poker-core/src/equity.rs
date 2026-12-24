//! Monte Carlo equity estimation, ported from the web version's
//! `src/server/bot.ts` (without the wall-clock deadline: the Rust
//! sampler is fast enough at the sample counts used here).

use crate::cards::{Card, Rng};
use crate::evaluator::evaluate;

/// Rough preflop strength of a two-card hand, 0..=1 (used both as a
/// hint and to weight sampled opponent ranges).
pub fn preflop_strength(first: Card, second: Card) -> f64 {
    let a = (first % 13) as f64 + 2.0;
    let b = (second % 13) as f64 + 2.0;
    let suited = if first / 13 == second / 13 { 0.08 } else { 0.0 };
    let raw = (a + b) / 32.0 + if a == b { 0.3 } else { 0.0 } + suited - (a - b).abs() / 60.0;
    raw.min(1.0)
}

/// Coarse preflop hand-strength bucket, used by the beginner hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreflopTier {
    Strong,
    Medium,
    Weak,
}

pub fn preflop_tier(hole: &[Card]) -> PreflopTier {
    if hole.len() != 2 {
        return PreflopTier::Weak;
    }
    let s = preflop_strength(hole[0], hole[1]);
    if s >= 0.65 {
        PreflopTier::Strong
    } else if s >= 0.45 {
        PreflopTier::Medium
    } else {
        PreflopTier::Weak
    }
}

/// Estimate equity by sampling the unknown cards.
///
/// With several opponents the hero must beat (or tie) every sampled
/// hand. Against a single opponent, sampled hands are weighted toward
/// stronger preflop holdings by `opp_tightness` (0 = no weighting; the
/// bot derives it from how tightly the opponent has played).
///
/// Returns the equity in [0, 1] and the number of samples completed.
pub fn estimate_equity(
    hole: &[Card],
    board: &[Card],
    num_opponents: usize,
    opp_tightness: f64,
    rng: &mut Rng,
    samples: usize,
) -> (f64, usize) {
    let mut known = [false; 52];
    for &c in hole.iter().chain(board.iter()) {
        known[c as usize] = true;
    }
    let mut deck: Vec<Card> = (0..52).filter(|&c| !known[c as usize]).collect();
    let draw_count = num_opponents * 2 + (5 - board.len());
    let mut wins = 0.0f64;
    let mut weight_sum = 0.0f64;
    let mut completed = 0usize;
    for _ in 0..samples {
        // Partial Fisher-Yates draw of the cards we need.
        for i in 0..draw_count {
            let j = i + rng.below(deck.len() - i);
            deck.swap(i, j);
        }
        let drawn = &deck[..draw_count];
        let mut full_board: Vec<Card> = Vec::with_capacity(5);
        full_board.extend_from_slice(board);
        full_board.extend_from_slice(&drawn[num_opponents * 2..]);
        let mut hero_cards: Vec<Card> = Vec::with_capacity(7);
        hero_cards.extend_from_slice(hole);
        hero_cards.extend_from_slice(&full_board);
        let hero_score = evaluate(&hero_cards);
        let mut best_opp: i64 = -1;
        let mut tied = 0usize;
        for o in 0..num_opponents {
            let opp_hole = &drawn[o * 2..o * 2 + 2];
            let mut opp_cards: Vec<Card> = Vec::with_capacity(7);
            opp_cards.extend_from_slice(opp_hole);
            opp_cards.extend_from_slice(&full_board);
            let opp_score = evaluate(&opp_cards) as i64;
            if opp_score > best_opp {
                best_opp = opp_score;
                tied = 1;
            } else if opp_score == best_opp {
                tied += 1;
            }
        }
        let mut weight = 1.0;
        if num_opponents == 1 && opp_tightness > 0.0 {
            let opp_hole = &drawn[0..2];
            weight = 1.0 + opp_tightness * (preflop_strength(opp_hole[0], opp_hole[1]) - 0.5) * 2.0;
        }
        let share = if (hero_score as i64) > best_opp {
            1.0
        } else if (hero_score as i64) == best_opp {
            1.0 / (tied + 1) as f64
        } else {
            0.0
        };
        wins += weight * share;
        weight_sum += weight;
        completed += 1;
    }
    let equity = if weight_sum == 0.0 { 0.5 } else { wins / weight_sum };
    (equity, completed)
}
