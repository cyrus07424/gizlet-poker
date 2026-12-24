//! Poker for Gizlet OS: heads-up Texas Hold'em against one AI.
//!
//! The app is a thin rayui shell over `poker-core`: the felt table is
//! one custom-drawn element (cards, board, pot), the actions are
//! ordinary rayui buttons (so D-pad focus, the hint bar, the player's
//! key mapping and the A/B swap all come from rayui /
//! gizlet-device-input), and `tick` drives the AI's thinking pause,
//! the showdown pause and the automatic next hand. Launching the app
//! seats you immediately: the first hand is dealt on the first tick.

use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use poker_core::bot::{BotDecision, PokerBot};
use poker_core::cards::{display_rank, is_red, Card};
use poker_core::evaluator::{category_name_en, category_name_ja, current_hand_category};
use poker_core::game::{Action, Game, Street, AI, HUMAN};
use raylib_sys::Color;
use rayui::prelude::*;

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
};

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
}

impl PokerApp {
    fn new() -> PokerApp {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| (d.as_nanos() & 0xffff_ffff) as u32)
            .unwrap_or(0x3655);
        PokerApp {
            game: Game::new(seed),
            bot: PokerBot::new(seed ^ 0x9e37_79b9, 500),
            started: false,
            pending: None,
            mode: Mode::Play,
            lang: Lang::from_env(),
            notice: String::new(),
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

    /// After any action: schedule whatever comes next (the AI's move,
    /// or the next hand after the showdown pause).
    fn schedule(&mut self, now: f64) {
        if !self.game.hand_in_progress() {
            self.pending = Some((Pending::NextHand, now + 3.0));
        } else if self.game.actor == Some(AI) {
            self.pending = Some((Pending::AiAct, now + 0.9));
        } else {
            self.pending = None;
        }
    }

    fn start_next_hand(&mut self, now: f64) {
        let topped = self.game.rebuy_if_needed();
        self.game.start_hand();
        self.mode = Mode::Play;
        if topped[HUMAN] {
            self.notice = self.texts().rebuy.to_string();
        }
        self.schedule(now);
    }

    fn human_act(&mut self, action: Action, now: f64) {
        if self.game.act(HUMAN, action).is_ok() {
            if let Some(event) = self.game.last_action {
                if event.seat == HUMAN {
                    self.bot.stats.observe(event.id, event.kind);
                }
            }
            self.mode = Mode::Play;
            self.schedule(now);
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
        self.schedule(now);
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
            banner: self.banner_text(),
            ai_label: t.ai.to_string(),
            you_label: t.you.to_string(),
            pot_label: t.pot.to_string(),
            dealer_label: t.dealer.to_string(),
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
        if !self.notice.is_empty() {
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
        page("Poker")
            .body(
                column([
                    table,
                    row([text(self.notice_text()).text_align(Align::Center).fill_width()])
                        .height(Size::Fixed(30.0)),
                    self.action_row(),
                ])
                .gap(6.0)
                .fill(),
            )
            .on_back(Msg::Back)
            .into()
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx) {
        let now = cx.now;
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
        }
    }

    fn tick(&mut self, cx: &mut Cx) -> bool {
        let now = cx.now;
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
        false
    }

    fn title(&self) -> String {
        "Poker".into()
    }

    fn seed_text(&self) -> Vec<String> {
        let mut seeds: Vec<String> = Vec::new();
        for t in [&EN, &JA] {
            for s in [
                t.ai, t.you, t.pot, t.hand, t.fold, t.check, t.call, t.raise, t.min, t.pot_raise,
                t.all_in, t.cancel, t.ai_thinking, t.you_win, t.ai_wins, t.split_pot, t.ai_folded,
                t.you_folded, t.rebuy,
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
    dealer_label: String,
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

fn draw_card(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, card: Option<Card>, face_up: bool, dim: bool) {
    let alpha = if dim { 130 } else { 255 };
    if face_up {
        if let Some(card) = card {
            p.rect(x, y, w, h, 10.0, Color { a: alpha, ..CARD_FACE });
            let ink = if is_red(card) {
                Color { a: alpha, ..RED_INK }
            } else {
                Color { a: alpha, ..INK }
            };
            let rank = display_rank(card);
            p.text(rank, x + 9.0, y + 5.0, h * 0.24, Weight::Bold, ink);
            draw_suit(p, x + 17.0, y + h * 0.42, h * 0.16, card / 13, ink);
            draw_suit(p, x + w / 2.0, y + h * 0.70, h * 0.34, card / 13, ink);
            return;
        }
    }
    // Face down: a patterned back.
    p.rect(x, y, w, h, 10.0, Color { a: alpha, ..CARD_BACK });
    p.outline(x + 5.0, y + 5.0, w - 10.0, h - 10.0, 7.0, 2.0, Color { a: alpha, ..PAPER });
}

fn draw_table(p: &mut Painter, rect: Rect, v: &TableView) {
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

    p.text(&v.corner_label, rect.x + 34.0, rect.y + 24.0, 20.0, Weight::Regular, DIM);

    // --- AI (top) ---
    let ai_y = rect.y + h * 0.085;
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
            let x = cx - pair_w / 2.0 + i as f32 * (card_w + gap);
            draw_card(p, x, ai_y, card_w, card_h, Some(card), v.ai_revealed, v.ai_folded);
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
    let board_w = card_w * 5.0 + gap * 4.0;
    let board_y = rect.y + h / 2.0 - card_h / 2.0;
    for i in 0..5 {
        let x = cx - board_w / 2.0 + i as f32 * (card_w + gap);
        if i < v.board.len() {
            draw_card(p, x, board_y, card_w, card_h, Some(v.board[i]), true, false);
        } else {
            p.outline(x, board_y, card_w, card_h, 10.0, 2.0, DIM);
        }
    }
    p.text_mid(
        &format!("{} {}", v.pot_label, v.pot),
        rect.x + 36.0,
        board_y + card_h / 2.0,
        28.0,
        Weight::Bold,
        PAPER,
    );

    // --- Player (bottom) ---
    let pl_y = rect.y + h - card_h - h * 0.115;
    if let Some(cards) = v.player_cards {
        for (i, &card) in cards.iter().enumerate() {
            let x = cx - pair_w / 2.0 + i as f32 * (card_w + gap);
            draw_card(p, x, pl_y, card_w, card_h, Some(card), true, v.player_folded);
        }
        if v.actor == Some(HUMAN) && v.in_progress {
            p.outline(cx - pair_w / 2.0 - 6.0, pl_y - 6.0, pair_w + 12.0, card_h + 12.0, 12.0, 3.0, GOLD);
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
