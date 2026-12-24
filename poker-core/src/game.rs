//! Heads-up (1 vs 1) No-Limit Hold'em state machine.
//!
//! A simplification of the web version's `src/server/engine.ts` for
//! exactly two players: seat 0 is the human, seat 1 is the AI. The
//! button posts the small blind and acts first preflop; the big blind
//! acts first on later streets. When either stack drops below the big
//! blind at the start of a hand it is topped back up to the starting
//! stack automatically (auto-rebuy), so play never stops.

use crate::cards::{shuffled_deck, Card, Rng};
use crate::evaluator::{evaluate, Category};

pub const SMALL_BLIND: i32 = 10;
pub const BIG_BLIND: i32 = 20;
pub const STARTING_STACK: i32 = 1000;

pub const HUMAN: usize = 0;
pub const AI: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Fold,
    Check,
    Call,
    Raise,
    Blind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Fold,
    Check,
    Call,
    RaiseTo(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegalActions {
    pub fold: bool,
    pub check: bool,
    pub call: bool,
    pub call_amount: i32,
    pub raise: bool,
    pub min_raise_to: i32,
    pub max_raise_to: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct HandPlayer {
    pub hole: [Card; 2],
    pub committed_street: i32,
    pub committed_hand: i32,
    pub folded: bool,
    pub all_in: bool,
}

/// How a finished hand ended, for the result banner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandResult {
    /// Winning seat, or `None` for a split pot.
    pub winner: Option<usize>,
    /// Chips each seat received from the pot (before any rebuy).
    pub payouts: [i32; 2],
    /// True when the hand went to showdown (cards were revealed).
    pub showdown: bool,
    /// The winner's hand category at showdown.
    pub winner_category: Option<Category>,
    /// Both players' scores at showdown (for tests and display).
    pub scores: Option<[u32; 2]>,
}

#[derive(Debug, Clone, Copy)]
pub struct ActionEvent {
    pub id: u64,
    pub seat: usize,
    pub kind: ActionKind,
    pub amount: i32,
}

pub struct Game {
    pub stacks: [i32; 2],
    /// Dealer/button seat; alternates every hand. The button posts the
    /// small blind heads-up.
    pub button: usize,
    pub street: Street,
    pub board: Vec<Card>,
    pub players: [Option<HandPlayer>; 2],
    pub current_bet: i32,
    pub last_raise_size: i32,
    pub actor: Option<usize>,
    pub hand_number: u32,
    pub last_result: Option<HandResult>,
    /// The most recent action, so the UI can narrate ("AI raised to 120").
    pub last_action: Option<ActionEvent>,
    deck: Vec<Card>,
    rng: Rng,
    acted: [bool; 2],
    /// Set when a short all-in raise closed the betting for a player:
    /// they may only call or fold, not re-raise.
    raise_blocked: [bool; 2],
    action_seq: u64,
}

impl Game {
    pub fn new(seed: u32) -> Self {
        Game {
            stacks: [STARTING_STACK, STARTING_STACK],
            button: AI, // start_hand rotates, so the human is the first button
            street: Street::Complete,
            board: Vec::new(),
            players: [None, None],
            current_bet: 0,
            last_raise_size: BIG_BLIND,
            actor: None,
            hand_number: 0,
            last_result: None,
            last_action: None,
            deck: Vec::new(),
            rng: Rng::new(seed),
            acted: [false, false],
            raise_blocked: [false, false],
            action_seq: 0,
        }
    }

    pub fn hand_in_progress(&self) -> bool {
        self.street != Street::Complete
    }

    pub fn pot(&self) -> i32 {
        self.players
            .iter()
            .flatten()
            .map(|p| p.committed_hand)
            .sum()
    }

    /// Auto-rebuy: top any stack below the big blind back up to the
    /// starting stack. Returns which seats were topped up. Called at
    /// the start of every hand; also safe to call between hands.
    pub fn rebuy_if_needed(&mut self) -> [bool; 2] {
        let mut topped = [false, false];
        if self.hand_in_progress() {
            return topped;
        }
        for seat in 0..2 {
            if self.stacks[seat] < BIG_BLIND {
                self.stacks[seat] = STARTING_STACK;
                topped[seat] = true;
            }
        }
        topped
    }

    pub fn start_hand(&mut self) -> bool {
        if self.hand_in_progress() {
            return false;
        }
        self.rebuy_if_needed();
        self.deck = shuffled_deck(&mut self.rng);
        let holes = [
            [self.draw(), self.draw()],
            [self.draw(), self.draw()],
        ];
        self.deal_hand(holes);
        true
    }

    /// Start a hand with predetermined hole cards and the remaining
    /// deck in the given order (the board is drawn from the front).
    /// Used by tests; blinds and the button rotation work as usual.
    pub fn start_hand_rigged(&mut self, holes: [[Card; 2]; 2], rest: Vec<Card>) -> bool {
        if self.hand_in_progress() {
            return false;
        }
        self.rebuy_if_needed();
        self.deck = rest.into_iter().rev().collect();
        self.deal_hand(holes);
        true
    }

    fn draw(&mut self) -> Card {
        self.deck.pop().expect("deck exhausted")
    }

    fn deal_hand(&mut self, holes: [[Card; 2]; 2]) {
        self.hand_number += 1;
        self.button = 1 - self.button;
        self.board = Vec::new();
        self.last_result = None;
        self.last_action = None;
        self.street = Street::Preflop;
        self.current_bet = 0;
        self.last_raise_size = BIG_BLIND;
        self.acted = [false, false];
        self.raise_blocked = [false, false];
        for seat in 0..2 {
            self.players[seat] = Some(HandPlayer {
                hole: holes[seat],
                committed_street: 0,
                committed_hand: 0,
                folded: false,
                all_in: false,
            });
        }
        let sb = self.button;
        let bb = 1 - self.button;
        self.post_blind(sb, SMALL_BLIND);
        self.post_blind(bb, BIG_BLIND);
        self.current_bet = (0..2)
            .map(|s| self.players[s].unwrap().committed_street)
            .max()
            .unwrap_or(0);
        // Heads-up the button (small blind) acts first preflop.
        self.actor = Some(sb);
        // A blind can leave a player all-in (a stack at or below the
        // blind); only then is there anything to settle right away.
        if self.players.iter().flatten().any(|p| p.all_in) {
            self.progress();
        }
    }

    fn post_blind(&mut self, seat: usize, blind: i32) {
        let paid = blind.min(self.stacks[seat]);
        self.stacks[seat] -= paid;
        let hp = self.players[seat].as_mut().unwrap();
        hp.committed_street += paid;
        hp.committed_hand += paid;
        if self.stacks[seat] == 0 {
            hp.all_in = true;
        }
        self.record(seat, ActionKind::Blind, paid);
    }

    fn record(&mut self, seat: usize, kind: ActionKind, amount: i32) {
        self.action_seq += 1;
        self.last_action = Some(ActionEvent {
            id: self.action_seq,
            seat,
            kind,
            amount,
        });
    }

    pub fn legal_actions(&self, seat: usize) -> Option<LegalActions> {
        if !self.hand_in_progress() || self.actor != Some(seat) {
            return None;
        }
        let hp = self.players[seat]?;
        if hp.folded || hp.all_in {
            return None;
        }
        let owed = (self.current_bet - hp.committed_street).max(0);
        let call_amount = owed.min(self.stacks[seat]);
        let max_raise_to = hp.committed_street + self.stacks[seat];
        let opponent = self.players[1 - seat]?;
        let can_raise = !self.raise_blocked[seat]
            && !opponent.all_in
            && !opponent.folded
            && max_raise_to > self.current_bet
            && max_raise_to > hp.committed_street + call_amount;
        Some(LegalActions {
            fold: owed > 0,
            check: owed == 0,
            call: owed > 0,
            call_amount,
            raise: can_raise,
            min_raise_to: self.current_bet + self.last_raise_size,
            max_raise_to,
        })
    }

    pub fn act(&mut self, seat: usize, action: Action) -> Result<(), String> {
        let legal = self
            .legal_actions(seat)
            .ok_or_else(|| "Not this player's turn".to_string())?;
        match action {
            Action::Fold => {
                if !legal.fold {
                    return Err("Cannot fold now".into());
                }
                self.players[seat].as_mut().unwrap().folded = true;
                self.record(seat, ActionKind::Fold, 0);
            }
            Action::Check => {
                if !legal.check {
                    return Err("Cannot check now".into());
                }
                self.record(seat, ActionKind::Check, 0);
            }
            Action::Call => {
                if !legal.call {
                    return Err("Cannot call now".into());
                }
                let paid = legal.call_amount;
                self.pay(seat, paid);
                self.record(seat, ActionKind::Call, paid);
            }
            Action::RaiseTo(target) => {
                if !legal.raise {
                    return Err("Cannot raise now".into());
                }
                let clamped = target.clamp(
                    legal.min_raise_to.min(legal.max_raise_to),
                    legal.max_raise_to,
                );
                let hp = self.players[seat].unwrap();
                let paid = clamped - hp.committed_street;
                let raise_size = clamped - self.current_bet;
                self.pay(seat, paid);
                self.record(seat, ActionKind::Raise, paid);
                let other = 1 - seat;
                if raise_size >= self.last_raise_size {
                    // A full raise reopens the action.
                    self.last_raise_size = raise_size;
                    self.raise_blocked = [false, false];
                } else {
                    // Short all-in: the bet level rises but betting is
                    // not reopened for the other player.
                    self.raise_blocked[other] = true;
                }
                self.current_bet = clamped;
                self.acted[other] = false;
            }
        }
        self.acted[seat] = true;
        self.progress();
        Ok(())
    }

    fn pay(&mut self, seat: usize, amount: i32) {
        let paid = amount.min(self.stacks[seat]);
        self.stacks[seat] -= paid;
        let hp = self.players[seat].as_mut().unwrap();
        hp.committed_street += paid;
        hp.committed_hand += paid;
        if self.stacks[seat] == 0 {
            hp.all_in = true;
        }
    }

    /// After any action (or at hand start): finish the hand, advance
    /// the street, run out the board, or pass the turn.
    fn progress(&mut self) {
        if !self.hand_in_progress() {
            return;
        }
        let folded = [self.players[0].map(|p| p.folded), self.players[1].map(|p| p.folded)];
        if folded[0] == Some(true) || folded[1] == Some(true) {
            let winner = if folded[0] == Some(true) { 1 } else { 0 };
            self.finish_by_fold(winner);
            return;
        }
        let hp = [self.players[0].unwrap(), self.players[1].unwrap()];
        let both_settled = (self.acted[0] || hp[0].all_in)
            && (self.acted[1] || hp[1].all_in)
            && (hp[0].committed_street == hp[1].committed_street
                || hp[0].all_in
                || hp[1].all_in);
        if !both_settled {
            // Pass the turn to the player who still owes an action.
            let current = self.actor.unwrap_or(self.button);
            let next = 1 - current;
            let next_hp = self.players[next].unwrap();
            if !next_hp.all_in && !next_hp.folded {
                self.actor = Some(next);
            } else {
                self.actor = Some(current);
            }
            return;
        }
        // The betting round is over.
        if self.street == Street::River || hp[0].all_in || hp[1].all_in {
            // Run out whatever board is left and show down.
            while self.board.len() < 5 {
                let card = self.draw();
                self.board.push(card);
            }
            self.showdown();
            return;
        }
        self.advance_street();
    }

    fn advance_street(&mut self) {
        self.street = match self.street {
            Street::Preflop => {
                for _ in 0..3 {
                    let card = self.draw();
                    self.board.push(card);
                }
                Street::Flop
            }
            Street::Flop => {
                let card = self.draw();
                self.board.push(card);
                Street::Turn
            }
            Street::Turn => {
                let card = self.draw();
                self.board.push(card);
                Street::River
            }
            other => other,
        };
        for seat in 0..2 {
            let hp = self.players[seat].as_mut().unwrap();
            hp.committed_street = 0;
        }
        self.acted = [false, false];
        self.raise_blocked = [false, false];
        self.current_bet = 0;
        self.last_raise_size = BIG_BLIND;
        // Postflop the big blind (non-button) acts first.
        self.actor = Some(1 - self.button);
    }

    /// Settle the pot: an unmatched excess (a call for less against an
    /// all-in) is returned first, then the winner takes the rest, or
    /// the pot is split on a tie / a fold finish.
    fn settle(&mut self, winner: Option<usize>, showdown: bool, scores: Option<[u32; 2]>) {
        let committed = [
            self.players[0].map(|p| p.committed_hand).unwrap_or(0),
            self.players[1].map(|p| p.committed_hand).unwrap_or(0),
        ];
        let matched = committed[0].min(committed[1]);
        let mut payouts = [0i32; 2];
        // Refund the uncalled excess (refunds are not winnings, so
        // they do not appear in `payouts`).
        for seat in 0..2 {
            let excess = committed[seat] - matched;
            if excess > 0 {
                self.stacks[seat] += excess;
            }
        }
        let pot = matched * 2;
        match winner {
            Some(w) => {
                self.stacks[w] += pot;
                payouts[w] += pot;
            }
            None => {
                // `pot` is always even (2 * matched), so a split is exact.
                self.stacks[0] += pot / 2;
                self.stacks[1] += pot / 2;
                payouts[0] += pot / 2;
                payouts[1] += pot / 2;
            }
        }
        let winner_category = match (winner, showdown) {
            (Some(w), true) => {
                let hp = self.players[w].unwrap();
                let mut cards = hp.hole.to_vec();
                cards.extend_from_slice(&self.board);
                Some(crate::evaluator::hand_category(&cards))
            }
            _ => None,
        };
        for seat in 0..2 {
            if let Some(hp) = self.players[seat].as_mut() {
                hp.committed_hand = 0;
                hp.committed_street = 0;
            }
        }
        self.last_result = Some(HandResult {
            winner,
            payouts,
            showdown,
            winner_category,
            scores,
        });
        self.street = Street::Complete;
        self.actor = None;
    }

    fn finish_by_fold(&mut self, winner: usize) {
        self.settle(Some(winner), false, None);
    }

    fn showdown(&mut self) {
        let mut scores = [0u32; 2];
        for seat in 0..2 {
            let hp = self.players[seat].unwrap();
            let mut cards = hp.hole.to_vec();
            cards.extend_from_slice(&self.board);
            scores[seat] = evaluate(&cards);
        }
        let winner = match scores[0].cmp(&scores[1]) {
            std::cmp::Ordering::Greater => Some(0),
            std::cmp::Ordering::Less => Some(1),
            std::cmp::Ordering::Equal => None,
        };
        self.settle(winner, true, Some(scores));
    }

    /// Build the bot's view of the table for `seat` (the AI seat).
    pub fn bot_view(&self, seat: usize) -> Option<crate::bot::BotView> {
        let legal = self.legal_actions(seat)?;
        let hp = self.players[seat]?;
        Some(crate::bot::BotView {
            hole: hp.hole,
            board: self.board.clone(),
            pot: self.pot(),
            stack: self.stacks[seat],
            committed_street: hp.committed_street,
            to_call: (self.current_bet - hp.committed_street).max(0),
            min_raise_to: legal.min_raise_to,
            max_raise_to: legal.max_raise_to,
            can_fold: legal.fold,
            can_check: legal.check,
            can_call: legal.call,
            can_raise: legal.raise,
            is_button: self.button == seat,
        })
    }
}
