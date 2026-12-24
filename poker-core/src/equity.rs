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

/// A stable hash of a set of cards, used to seed the Monte Carlo
/// samplers below: a given (hole, board) always yields the same
/// equity, so a displayed value never jitters between recomputes.
fn cards_seed(cards: &[Card]) -> u32 {
    let mut sorted: Vec<Card> = cards.to_vec();
    sorted.sort_unstable();
    let mut h: u32 = 0x811c_9dc5;
    for c in sorted {
        h ^= c as u32 + 1;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// Equity of `hole` against one uniformly random opposing hand
/// (standard equity-vs-random: the opponent's cards are sampled
/// uniformly, with no range weighting and no knowledge of any actual
/// hand). Deterministic for a given (hole, board).
pub fn equity_vs_random(hole: &[Card], board: &[Card], samples: usize) -> f64 {
    let mut seed_cards: Vec<Card> = hole.to_vec();
    seed_cards.extend_from_slice(board);
    let mut rng = Rng::new(cards_seed(&seed_cards));
    estimate_equity(hole, board, 1, 0.0, &mut rng, samples).0
}

/// Hero's share of the pot (1 = win, 0.5 = tie, 0 = loss) once the
/// board is complete.
fn showdown_share(hero: &[Card], villain: &[Card], board: &[Card]) -> f64 {
    let mut hero_cards: Vec<Card> = Vec::with_capacity(7);
    hero_cards.extend_from_slice(hero);
    hero_cards.extend_from_slice(board);
    let mut villain_cards: Vec<Card> = Vec::with_capacity(7);
    villain_cards.extend_from_slice(villain);
    villain_cards.extend_from_slice(board);
    match evaluate(&hero_cards).cmp(&evaluate(&villain_cards)) {
        std::cmp::Ordering::Greater => 1.0,
        std::cmp::Ordering::Equal => 0.5,
        std::cmp::Ordering::Less => 0.0,
    }
}

/// Binomial coefficient, exact for the small values used here.
fn n_choose_k(n: usize, k: usize) -> u64 {
    if k > n {
        return 0;
    }
    let k = k.min(n - k);
    let mut result: u64 = 1;
    for i in 0..k {
        result = result * (n - i) as u64 / (i + 1) as u64;
    }
    result
}

/// Above this many remaining-board combinations, `equity_vs_hand`
/// samples instead of enumerating. The flop (990) and turn (44)
/// cases stay exact.
const EXACT_ENUM_LIMIT: u64 = 4096;

/// Equity of `hero` against the known `villain` hand, over the
/// unknown remainder of the board. Exact enumeration when the
/// remaining combinations are few (always on the turn and river,
/// usually on the flop); otherwise a Monte Carlo sample seeded from
/// the cards, so repeated calls for the same spot agree exactly.
/// The villain's equity is `1.0 - equity_vs_hand(...)`.
pub fn equity_vs_hand(hero: &[Card], villain: &[Card], board: &[Card], samples: usize) -> f64 {
    let mut known = [false; 52];
    for &c in hero.iter().chain(villain.iter()).chain(board.iter()) {
        known[c as usize] = true;
    }
    let deck: Vec<Card> = (0..52).filter(|&c| !known[c as usize]).collect();
    let need = 5 - board.len();
    if need == 0 {
        return showdown_share(hero, villain, board);
    }
    if n_choose_k(deck.len(), need) <= EXACT_ENUM_LIMIT {
        // Enumerate every completion of the board exactly.
        let n = deck.len();
        let mut idx: Vec<usize> = (0..need).collect();
        let mut total = 0.0f64;
        let mut count = 0u64;
        'outer: loop {
            let mut full: Vec<Card> = Vec::with_capacity(5);
            full.extend_from_slice(board);
            for &i in &idx {
                full.push(deck[i]);
            }
            total += showdown_share(hero, villain, &full);
            count += 1;
            // Advance to the next combination of indices.
            let mut i = need;
            loop {
                if i == 0 {
                    break 'outer;
                }
                i -= 1;
                if idx[i] < n - need + i {
                    idx[i] += 1;
                    for j in (i + 1)..need {
                        idx[j] = idx[j - 1] + 1;
                    }
                    break;
                }
            }
        }
        return total / count as f64;
    }
    // Monte Carlo over the remaining board cards, seeded from all
    // the known cards so the result is stable for this exact spot.
    let mut seed_cards: Vec<Card> = Vec::with_capacity(hero.len() + villain.len() + board.len());
    seed_cards.extend_from_slice(hero);
    seed_cards.extend_from_slice(villain);
    seed_cards.extend_from_slice(board);
    let mut rng = Rng::new(cards_seed(&seed_cards));
    let mut deck = deck;
    let mut total = 0.0f64;
    for _ in 0..samples {
        for i in 0..need {
            let j = i + rng.below(deck.len() - i);
            deck.swap(i, j);
        }
        let mut full: Vec<Card> = Vec::with_capacity(5);
        full.extend_from_slice(board);
        full.extend_from_slice(&deck[..need]);
        total += showdown_share(hero, villain, &full);
    }
    total / samples.max(1) as f64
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
