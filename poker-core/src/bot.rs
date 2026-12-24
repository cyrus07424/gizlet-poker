//! The AI opponent: Monte Carlo equity + pot-odds strategy, ported
//! from the web version's `src/server/bot.ts` and simplified for
//! heads-up play (exactly one opponent).

use std::collections::HashSet;

use crate::cards::{Card, Rng};
use crate::equity::estimate_equity;
use crate::game::ActionKind;

/// What the bot sees when it has to act. Mirrors the web version's
/// `BotView`, with `num_opponents` fixed to 1 by the caller.
#[derive(Debug, Clone)]
pub struct BotView {
    pub hole: [Card; 2],
    pub board: Vec<Card>,
    pub pot: i32,
    pub stack: i32,
    pub committed_street: i32,
    pub to_call: i32,
    pub min_raise_to: i32,
    pub max_raise_to: i32,
    pub can_fold: bool,
    pub can_check: bool,
    pub can_call: bool,
    pub can_raise: bool,
    /// True when the bot is the button (small blind heads-up).
    pub is_button: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotDecision {
    Fold,
    Check,
    Call,
    RaiseTo(i32),
}

/// Opponent statistics, smoothed so small samples are never
/// over-trusted (ported from the web version).
#[derive(Debug, Default)]
pub struct OpponentStats {
    seen: HashSet<u64>,
    aggressive: u32,
    passive: u32,
    folds: u32,
    total: u32,
}

impl OpponentStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(&mut self, action_id: u64, kind: ActionKind) {
        if !self.seen.insert(action_id) {
            return;
        }
        match kind {
            ActionKind::Raise => {
                self.aggressive += 1;
                self.total += 1;
            }
            ActionKind::Check | ActionKind::Call => {
                self.passive += 1;
                self.total += 1;
            }
            ActionKind::Fold => {
                self.folds += 1;
                self.total += 1;
            }
            ActionKind::Blind => {}
        }
    }

    pub fn actions(&self) -> u32 {
        self.total
    }

    pub fn aggression(&self) -> f64 {
        (self.aggressive as f64 + 3.0) / (self.aggressive as f64 + self.passive as f64 + 10.0)
    }

    pub fn fold_rate(&self) -> f64 {
        (self.folds as f64 + 2.0) / (self.total as f64 + 10.0)
    }
}

pub struct PokerBot {
    pub stats: OpponentStats,
    rng: Rng,
    samples: usize,
}

impl PokerBot {
    pub fn new(seed: u32, samples: usize) -> Self {
        PokerBot {
            stats: OpponentStats::new(),
            rng: Rng::new(seed),
            samples,
        }
    }

    pub fn decide(&mut self, view: &BotView) -> BotDecision {
        let tightness = (0.6 - self.stats.aggression()).max(0.0);
        let (equity, samples) = estimate_equity(
            &view.hole,
            &view.board,
            1,
            tightness,
            &mut self.rng,
            self.samples,
        );
        if samples == 0 {
            return if view.can_check {
                BotDecision::Check
            } else {
                BotDecision::Fold
            };
        }
        let call = view.to_call.min(view.stack);
        let odds = if call == 0 {
            0.0
        } else {
            call as f64 / (view.pot + call) as f64
        };
        let margin = 0.025 + 0.1 / (samples as f64).sqrt();
        if call > 0 && equity < odds + margin && view.can_fold {
            return BotDecision::Fold;
        }
        let value_threshold = if view.board.is_empty() {
            if view.is_button { 0.60 } else { 0.64 }
        } else {
            0.65
        };
        let bluff = call == 0
            && view.is_button
            && self.stats.actions() >= 20
            && self.stats.fold_rate() > 0.4
            && equity > 0.35
            && self.rng.next_f64() < 0.08;
        if view.can_raise && (equity > value_threshold || bluff) {
            let size = (((view.pot + call) as f64)
                * if equity > 0.8 { 0.85 } else { 0.55 })
                .round() as i32;
            let size = size.max(1);
            let target = view.committed_street + call + size;
            let raise_to = target.clamp(view.min_raise_to, view.max_raise_to);
            return BotDecision::RaiseTo(raise_to);
        }
        if view.can_check {
            return BotDecision::Check;
        }
        if view.can_call {
            return BotDecision::Call;
        }
        BotDecision::Fold
    }
}
