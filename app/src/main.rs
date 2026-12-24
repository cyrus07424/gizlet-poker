//! Heads-Up Poker for Gizlet OS: Texas Hold'em against one AI.
//!
//! The app is a thin rayui shell over `poker-core`: the felt table is
//! one custom-drawn element (cards, board, pot), the actions are
//! ordinary rayui buttons (so D-pad focus, the hint bar, the player's
//! key mapping and the A/B swap all come from rayui /
//! gizlet-device-input), and `tick` drives the AI's thinking pause,
//! the showdown pause and the automatic next hand. Launching the app
//! seats you immediately: the first hand is dealt on the first tick.
//!
//! Presentation effects are UI-side only: `observe` diffs the core
//! state after every action and turns the differences into timed
//! animations (dealing, board flips, chip flights, action labels, the
//! staged all-in runout, the showdown reveal and highlight), mirroring
//! the web version's effects. `poker-core` knows nothing about them.

use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use poker_core::bot::{BotDecision, PokerBot};
use poker_core::cards::{display_rank, is_red, Card};
use poker_core::equity::{equity_vs_hand, equity_vs_random};
use poker_core::evaluator::{best_five_cards, category_name_en, category_name_ja, current_hand_category};
use poker_core::game::{Action, ActionEvent, ActionKind, Game, Street, AI, BIG_BLIND, HUMAN, SMALL_BLIND};
use raylib_sys::Color;
use rayui::prelude::*;

mod sfx;
use sfx::{SfxKind, SfxPlayer};

// ---------------------------------------------------------------------------
// Language (GIZLET_LANG: Japanese when it starts with "ja", else English)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    En,
    Ja,
}

impl Lang {
    fn from_env() -> Lang {
        match std::env::var("GIZLET_LANG") {
            Ok(v) if v.to_lowercase().starts_with("ja") => Lang::Ja,
            _ => Lang::En,
        }
    }
}

#[derive(Clone, Copy)]
struct Texts {
    ai: &'static str,
    you: &'static str,
    pot: &'static str,
    hand: &'static str,
    fold: &'static str,
    check: &'static str,
    call: &'static str,
    raise: &'static str,
    min: &'static str,
    pot_raise: &'static str,
    all_in: &'static str,
    cancel: &'static str,
    ai_thinking: &'static str,
    you_win: &'static str,
    ai_wins: &'static str,
    split_pot: &'static str,
    ai_folded: &'static str,
    you_folded: &'static str,
    rebuy: &'static str,
    dealer: &'static str,
    // Short seat-overlay labels (the web version's action overlays).
    fold_l: &'static str,
    check_l: &'static str,
    call_l: &'static str,
    raise_l: &'static str,
    all_in_l: &'static str,
    sound_on: &'static str,
    sound_off: &'static str,
    sound_hint: &'static str,
    /// Win-rate badge label ("Win 62%" / "勝率 62%"), as in the web
    /// version.
    win: &'static str,
}

const EN: Texts = Texts {
    ai: "AI",
    you: "You",
    pot: "Pot",
    hand: "Hand",
    fold: "Fold",
    check: "Check",
    call: "Call",
    raise: "Raise",
    min: "Min",
    pot_raise: "Pot",
    all_in: "All-in",
    cancel: "Cancel",
    ai_thinking: "AI is thinking…",
    you_win: "You win",
    ai_wins: "AI wins",
    split_pot: "Split pot",
    ai_folded: "AI folded: you win",
    you_folded: "You folded: AI wins",
    rebuy: "Auto-rebuy: stack topped up to 1000",
    dealer: "D",
    fold_l: "FOLD",
    check_l: "CHECK",
    call_l: "CALL",
    raise_l: "RAISE",
    all_in_l: "ALL-IN",
    sound_on: "Sound: on",
    sound_off: "Sound: off",
    sound_hint: "Sound on/off",
    win: "Win",
};

const JA: Texts = Texts {
    ai: "AI",
    you: "あなた",
    pot: "ポット",
    hand: "ハンド",
    fold: "フォールド",
    check: "チェック",
    call: "コール",
    raise: "レイズ",
    min: "ミニマム",
    pot_raise: "ポット",
    all_in: "オールイン",
    cancel: "キャンセル",
    ai_thinking: "AIが考え中…",
    you_win: "あなたの勝ち",
    ai_wins: "AIの勝ち",
    split_pot: "引き分け（ポット分割）",
    ai_folded: "AIがフォールド: あなたの勝ち",
    you_folded: "フォールド: AIの勝ち",
    rebuy: "自動リバイ: スタックを1000に補充",
    dealer: "D",
    fold_l: "フォールド",
    check_l: "チェック",
    call_l: "コール",
    raise_l: "レイズ",
    all_in_l: "オールイン",
    sound_on: "サウンド: オン",
    sound_off: "サウンド: オフ",
    sound_hint: "サウンド オン/オフ",
    win: "勝率",
};

// ---------------------------------------------------------------------------
// Animation state (UI-side; derived by diffing poker-core state)
// ---------------------------------------------------------------------------

/// Dealing: one card every 0.13 s, each flight 0.30 s.
const DEAL_STAGGER: f64 = 0.13;
const DEAL_DUR: f64 = 0.30;
/// Card flip (board cards, the showdown reveal).
const FLIP_DUR: f64 = 0.38;
/// One chip's flight between a seat and the pot.
const FLIGHT_DUR: f64 = 0.45;
/// All-in runout staging (mirrors the web version): a pause, then the
/// remaining board cards land one at a time.
const RUNOUT_FIRST: f64 = 0.9;
const RUNOUT_STEP: f64 = 1.4;
/// How long a seat action label stays up.
const LABEL_DUR: f64 = 1.5;
/// Monte Carlo budgets for the equity badges. Measured in release
/// on a desktop: the live badge (6000 samples vs a random hand,
/// preflop is the worst case) takes ~2 ms and a full set of
/// showdown stages ~10 ms, so both stay far inside one frame even
/// allowing for the handheld's slower CPU. The samplers are seeded
/// from the cards, so a street's number never jitters.
const LIVE_EQ_SAMPLES: usize = 6000;
const SHOWDOWN_EQ_SAMPLES: usize = 4000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Ai,
    Human,
    Pot,
}

fn seat_anchor(seat: usize) -> Anchor {
    if seat == AI {
        Anchor::Ai
    } else {
        Anchor::Human
    }
}

/// One chip flying between two anchors. `amount` is this chip's share
/// of the chips put in (seat -> pot flights only), so the displayed
/// pot can lag behind the real one until the chips land.
#[derive(Clone)]
struct Flight {
    from: Anchor,
    to: Anchor,
    start: f64,
    dur: f64,
    seed: u32,
    amount: i32,
}

/// A floating action label over a seat ("RAISE 120"), like the web
/// version's latest-action seat overlay.
#[derive(Clone)]
struct SeatLabel {
    seat: usize,
    text: String,
    color: Color,
    at: f64,
}

#[derive(Clone, Default)]
struct Fx {
    deal_at: Option<f64>,
    board_reveal: [Option<f64>; 5],
    ai_reveal_at: Option<f64>,
    banner_at: Option<f64>,
    highlight_at: Option<f64>,
    win_cards: Vec<Card>,
    flights: Vec<Flight>,
    label: Option<SeatLabel>,
    /// The pot as it was when the hand ended; shown (with its pile)
    /// until the winner flights have carried it away.
    end_pot: i32,
    pot_until: f64,
    flight_seq: u32,
    /// Sound effects queued for absolute times, fired by tick().
    sounds: Vec<(f64, SfxKind)>,
    /// The player's equity against a random hand, for the live
    /// badge. Recomputed only when a hand starts or the board grows.
    live_eq: Option<f64>,
    /// Showdown equities against the actual hands, indexed by how
    /// many board cards are visible (0..=5): (player, AI). Filled in
    /// for every stage of a staged runout, so the badges track each
    /// card as it lands.
    showdown_eq: [Option<(f64, f64)>; 6],
}

impl Fx {
    /// Queue a sound effect for an absolute time.
    fn queue_snd(&mut self, kind: SfxKind, at: f64) {
        self.sounds.push((at, kind));
    }

    /// True while any timed effect still needs frames drawn.
    fn animating(&self, now: f64) -> bool {
        if let Some(d) = self.deal_at {
            if now < d + DEAL_STAGGER * 3.0 + DEAL_DUR + 0.05 {
                return true;
            }
        }
        if self.flights.iter().any(|f| now < f.start + f.dur) {
            return true;
        }
        if let Some(b) = self.banner_at {
            // Covers the runout staging and the reveal leading up to it.
            if now < b + 0.05 {
                return true;
            }
        }
        if let Some(t0) = self.ai_reveal_at {
            if now < t0 + 0.15 + FLIP_DUR + 0.05 {
                return true;
            }
        }
        if self
            .board_reveal
            .iter()
            .flatten()
            .any(|&t0| now > t0 - 0.5 && now < t0 + FLIP_DUR)
        {
            return true;
        }
        if let Some(l) = &self.label {
            if now < l.at + LABEL_DUR {
                return true;
            }
        }
        false
    }
}

/// The core state as of the last `observe`, for diffing.
#[derive(Clone, Copy, Default)]
struct Prev {
    hand: u32,
    board_len: usize,
    in_progress: bool,
    last_action_id: u64,
    pot: i32,
}

/// How many chips fly for one chip-putting action (ported from the
/// web version's `betChipCount` in `potPile.ts`).
fn bet_chip_count(amount: i32) -> i32 {
    match amount {
        a if a <= 0 => 0,
        a if a < 40 => 2,
        a if a < 120 => 3,
        a if a < 300 => 4,
        a if a < 800 => 5,
        _ => 6,
    }
}

/// Casino-ish chip colours, one per stack in the pot pile (ported
/// from the web version's `POT_CHIP_COLORS`).
const CHIP_COLORS: [Color; 6] = [
    Color { r: 198, g: 40, b: 40, a: 255 },
    Color { r: 21, g: 101, b: 192, a: 255 },
    Color { r: 46, g: 125, b: 50, a: 255 },
    Color { r: 33, g: 33, b: 33, a: 255 },
    Color { r: 236, g: 239, b: 241, a: 255 },
    Color { r: 249, g: 168, b: 37, a: 255 },
];

/// The pot pile's stacks as (chip count, colour), ported from the web
/// version's `potPile`: the pile grows with the square root of the
/// pot, wider before taller, hard-capped.
fn pot_pile(pot: i32) -> Vec<(i32, Color)> {
    if pot <= 0 {
        return Vec::new();
    }
    let total = ((pot as f64 / 8.0).sqrt().round() as i32).clamp(1, 45);
    let stack_count = ((total + 5) / 6).min(5);
    let mut stacks: Vec<(i32, Color)> = (0..stack_count)
        .map(|i| (0, CHIP_COLORS[i as usize % CHIP_COLORS.len()]))
        .collect();
    for n in 0..total {
        stacks[(n % stack_count) as usize].0 += 1;
    }
    stacks
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    AiAct,
    NextHand,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Play,
    RaiseMenu,
}

struct PokerApp {
    game: Game,
    bot: PokerBot,
    started: bool,
    pending: Option<(Pending, f64)>,
    mode: Mode,
    lang: Lang,
    notice: String,
    notice_until: f64,
    muted: bool,
    sfx: SfxPlayer,
    fx: Fx,
    prev: Prev,
    now: f64,
}

#[derive(Clone)]
enum Msg {
    Fold,
    Check,
    Call,
    OpenRaise,
    RaiseTo(i32),
    CancelRaise,
    Back,
    ToggleMute,
}

impl PokerApp {
    fn new() -> PokerApp {
        // POKER_SEED pins the shuffle (and, through it, the bot) for
        // scripted screenshot runs; normally the seed is the clock.
        let seed = std::env::var("POKER_SEED")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or_else(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| (d.as_nanos() & 0xffff_ffff) as u32)
                    .unwrap_or(0x3655)
            });
        PokerApp {
            game: Game::new(seed),
            bot: PokerBot::new(seed ^ 0x9e37_79b9, 500),
            started: false,
            pending: None,
            mode: Mode::Play,
            lang: Lang::from_env(),
            notice: String::new(),
            notice_until: 0.0,
            muted: false,
            sfx: SfxPlayer::new(),
            fx: Fx::default(),
            prev: Prev::default(),
            now: 0.0,
        }
    }

    fn texts(&self) -> &'static Texts {
        match self.lang {
            Lang::En => &EN,
            Lang::Ja => &JA,
        }
    }

    fn category_name(&self, c: poker_core::evaluator::Category) -> &'static str {
        match self.lang {
            Lang::En => category_name_en(c),
            Lang::Ja => category_name_ja(c),
        }
    }

    fn spawn_flight(&mut self, from: Anchor, to: Anchor, amount: i32, start: f64, count: i32) {
        let count = count.max(1);
        for i in 0..count {
            self.fx.flight_seq += 1;
            let share = if amount > 0 {
                amount / count + if i == 0 { amount % count } else { 0 }
            } else {
                0
            };
            self.fx.flights.push(Flight {
                from,
                to,
                start: start + i as f64 * 0.055,
                dur: FLIGHT_DUR,
                seed: self.fx.flight_seq,
                amount: share,
            });
        }
    }

    fn label_for(&self, ev: ActionEvent, all_in: bool) -> (String, Color) {
        let t = self.texts();
        if all_in && matches!(ev.kind, ActionKind::Call | ActionKind::Raise) {
            return (
                t.all_in_l.to_string(),
                Color { r: 255, g: 120, b: 90, a: 255 },
            );
        }
        match ev.kind {
            ActionKind::Fold => (
                t.fold_l.to_string(),
                Color { r: 215, g: 110, b: 110, a: 255 },
            ),
            ActionKind::Check => (
                t.check_l.to_string(),
                Color { r: 130, g: 190, b: 240, a: 255 },
            ),
            ActionKind::Call => (
                format!("{} {}", t.call_l, ev.amount),
                Color { r: 120, g: 220, b: 140, a: 255 },
            ),
            ActionKind::Raise => (
                format!("{} {}", t.raise_l, ev.amount),
                Color { r: 245, g: 197, b: 66, a: 255 },
            ),
            ActionKind::Blind => (String::new(), PAPER),
        }
    }

    /// Diff the core state after a state change and turn what changed
    /// into animations, sounds-to-come and the next timer. Called
    /// after every hand start and every action (human or AI).
    fn observe(&mut self, now: f64) {
        // Copy out what the diff needs; the game stays unborrowed so
        // the effect spawns below can take `&mut self`.
        let hand_number = self.game.hand_number;
        let button = self.game.button;
        let board = self.game.board.clone();
        let board_len = board.len();
        let in_progress = self.game.hand_in_progress();
        let pot_now = self.game.pot();
        let actor = self.game.actor;
        let last_action = self.game.last_action;
        let last_result = self.game.last_result;
        let players = self.game.players;
        // Chips added by the action processed below (the final call of
        // a hand is already settled out of `pot()` when we see it).
        let mut final_chip_amount = 0i32;

        // 1. A new hand was dealt.
        if hand_number != self.prev.hand && hand_number > 0 {
            self.fx = Fx::default();
            self.fx.deal_at = Some(now);
            self.fx.queue_snd(SfxKind::Deal, now);
            self.prev.board_len = 0;
            self.prev.pot = 0;
            // The blinds fly in once the cards are out.
            let sb = button;
            self.spawn_flight(
                seat_anchor(sb),
                Anchor::Pot,
                SMALL_BLIND,
                now + 0.55,
                bet_chip_count(SMALL_BLIND),
            );
            self.spawn_flight(
                seat_anchor(1 - sb),
                Anchor::Pot,
                BIG_BLIND,
                now + 0.72,
                bet_chip_count(BIG_BLIND),
            );
            self.fx.queue_snd(SfxKind::Chip, now + 0.55);
            if let Some(ev) = last_action {
                self.prev.last_action_id = ev.id;
            }
            // The live win-rate badge starts with the preflop number.
            if let Some(hp) = players[HUMAN] {
                self.fx.live_eq = Some(equity_vs_random(&hp.hole, &[], LIVE_EQ_SAMPLES));
            }
        }

        // 2. A new action event (including the one that ended the hand).
        if let Some(ev) = last_action {
            if ev.id != self.prev.last_action_id {
                self.prev.last_action_id = ev.id;
                if ev.kind != ActionKind::Blind {
                    let all_in = players[ev.seat].map(|p| p.all_in).unwrap_or(false);
                    let (text, color) = self.label_for(ev, all_in);
                    self.fx.label = Some(SeatLabel {
                        seat: ev.seat,
                        text,
                        color,
                        at: now,
                    });
                    if matches!(ev.kind, ActionKind::Call | ActionKind::Raise) {
                        final_chip_amount = ev.amount;
                        self.spawn_flight(
                            seat_anchor(ev.seat),
                            Anchor::Pot,
                            ev.amount,
                            now,
                            bet_chip_count(ev.amount),
                        );
                        self.fx.queue_snd(SfxKind::Chip, now);
                    }
                }
            }
        }

        // 3. Board growth mid-hand: flip the new cards in, staggered,
        // and refresh the live badge for the new street.
        if in_progress && board_len > self.prev.board_len {
            self.fx.queue_snd(SfxKind::Deal, now);
            for i in self.prev.board_len..board_len {
                self.fx.board_reveal[i] = Some(now + (i - self.prev.board_len) as f64 * 0.12);
            }
            if let Some(hp) = players[HUMAN] {
                if !hp.folded {
                    self.fx.live_eq =
                        Some(equity_vs_random(&hp.hole, &board, LIVE_EQ_SAMPLES));
                }
            }
        }

        // 4. The hand just ended.
        let ended = !in_progress
            && last_result.is_some()
            && (self.prev.in_progress || hand_number != self.prev.hand);
        if ended {
            let result = last_result.unwrap();
            let from = if self.prev.in_progress {
                self.prev.board_len
            } else {
                0
            };
            self.fx.end_pot = self.prev.pot + final_chip_amount;
            // The live badge's job is done; at showdown the two
            // vs-actual badges below take over.
            self.fx.live_eq = None;
            let mut banner_at = now + 0.35;
            if result.showdown {
                // Equities against the actual hands, one entry per
                // visible board count, so the badges update as each
                // staged runout card lands (and at the final board).
                if let (Some(hp), Some(ap)) = (players[HUMAN], players[AI]) {
                    for k in from..=board_len {
                        let eq = equity_vs_hand(
                            &hp.hole,
                            &ap.hole,
                            &board[..k],
                            SHOWDOWN_EQ_SAMPLES,
                        );
                        self.fx.showdown_eq[k] = Some((eq, 1.0 - eq));
                    }
                }
                self.fx.ai_reveal_at = Some(now + 0.15);
                self.fx.queue_snd(SfxKind::Flip, now + 0.15);
                if from < board_len {
                    // All-in runout: stage the remaining board cards.
                    for i in from..board_len {
                        let at = now + RUNOUT_FIRST + (i - from) as f64 * RUNOUT_STEP;
                        self.fx.board_reveal[i] = Some(at);
                        self.fx.queue_snd(SfxKind::Flip, at);
                    }
                    banner_at =
                        now + RUNOUT_FIRST + (board_len - from) as f64 * RUNOUT_STEP + 0.55;
                } else {
                    banner_at = now + 0.75;
                }
                // The winner's best five light up with the banner.
                let mut win: Vec<Card> = Vec::new();
                let seats: &[usize] = match result.winner {
                    Some(w) => &[w],
                    None => &[0, 1],
                };
                for &s in seats {
                    if let Some(p) = players[s] {
                        let mut seven = p.hole.to_vec();
                        seven.extend_from_slice(&board);
                        for c in best_five_cards(&seven) {
                            if !win.contains(&c) {
                                win.push(c);
                            }
                        }
                    }
                }
                self.fx.win_cards = win;
                self.fx.highlight_at = Some(banner_at);
            }
            self.fx.banner_at = Some(banner_at);
            if matches!(result.winner, Some(HUMAN) | None) {
                self.fx.queue_snd(SfxKind::Win, banner_at);
            }
            // The pot flies to whoever won it.
            let total: i32 = result.payouts.iter().sum();
            if total > 0 {
                self.fx.queue_snd(SfxKind::Chip, banner_at);
                for seat in 0..2 {
                    let pay = result.payouts[seat];
                    if pay > 0 {
                        let count = ((pay as f32 / total as f32) * 12.0)
                            .round()
                            .clamp(4.0, 12.0) as i32;
                        self.spawn_flight(Anchor::Pot, seat_anchor(seat), 0, banner_at, count);
                    }
                }
            }
            self.fx.pot_until = banner_at + 1.05;
            self.pending = Some((Pending::NextHand, banner_at + 2.6));
        } else if in_progress {
            self.pending = if actor == Some(AI) {
                Some((Pending::AiAct, now + 0.95))
            } else {
                None
            };
        }

        // 5. Bookkeeping for the next diff.
        self.prev.hand = hand_number;
        self.prev.board_len = board_len;
        self.prev.in_progress = in_progress;
        if in_progress {
            self.prev.pot = pot_now;
        }
    }

    fn start_next_hand(&mut self, now: f64) {
        let topped = self.game.rebuy_if_needed();
        self.game.start_hand();
        self.mode = Mode::Play;
        if topped[HUMAN] {
            self.notice = self.texts().rebuy.to_string();
            self.notice_until = f64::MAX;
        }
        self.observe(now);
    }

    fn human_act(&mut self, action: Action, now: f64) {
        if self.game.act(HUMAN, action).is_ok() {
            if let Some(event) = self.game.last_action {
                if event.seat == HUMAN {
                    self.bot.stats.observe(event.id, event.kind);
                }
            }
            self.mode = Mode::Play;
            self.observe(now);
        }
    }

    fn ai_act(&mut self, now: f64) {
        if let Some(view) = self.game.bot_view(AI) {
            let action = match self.bot.decide(&view) {
                BotDecision::Fold => Action::Fold,
                BotDecision::Check => Action::Check,
                BotDecision::Call => Action::Call,
                BotDecision::RaiseTo(to) => Action::RaiseTo(to),
            };
            let _ = self.game.act(AI, action);
        }
        self.observe(now);
    }

    fn snapshot(&self) -> TableView {
        let g = &self.game;
        let t = self.texts();
        let hp = g.players[HUMAN];
        let ap = g.players[AI];
        let revealed = g
            .last_result
            .map(|r| r.showdown)
            .unwrap_or(false)
            && !g.hand_in_progress();
        let strength = hp
            .map(|p| {
                if p.folded {
                    String::new()
                } else {
                    self.category_name(current_hand_category(&p.hole, &g.board))
                        .to_string()
                }
            })
            .unwrap_or_default();
        // The banner waits for the runout / reveal to finish.
        let banner = match self.fx.banner_at {
            Some(at) if self.now < at && !g.hand_in_progress() => None,
            _ => self.banner_text(),
        };
        TableView {
            ai_cards: ap.map(|p| p.hole),
            ai_revealed: revealed,
            ai_folded: ap.map(|p| p.folded).unwrap_or(false),
            ai_all_in: ap.map(|p| p.all_in).unwrap_or(false),
            ai_committed: ap.map(|p| p.committed_street).unwrap_or(0),
            ai_stack: g.stacks[AI],
            board: g.board.clone(),
            pot: g.pot(),
            player_cards: hp.map(|p| p.hole),
            player_folded: hp.map(|p| p.folded).unwrap_or(false),
            player_all_in: hp.map(|p| p.all_in).unwrap_or(false),
            player_committed: hp.map(|p| p.committed_street).unwrap_or(0),
            player_stack: g.stacks[HUMAN],
            button: g.button,
            actor: g.actor,
            in_progress: g.hand_in_progress(),
            strength,
            banner,
            ai_label: t.ai.to_string(),
            you_label: t.you.to_string(),
            pot_label: t.pot.to_string(),
            win_label: t.win.to_string(),
            dealer_label: t.dealer.to_string(),
            fx: self.fx.clone(),
            corner_label: format!(
                "{} {} | {}",
                t.hand,
                g.hand_number.max(1),
                match g.street {
                    Street::Preflop => "Preflop",
                    Street::Flop => "Flop",
                    Street::Turn => "Turn",
                    Street::River => "River",
                    Street::Complete => "",
                }
            ),
        }
    }

    fn banner_text(&self) -> Option<String> {
        let g = &self.game;
        if g.hand_in_progress() {
            return None;
        }
        let r = g.last_result?;
        let t = self.texts();
        let cat = r
            .winner_category
            .map(|c| match self.lang {
                Lang::En => format!(" ({})", self.category_name(c)),
                Lang::Ja => format!("（{}）", self.category_name(c)),
            })
            .unwrap_or_default();
        Some(match (r.showdown, r.winner) {
            (true, Some(HUMAN)) => format!("{} {}{}", t.you_win, r.payouts[HUMAN], cat),
            (true, Some(AI)) => format!("{} {}{}", t.ai_wins, r.payouts[AI], cat),
            (true, None) => format!("{} — {} / {}", t.split_pot, r.payouts[0], r.payouts[1]),
            (true, Some(_)) => unreachable!(),
            (false, Some(HUMAN)) => format!("{} {}", t.ai_folded, r.payouts[HUMAN]),
            (false, Some(AI)) => format!("{} {}", t.you_folded, r.payouts[AI]),
            (false, None) => t.split_pot.to_string(),
            (false, Some(_)) => unreachable!(),
        })
    }

    fn notice_text(&self) -> String {
        if !self.notice.is_empty() && self.now <= self.notice_until {
            return self.notice.clone();
        }
        let g = &self.game;
        if let Some(ev) = g.last_action {
            use poker_core::game::ActionKind as K;
            let who = if ev.seat == AI {
                self.texts().ai
            } else {
                self.texts().you
            };
            let what = match ev.kind {
                K::Fold => self.texts().fold.to_string(),
                K::Check => self.texts().check.to_string(),
                K::Call => format!("{} {}", self.texts().call, ev.amount),
                K::Raise => format!("{} {}", self.texts().raise, ev.amount),
                K::Blind => return String::new(),
            };
            return format!("{who}: {what}");
        }
        String::new()
    }

    fn action_row(&self) -> Element<Msg> {
        let t = self.texts();
        let g = &self.game;
        if !g.hand_in_progress() {
            return row([text("").fill_width()]).height(Size::Fixed(64.0));
        }
        if g.actor != Some(HUMAN) {
            return row([text(t.ai_thinking).style(Type::Body)])
                .gap(12.0)
                .justify(Justify::Center)
                .height(Size::Fixed(64.0));
        }
        let legal = match g.legal_actions(HUMAN) {
            Some(l) => l,
            None => return row([text("").fill_width()]).height(Size::Fixed(64.0)),
        };
        if self.mode == Mode::RaiseMenu && legal.raise {
            let call = legal.call_amount;
            let pot_target = (g.current_bet + g.pot() + call)
                .clamp(legal.min_raise_to.min(legal.max_raise_to), legal.max_raise_to);
            let mut targets: Vec<(String, i32)> = vec![
                (format!("{} {}", t.min, legal.min_raise_to), legal.min_raise_to),
                (format!("{} {}", t.pot_raise, pot_target), pot_target),
                (format!("{} {}", t.all_in, legal.max_raise_to), legal.max_raise_to),
            ];
            targets.dedup_by(|a, b| a.1 == b.1);
            let mut buttons: Vec<Element<Msg>> = targets
                .into_iter()
                .map(|(label, to)| button(label).on_press(Msg::RaiseTo(to)))
                .collect();
            buttons.push(
                button(t.cancel)
                    .button_style(ButtonStyle::Outlined)
                    .on_press(Msg::CancelRaise),
            );
            return row(buttons)
                .gap(12.0)
                .justify(Justify::Center)
                .height(Size::Fixed(64.0));
        }
        let mut buttons: Vec<Element<Msg>> = Vec::new();
        if legal.fold {
            buttons.push(
                button(t.fold)
                    .button_style(ButtonStyle::Danger)
                    .on_press(Msg::Fold),
            );
        }
        if legal.check {
            buttons.push(button(t.check).on_press(Msg::Check));
        }
        if legal.call {
            buttons.push(button(format!("{} {}", t.call, legal.call_amount)).on_press(Msg::Call));
        }
        if legal.raise {
            buttons.push(
                button(t.raise)
                    .button_style(ButtonStyle::Tonal)
                    .on_press(Msg::OpenRaise),
            );
        }
        if !buttons.is_empty() {
            // Focus starts on the first action so A works immediately.
            let first = buttons.remove(0);
            buttons.insert(0, first.autofocus());
        }
        row(buttons)
            .gap(12.0)
            .justify(Justify::Center)
            .height(Size::Fixed(64.0))
    }
}

impl App for PokerApp {
    type Msg = Msg;

    fn view(&self) -> Element<Msg> {
        let snap = Rc::new(self.snapshot());
        let table = custom(move |p: &mut Painter, rect: Rect, _states: &States| {
            draw_table(p, rect, &snap);
        })
        .fill();
        page("Heads-Up Poker")
            .body(
                column([
                    table,
                    row([text(self.notice_text()).text_align(Align::Center).fill_width()])
                        .height(Size::Fixed(30.0)),
                    self.action_row(),
                ])
                .gap(6.0)
                .on_tertiary(Msg::ToggleMute, self.texts().sound_hint.to_string())
                .fill(),
            )
            .on_back(Msg::Back)
            .into()
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx) {
        let now = cx.now;
        self.now = now;
        match msg {
            Msg::Fold => self.human_act(Action::Fold, now),
            Msg::Check => self.human_act(Action::Check, now),
            Msg::Call => self.human_act(Action::Call, now),
            Msg::OpenRaise => {
                self.mode = Mode::RaiseMenu;
            }
            Msg::RaiseTo(to) => self.human_act(Action::RaiseTo(to), now),
            Msg::CancelRaise => {
                self.mode = Mode::Play;
            }
            Msg::Back => {
                if self.mode == Mode::RaiseMenu {
                    self.mode = Mode::Play;
                }
            }
            Msg::ToggleMute => {
                self.muted = !self.muted;
                let t = self.texts();
                self.notice = if self.muted { t.sound_off } else { t.sound_on }.to_string();
                self.notice_until = now + 2.0;
            }
        }
    }

    fn tick(&mut self, cx: &mut Cx) -> bool {
        let now = cx.now;
        self.now = now;
        if !self.started {
            self.started = true;
            self.start_next_hand(now);
            return true;
        }
        if let Some((pending, at)) = self.pending {
            if now >= at {
                self.pending = None;
                match pending {
                    Pending::AiAct => self.ai_act(now),
                    Pending::NextHand => {
                        self.notice.clear();
                        self.start_next_hand(now);
                    }
                }
                return true;
            }
        }
        // Fire the sound effects whose moment has come.
        let mut i = 0;
        while i < self.fx.sounds.len() {
            if self.fx.sounds[i].0 <= now {
                let kind = self.fx.sounds.remove(i).1;
                if !self.muted {
                    self.sfx.play(kind);
                }
            } else {
                i += 1;
            }
        }
        // Retire chips that have landed.
        self.fx.flights.retain(|f| now < f.start + f.dur + 0.1);
        self.fx.animating(now)
    }

    /// rayui's interface blips follow the same mute as the game sounds.
    fn sounds(&self) -> bool {
        !self.muted
    }

    /// While it is the player's turn, the primary button colour
    /// breathes gently (the theme is re-read every frame), so the
    /// live actions are easy to spot without any input being blocked.
    fn theme(&self) -> Theme {
        let mut theme = Theme::default();
        if self.game.hand_in_progress() && self.game.actor == Some(HUMAN) {
            let pulse = 1.0 + 0.13 * (self.now * (std::f64::consts::TAU / 1.6)).sin() as f32;
            let base = theme.colors.primary;
            let scale = |v: u8| ((v as f32 * pulse).round()).clamp(0.0, 255.0) as u8;
            let primary = Color {
                r: scale(base.r),
                g: scale(base.g),
                b: scale(base.b),
                a: base.a,
            };
            theme.colors = theme.colors.with_primary(primary);
        }
        theme
    }

    fn title(&self) -> String {
        "Heads-Up Poker".into()
    }

    fn seed_text(&self) -> Vec<String> {
        let mut seeds: Vec<String> = Vec::new();
        for t in [&EN, &JA] {
            for s in [
                t.ai, t.you, t.pot, t.hand, t.fold, t.check, t.call, t.raise, t.min, t.pot_raise,
                t.all_in, t.cancel, t.ai_thinking, t.you_win, t.ai_wins, t.split_pot, t.ai_folded,
                t.you_folded, t.rebuy, t.fold_l, t.check_l, t.call_l, t.raise_l, t.all_in_l,
                t.sound_on, t.sound_off, t.sound_hint, t.win,
            ] {
                seeds.push(s.to_string());
            }
        }
        for c in [
            poker_core::evaluator::Category::HighCard,
            poker_core::evaluator::Category::OnePair,
            poker_core::evaluator::Category::TwoPair,
            poker_core::evaluator::Category::ThreeOfAKind,
            poker_core::evaluator::Category::Straight,
            poker_core::evaluator::Category::Flush,
            poker_core::evaluator::Category::FullHouse,
            poker_core::evaluator::Category::FourOfAKind,
            poker_core::evaluator::Category::StraightFlush,
            poker_core::evaluator::Category::RoyalFlush,
        ] {
            seeds.push(category_name_en(c).to_string());
            seeds.push(category_name_ja(c).to_string());
        }
        seeds.push("A2345678910JQK♠♥♦♣—…·".to_string());
        seeds
    }
}

// ---------------------------------------------------------------------------
// The felt table (custom drawing)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct TableView {
    ai_cards: Option<[Card; 2]>,
    ai_revealed: bool,
    ai_folded: bool,
    ai_all_in: bool,
    ai_committed: i32,
    ai_stack: i32,
    board: Vec<Card>,
    pot: i32,
    player_cards: Option<[Card; 2]>,
    player_folded: bool,
    player_all_in: bool,
    player_committed: i32,
    player_stack: i32,
    button: usize,
    actor: Option<usize>,
    in_progress: bool,
    strength: String,
    banner: Option<String>,
    ai_label: String,
    you_label: String,
    pot_label: String,
    win_label: String,
    dealer_label: String,
    fx: Fx,
    corner_label: String,
}

const FELT: Color = Color { r: 30, g: 107, b: 52, a: 255 };
const FELT_DARK: Color = Color { r: 20, g: 74, b: 36, a: 255 };
const CARD_FACE: Color = Color { r: 250, g: 250, b: 247, a: 255 };
const CARD_BACK: Color = Color { r: 164, g: 38, b: 44, a: 255 };
const INK: Color = Color { r: 28, g: 30, b: 36, a: 255 };
const RED_INK: Color = Color { r: 190, g: 34, b: 44, a: 255 };
const PAPER: Color = Color { r: 245, g: 246, b: 240, a: 255 };
const GOLD: Color = Color { r: 245, g: 197, b: 66, a: 255 };
const DIM: Color = Color { r: 200, g: 214, b: 200, a: 220 };

/// Draw a suit symbol from painter primitives (the bundled desktop
/// fonts have no \u{2660}-\u{2667} glyphs, and a drawn suit looks the
/// same on every platform). `size` is the symbol's height.
fn draw_suit(p: &mut Painter, cx: f32, cy: f32, size: f32, suit: u8, color: Color) {
    let s = size;
    match suit {
        1 => {
            // Diamond: a square turned 45 degrees.
            p.rect_rot(cx, cy, s * 0.74, s * 0.74, 45.0, color);
        }
        2 => {
            // Heart: two circles over a downward triangle.
            p.circle(cx - s * 0.19, cy - s * 0.14, s * 0.21, color);
            p.circle(cx + s * 0.19, cy - s * 0.14, s * 0.21, color);
            p.triangle(
                (cx - s * 0.40, cy - s * 0.08),
                (cx + s * 0.40, cy - s * 0.08),
                (cx, cy + s * 0.46),
                color,
            );
        }
        3 => {
            // Spade: an upward triangle over two circles, plus a stem.
            p.triangle(
                (cx, cy - s * 0.46),
                (cx - s * 0.40, cy + s * 0.10),
                (cx + s * 0.40, cy + s * 0.10),
                color,
            );
            p.circle(cx - s * 0.19, cy + s * 0.12, s * 0.21, color);
            p.circle(cx + s * 0.19, cy + s * 0.12, s * 0.21, color);
            p.triangle(
                (cx, cy + s * 0.16),
                (cx - s * 0.14, cy + s * 0.48),
                (cx + s * 0.14, cy + s * 0.48),
                color,
            );
        }
        _ => {
            // Club: three circles plus a stem.
            p.circle(cx, cy - s * 0.20, s * 0.22, color);
            p.circle(cx - s * 0.21, cy + s * 0.12, s * 0.22, color);
            p.circle(cx + s * 0.21, cy + s * 0.12, s * 0.22, color);
            p.triangle(
                (cx, cy + s * 0.10),
                (cx - s * 0.14, cy + s * 0.48),
                (cx + s * 0.14, cy + s * 0.48),
                color,
            );
        }
    }
}

/// Draw one card centred at `cx`, with a horizontal squash factor
/// (1 = full width) for flip effects and an upward `lift` for the
/// winner highlight.
fn draw_card_c(
    p: &mut Painter,
    cx: f32,
    y: f32,
    w: f32,
    h: f32,
    card: Option<Card>,
    face_up: bool,
    dim: bool,
    scale_x: f32,
    lift: f32,
) {
    let alpha = if dim { 130 } else { 255 };
    let w2 = (w * scale_x).max(2.0);
    let x = cx - w2 / 2.0;
    let y = y - lift;
    if face_up {
        if let Some(card) = card {
            p.rect(x, y, w2, h, 10.0, Color { a: alpha, ..CARD_FACE });
            if scale_x > 0.55 {
                let ink = if is_red(card) {
                    Color { a: alpha, ..RED_INK }
                } else {
                    Color { a: alpha, ..INK }
                };
                let rank = display_rank(card);
                p.text(rank, x + 9.0 * scale_x, y + 5.0, h * 0.24, Weight::Bold, ink);
                draw_suit(p, x + 17.0 * scale_x, y + h * 0.42, h * 0.16, card / 13, ink);
                draw_suit(p, cx, y + h * 0.70, h * 0.34, card / 13, ink);
            }
            return;
        }
    }
    // Face down: a patterned back.
    p.rect(x, y, w2, h, 10.0, Color { a: alpha, ..CARD_BACK });
    if scale_x > 0.4 {
        p.outline(x + 5.0, y + 5.0, w2 - 10.0, h - 10.0, 7.0, 2.0, Color { a: alpha, ..PAPER });
    }
}

fn draw_card(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, card: Option<Card>, face_up: bool, dim: bool) {
    draw_card_c(p, x + w / 2.0, y, w, h, card, face_up, dim, 1.0, 0.0);
}

/// Flip phase for a card whose reveal starts at `t0`: returns
/// (face_up, scale_x). Before `t0` the card is still its back at
/// full width; the flip squashes through zero at the midpoint.
fn flip_state(t0: f64, now: f64) -> (bool, f32) {
    let phase = ((now - t0) / FLIP_DUR).clamp(0.0, 1.0) as f32;
    if phase >= 1.0 {
        (true, 1.0)
    } else if phase <= 0.0 {
        (false, 1.0)
    } else {
        (phase >= 0.5, (phase * std::f32::consts::PI).cos().abs())
    }
}

/// Dealing progress (0..1) for the hole card dealt `k`-th.
fn deal_progress(fx: &Fx, k: usize, now: f64) -> f32 {
    match fx.deal_at {
        None => 1.0,
        Some(d) => ((now - d - k as f64 * DEAL_STAGGER) / DEAL_DUR).clamp(0.0, 1.0) as f32,
    }
}

fn ease_out_cubic(q: f32) -> f32 {
    1.0 - (1.0 - q).powi(3)
}

/// Stable per-flight pseudo-random in [0, 1) for landing scatter.
fn hash01(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    (x % 1000) as f32 / 1000.0
}

/// A win-rate badge pill ("Win 62%" / "勝率 62%"), tinted green
/// when ahead, red when behind, plain paper in between — the same
/// integer-percent style as the web version's equity badges.
fn draw_equity_badge(p: &mut Painter, cx: f32, cy: f32, label: &str, eq: f64) {
    let pct = (eq * 100.0).round() as i32;
    let text = format!("{label} {pct}%");
    let color = if eq > 0.55 {
        Color { r: 120, g: 230, b: 150, a: 255 }
    } else if eq < 0.45 {
        Color { r: 245, g: 130, b: 120, a: 255 }
    } else {
        PAPER
    };
    let w = p.measure(&text, 22.0, Weight::Bold) + 30.0;
    let h = 38.0f32;
    p.rect(
        cx - w / 2.0,
        cy - h / 2.0,
        w,
        h,
        11.0,
        Color { r: 10, g: 12, b: 10, a: 205 },
    );
    p.text_center(&text, cx, cy, 22.0, Weight::Bold, color);
}

fn draw_chip(p: &mut Painter, cx: f32, cy: f32, r: f32, color: Color, alpha: u8) {
    p.circle(cx, cy, r, Color { a: alpha, ..PAPER });
    p.circle(cx, cy, r * 0.76, Color { a: alpha, ..color });
    p.circle(cx, cy, r * 0.30, Color { a: alpha, ..PAPER });
}

fn draw_table(p: &mut Painter, rect: Rect, v: &TableView) {
    let now = p.time;
    // Felt.
    p.rect(rect.x + 4.0, rect.y + 4.0, rect.w - 8.0, rect.h - 8.0, 36.0, FELT_DARK);
    p.rect(rect.x + 14.0, rect.y + 14.0, rect.w - 28.0, rect.h - 28.0, 28.0, FELT);

    let cx = rect.x + rect.w / 2.0;
    let h = rect.h;
    // Card size follows the table height so 640x480 and 1024x768 both fit.
    let card_h = (h * 0.235).clamp(74.0, 132.0);
    let card_w = card_h * 0.72;
    let gap = 12.0f32;
    let pair_w = card_w * 2.0 + gap;

    let ai_y = rect.y + h * 0.085;
    let board_w = card_w * 5.0 + gap * 4.0;
    let board_y = rect.y + h / 2.0 - card_h / 2.0;
    let pl_y = rect.y + h - card_h - h * 0.115;

    // Anchors for chip flights and labels.
    let ai_anchor = (cx, ai_y + card_h / 2.0);
    let pl_anchor = (cx, pl_y + card_h / 2.0);
    let pile_x = cx - board_w / 2.0;
    let pile_base = board_y + card_h + 30.0;
    let pot_anchor = (pile_x + 54.0, board_y + card_h + 12.0);
    let anchor_pos = |a: Anchor| match a {
        Anchor::Ai => ai_anchor,
        Anchor::Human => pl_anchor,
        Anchor::Pot => pot_anchor,
    };
    // The deck the hole cards fly out of: just right of the board.
    let deck_pos = (cx + board_w / 2.0 + card_w * 0.8, board_y + card_h / 2.0);

    // The winner highlight is live once the banner is.
    let hl = v
        .fx
        .highlight_at
        .map(|t| now >= t)
        .unwrap_or(false)
        && !v.fx.win_cards.is_empty();
    let is_win = |c: Card| hl && v.fx.win_cards.contains(&c);
    let loser_dim = |c: Card| hl && !v.fx.win_cards.contains(&c);

    p.text(&v.corner_label, rect.x + 34.0, rect.y + 24.0, 20.0, Weight::Regular, DIM);

    // --- AI (top) ---
    p.text_center(
        &format!("{}   {}", v.ai_label, v.ai_stack),
        cx,
        rect.y + h * 0.045,
        26.0,
        Weight::Bold,
        PAPER,
    );
    if let Some(cards) = v.ai_cards {
        for (i, &card) in cards.iter().enumerate() {
            let slot_cx = cx - pair_w / 2.0 + i as f32 * (card_w + gap) + card_w / 2.0;
            // Face state: the showdown flip, once it is time.
            let (face, scale) = if v.ai_revealed {
                match v.fx.ai_reveal_at {
                    Some(t0) => flip_state(t0 + i as f64 * 0.15, now),
                    None => (true, 1.0),
                }
            } else {
                (false, 1.0)
            };
            // Dealing flight (cards 1 and 3 off the deck).
            let q = deal_progress(&v.fx, 1 + i * 2, now);
            if q <= 0.0 {
                continue;
            }
            let e = ease_out_cubic(q);
            let x = deck_pos.0 + (slot_cx - deck_pos.0) * e;
            let y = ai_y + (deck_pos.1 - card_h / 2.0 - ai_y) * (1.0 - e) - (q * std::f32::consts::PI).sin() * 10.0;
            let lift = if is_win(card) { 6.0 } else { 0.0 };
            draw_card_c(p, x, y, card_w, card_h, Some(card), face, v.ai_folded || loser_dim(card), scale, lift);
            if is_win(card) && q >= 1.0 {
                p.outline(x - card_w / 2.0 - 3.0, ai_y - 3.0 - lift, card_w + 6.0, card_h + 6.0, 12.0, 3.5, GOLD);
            }
        }
        if v.actor == Some(AI) && v.in_progress {
            p.outline(cx - pair_w / 2.0 - 6.0, ai_y - 6.0, pair_w + 12.0, card_h + 12.0, 12.0, 3.0, GOLD);
        }
        if v.button == AI {
            p.circle(cx + pair_w / 2.0 + 30.0, ai_y + card_h / 2.0, 17.0, PAPER);
            p.text_center(&v.dealer_label, cx + pair_w / 2.0 + 30.0, ai_y + card_h / 2.0, 22.0, Weight::Bold, INK);
        }
        let under_ai = ai_y + card_h + 20.0;
        if v.ai_all_in && v.in_progress {
            p.text_center("ALL-IN", cx, under_ai, 22.0, Weight::Bold, GOLD);
        } else if v.ai_committed > 0 {
            p.text_center(&format!("{}", v.ai_committed), cx, under_ai, 24.0, Weight::Bold, GOLD);
        }
    }

    // --- Board + pot (middle) ---
    for i in 0..5 {
        let x = cx - board_w / 2.0 + i as f32 * (card_w + gap);
        let slot_cx = x + card_w / 2.0;
        if i < v.board.len() {
            let card = v.board[i];
            match v.fx.board_reveal[i] {
                Some(t0) if now < t0 => {
                    // Still face down in the deck (runout staging).
                    p.outline(x, board_y, card_w, card_h, 10.0, 2.0, DIM);
                }
                Some(t0) => {
                    let (face, scale) = flip_state(t0, now);
                    let lift = if is_win(card) { 6.0 } else { 0.0 };
                    draw_card_c(p, slot_cx, board_y, card_w, card_h, Some(card), face, loser_dim(card), scale, lift);
                    if is_win(card) && scale >= 1.0 {
                        p.outline(x - 3.0, board_y - 3.0 - lift, card_w + 6.0, card_h + 6.0, 12.0, 3.5, GOLD);
                    }
                }
                None => {
                    draw_card(p, x, board_y, card_w, card_h, Some(card), true, loser_dim(card));
                }
            }
        } else {
            p.outline(x, board_y, card_w, card_h, 10.0, 2.0, DIM);
        }
    }

    // The displayed pot lags by the chips still in the air; after the
    // hand it stays until the winner flights have carried it away.
    let in_flight: i32 = v
        .fx
        .flights
        .iter()
        .filter(|f| f.to == Anchor::Pot && now < f.start + f.dur)
        .map(|f| f.amount)
        .sum();
    let pot_show = if v.in_progress {
        (v.pot - in_flight).max(0)
    } else if now < v.fx.pot_until {
        v.fx.end_pot
    } else {
        0
    };
    p.text_mid(
        &format!("{} {}", v.pot_label, pot_show),
        rect.x + 36.0,
        board_y + card_h / 2.0,
        28.0,
        Weight::Bold,
        PAPER,
    );
    // The pot pile under the pot label.
    for (si, (chips, color)) in pot_pile(pot_show).iter().enumerate() {
        let sx = pile_x + si as f32 * 27.0;
        for level in 0..*chips {
            draw_chip(p, sx, pile_base - level as f32 * 5.5, 12.0, *color, 255);
        }
    }

    // --- Player (bottom) ---
    if let Some(cards) = v.player_cards {
        for (i, &card) in cards.iter().enumerate() {
            let slot_cx = cx - pair_w / 2.0 + i as f32 * (card_w + gap) + card_w / 2.0;
            let q = deal_progress(&v.fx, i * 2, now);
            if q <= 0.0 {
                continue;
            }
            let e = ease_out_cubic(q);
            let x = deck_pos.0 + (slot_cx - deck_pos.0) * e;
            let y = pl_y + (deck_pos.1 - card_h / 2.0 - pl_y) * (1.0 - e) - (q * std::f32::consts::PI).sin() * 10.0;
            let lift = if is_win(card) { 6.0 } else { 0.0 };
            draw_card_c(p, x, y, card_w, card_h, Some(card), true, v.player_folded || loser_dim(card), 1.0, lift);
            if is_win(card) && q >= 1.0 {
                p.outline(x - card_w / 2.0 - 3.0, pl_y - 3.0 - lift, card_w + 6.0, card_h + 6.0, 12.0, 3.5, GOLD);
            }
        }
        if v.actor == Some(HUMAN) && v.in_progress {
            let pulse_a = 200.0 + 55.0 * (now * 4.0).sin() as f32;
            p.outline(
                cx - pair_w / 2.0 - 6.0,
                pl_y - 6.0,
                pair_w + 12.0,
                card_h + 12.0,
                12.0,
                3.0,
                Color { a: pulse_a.clamp(0.0, 255.0) as u8, ..GOLD },
            );
        }
        if v.button == HUMAN {
            p.circle(cx + pair_w / 2.0 + 30.0, pl_y + card_h / 2.0, 17.0, PAPER);
            p.text_center(&v.dealer_label, cx + pair_w / 2.0 + 30.0, pl_y + card_h / 2.0, 22.0, Weight::Bold, INK);
        }
        let above_pl = pl_y - 22.0;
        if v.player_all_in && v.in_progress {
            p.text_center("ALL-IN", cx, above_pl, 22.0, Weight::Bold, GOLD);
        } else if v.player_committed > 0 {
            p.text_center(&format!("{}", v.player_committed), cx, above_pl, 24.0, Weight::Bold, GOLD);
        }
    }
    let label = if v.strength.is_empty() {
        format!("{}   {}", v.you_label, v.player_stack)
    } else {
        format!("{}   {}   {}", v.you_label, v.player_stack, v.strength)
    };
    p.text_center(&label, cx, pl_y + card_h + h * 0.052, 26.0, Weight::Bold, PAPER);

    // --- Equity badges ---
    // While the hand is live only the player's badge shows, computed
    // against a random hand (the AI's cards stay hidden). At
    // showdown both seats get a badge against the actual hands,
    // keyed by how many board cards have landed so far, so a staged
    // runout updates them card by card.
    let visible_board = (0..5)
        .filter(|&i| i < v.board.len() && v.fx.board_reveal[i].map_or(true, |t0| now >= t0))
        .count();
    let (player_eq, ai_eq): (Option<f64>, Option<f64>) = if v.in_progress {
        (v.fx.live_eq, None)
    } else if v.ai_revealed {
        match v.fx.showdown_eq[visible_board] {
            Some((h, a)) => (Some(h), Some(a)),
            None => (None, None),
        }
    } else {
        (None, None)
    };
    // Right of the cards: the left side belongs to the pot pile,
    // and the offset clears the dealer button when it sits there.
    let badge_x = cx + pair_w / 2.0 + 102.0;
    if let Some(eq) = player_eq {
        draw_equity_badge(p, badge_x, pl_y + card_h / 2.0, &v.win_label, eq);
    }
    if let Some(eq) = ai_eq {
        draw_equity_badge(p, badge_x, ai_y + card_h / 2.0, &v.win_label, eq);
    }

    // --- Chip flights ---
    for f in &v.fx.flights {
        let q = ((now - f.start) / f.dur) as f32;
        if !(0.0..=1.0).contains(&q) {
            continue;
        }
        let (x1, y1) = anchor_pos(f.from);
        let (x2, y2) = anchor_pos(f.to);
        let jx = (hash01(f.seed) - 0.5) * 28.0;
        let jy = (hash01(f.seed.wrapping_mul(7) + 1) - 0.5) * 16.0;
        let (ex, ey) = (x2 + jx, y2 + jy);
        let dist = ((ex - x1).powi(2) + (ey - y1).powi(2)).sqrt();
        let ctrl = ((x1 + ex) / 2.0, (y1 + ey) / 2.0 - (40.0 + dist * 0.18));
        let e = ease_out_cubic(q);
        let bx = (1.0 - e).powi(2) * x1 + 2.0 * (1.0 - e) * e * ctrl.0 + e * e * ex;
        let by = (1.0 - e).powi(2) * y1 + 2.0 * (1.0 - e) * e * ctrl.1 + e * e * ey;
        let shrink = 1.0 - 0.4 * ((q - 0.75) / 0.25).clamp(0.0, 1.0);
        let fade = 1.0 - 0.75 * ((q - 0.85) / 0.15).clamp(0.0, 1.0);
        let color = CHIP_COLORS[(f.seed as usize) % CHIP_COLORS.len()];
        draw_chip(p, bx, by, 11.0 * shrink, color, (255.0 * fade) as u8);
    }

    // --- Action label over the acting seat ---
    if let Some(l) = &v.fx.label {
        let age = now - l.at;
        if (0.0..LABEL_DUR).contains(&age) {
            let alpha = if age < 1.1 {
                255.0
            } else {
                255.0 * (1.0 - (age - 1.1) / (LABEL_DUR - 1.1))
            };
            let (sx, sy) = if l.seat == AI { ai_anchor } else { pl_anchor };
            let rise = (age as f32 * 8.0).min(14.0);
            let w = p.measure(&l.text, 27.0, Weight::Bold) + 36.0;
            let hh = 44.0f32;
            p.rect(
                sx - w / 2.0,
                sy - hh / 2.0 - rise,
                w,
                hh,
                12.0,
                Color { r: 10, g: 12, b: 10, a: (alpha * 0.78) as u8 },
            );
            p.text_center(
                &l.text,
                sx,
                sy - rise,
                27.0,
                Weight::Bold,
                Color { a: alpha as u8, ..l.color },
            );
        }
    }

    // --- Result banner ---
    if let Some(banner) = &v.banner {
        let bw = (p.measure(banner, 36.0, Weight::Bold) + 72.0).clamp(280.0, rect.w * 0.92);
        let bh = 92.0f32;
        let bx = cx - bw / 2.0;
        let by = rect.y + h / 2.0 - bh / 2.0;
        p.rect(bx, by, bw, bh, 18.0, Color { r: 12, g: 16, b: 12, a: 225 });
        p.outline(bx, by, bw, bh, 18.0, 2.0, GOLD);
        p.text_center(banner, cx, by + bh / 2.0, 36.0, Weight::Bold, PAPER);
    }
}

fn main() {
    rayui::run(PokerApp::new());
}
