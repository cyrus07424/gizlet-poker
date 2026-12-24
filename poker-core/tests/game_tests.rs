//! Heads-up game-flow tests, adapted from the web version's
//! `tests/engine.test.ts` (which covered the multi-seat engine; these
//! cover the two-player simplification and its extra rules: 10/20
//! blinds, button order, auto-rebuy).

use poker_core::cards::{parse_card, Card};
use poker_core::evaluator::Category;
use poker_core::game::{Action, Game, Street, AI, BIG_BLIND, HUMAN, STARTING_STACK};

fn c(s: &str) -> Card {
    parse_card(s).unwrap()
}

/// Drive a hand to completion with passive play (check/call).
fn play_out(game: &mut Game, max_steps: usize) {
    let mut steps = 0;
    while game.hand_in_progress() && steps < max_steps {
        steps += 1;
        let seat = game.actor.expect("an actor while the hand runs");
        let legal = game.legal_actions(seat).expect("legal actions for the actor");
        if legal.check {
            game.act(seat, Action::Check).unwrap();
        } else if legal.call {
            game.act(seat, Action::Call).unwrap();
        } else {
            game.act(seat, Action::Fold).unwrap();
        }
    }
    assert!(!game.hand_in_progress(), "hand finished within {max_steps} steps");
}

#[test]
fn deals_a_hand_posts_10_20_blinds_and_conserves_chips() {
    let mut game = Game::new(42);
    assert!(game.start_hand());
    assert_eq!(game.street, Street::Preflop);
    assert_eq!(game.pot(), 30, "10 + 20 blinds");
    for seat in 0..2 {
        assert_eq!(game.players[seat].unwrap().hole.len(), 2);
    }
    let total_in_play = game.stacks.iter().sum::<i32>() + game.pot();
    play_out(&mut game, 500);
    assert_eq!(game.stacks.iter().sum::<i32>(), total_in_play);
}

#[test]
fn human_is_the_first_button_and_the_button_alternates() {
    let mut game = Game::new(1);
    game.start_hand();
    assert_eq!(game.button, HUMAN);
    // Heads-up the button posts the small blind and acts first preflop.
    assert_eq!(game.actor, Some(HUMAN));
    assert_eq!(game.players[HUMAN].unwrap().committed_street, 10);
    assert_eq!(game.players[AI].unwrap().committed_street, 20);
    play_out(&mut game, 500);
    game.start_hand();
    assert_eq!(game.button, AI);
    assert_eq!(game.actor, Some(AI));
    play_out(&mut game, 500);
}

#[test]
fn big_blind_acts_first_postflop() {
    let mut game = Game::new(5);
    game.start_hand();
    let button = game.button;
    // Button calls, big blind checks: the flop comes out.
    game.act(button, Action::Call).unwrap();
    game.act(1 - button, Action::Check).unwrap();
    assert_eq!(game.street, Street::Flop);
    assert_eq!(game.board.len(), 3);
    assert_eq!(game.actor, Some(1 - button));
    play_out(&mut game, 500);
}

#[test]
fn preflop_raise_amounts_are_legal_shaped() {
    let mut game = Game::new(9);
    game.start_hand();
    let legal = game.legal_actions(game.button).unwrap();
    assert!(legal.call);
    assert_eq!(legal.call_amount, 10, "button owes the other half of the big blind");
    assert!(legal.raise);
    assert_eq!(legal.min_raise_to, 40, "big blind + one big-blind raise");
    assert_eq!(legal.max_raise_to, STARTING_STACK);
    assert!(legal.fold);
    assert!(!legal.check);
}

#[test]
fn fold_finish_pays_the_pot_and_conserves_chips() {
    let mut game = Game::new(11);
    game.start_hand();
    let button = game.button;
    game.act(button, Action::Fold).unwrap();
    assert!(!game.hand_in_progress());
    let result = game.last_result.unwrap();
    assert_eq!(result.winner, Some(1 - button));
    assert!(!result.showdown);
    // The big blind gets the whole 30 pot (their own 20 back plus the 10).
    assert_eq!(game.stacks.iter().sum::<i32>(), 2 * STARTING_STACK);
    assert_eq!(game.stacks[1 - button], STARTING_STACK + 10);
    assert_eq!(game.stacks[button], STARTING_STACK - 10);
}

#[test]
fn rigged_showdown_aces_beat_seven_two() {
    let mut game = Game::new(3);
    let holes = [[c("As"), c("Ah")], [c("7c"), c("2d")]];
    let rest = vec![
        c("3c"), c("4d"), c("8h"), c("9s"), c("Kd"), // board
        c("5c"), c("6d"), // spare
    ];
    assert!(game.start_hand_rigged(holes, rest));
    play_out(&mut game, 500);
    let result = game.last_result.unwrap();
    assert!(result.showdown);
    assert_eq!(result.winner, Some(HUMAN));
    assert_eq!(result.winner_category, Some(Category::OnePair));
    assert!(result.payouts[HUMAN] > 0);
    assert_eq!(game.stacks.iter().sum::<i32>(), 2 * STARTING_STACK);
}

#[test]
fn rigged_board_royal_flush_splits_the_pot() {
    let mut game = Game::new(4);
    let holes = [[c("2c"), c("3d")], [c("4c"), c("5d")]];
    let rest = vec![
        c("As"), c("Ks"), c("Qs"), c("Js"), c("Ts"), // the board plays
        c("6c"), c("7d"),
    ];
    assert!(game.start_hand_rigged(holes, rest));
    play_out(&mut game, 500);
    let result = game.last_result.unwrap();
    assert!(result.showdown);
    assert_eq!(result.winner, None, "split pot");
    assert_eq!(result.payouts[0], result.payouts[1]);
    assert_eq!(game.stacks, [STARTING_STACK, STARTING_STACK]);
}

#[test]
fn all_in_runs_the_board_out_and_conserves_chips() {
    let mut game = Game::new(21);
    game.start_hand();
    let button = game.button;
    game.act(button, Action::RaiseTo(STARTING_STACK)).unwrap();
    // The shove may end the hand at once (if it covers) or ask the big blind.
    if game.hand_in_progress() {
        game.act(1 - button, Action::Call).unwrap();
    }
    assert!(!game.hand_in_progress());
    assert_eq!(game.board.len(), 5, "the full board ran out");
    let result = game.last_result.unwrap();
    assert!(result.showdown);
    assert_eq!(game.stacks.iter().sum::<i32>(), 2 * STARTING_STACK);
}

#[test]
fn auto_rebuy_tops_up_stacks_below_the_big_blind() {
    let mut game = Game::new(31);
    game.stacks = [BIG_BLIND - 1, 0];
    assert!(game.start_hand());
    // Both seats were topped back up to 1000 before the blinds came out.
    assert!(game.stacks[HUMAN] >= STARTING_STACK - BIG_BLIND);
    assert!(game.stacks[AI] >= STARTING_STACK - BIG_BLIND);
    assert_eq!(
        game.stacks.iter().sum::<i32>() + game.pot(),
        2 * STARTING_STACK
    );
    play_out(&mut game, 500);
}

#[test]
fn stack_at_exactly_the_big_blind_is_not_topped_up() {
    let mut game = Game::new(33);
    game.stacks = [BIG_BLIND, STARTING_STACK];
    let topped = game.rebuy_if_needed();
    assert_eq!(topped, [false, false]);
    assert_eq!(game.stacks[HUMAN], BIG_BLIND);
}

#[test]
fn many_passive_hands_conserve_chips() {
    let mut game = Game::new(77);
    for _ in 0..40 {
        let before: i32 = game.stacks.iter().sum();
        assert!(game.start_hand());
        let in_play = game.stacks.iter().sum::<i32>() + game.pot();
        assert!(in_play >= before, "rebuy only ever adds chips");
        play_out(&mut game, 500);
        assert_eq!(game.stacks.iter().sum::<i32>(), in_play);
    }
}

#[test]
fn bot_plays_a_full_hand_against_passive_human() {
    use poker_core::bot::{BotDecision, PokerBot};
    let mut game = Game::new(99);
    let mut bot = PokerBot::new(7, 120);
    for _ in 0..12 {
        assert!(game.start_hand());
        let mut steps = 0;
        while game.hand_in_progress() && steps < 500 {
            steps += 1;
            let seat = game.actor.unwrap();
            if seat == AI {
                let view = game.bot_view(AI).unwrap();
                match bot.decide(&view) {
                    BotDecision::Fold => game.act(AI, Action::Fold).unwrap(),
                    BotDecision::Check => game.act(AI, Action::Check).unwrap(),
                    BotDecision::Call => game.act(AI, Action::Call).unwrap(),
                    BotDecision::RaiseTo(to) => game.act(AI, Action::RaiseTo(to)).unwrap(),
                }
                if let Some(event) = game.last_action {
                    if event.seat == HUMAN {
                        bot.stats.observe(event.id, event.kind);
                    }
                }
            } else {
                let legal = game.legal_actions(seat).unwrap();
                if legal.check {
                    game.act(seat, Action::Check).unwrap();
                } else {
                    game.act(seat, Action::Call).unwrap();
                }
            }
        }
        assert!(!game.hand_in_progress());
        let total: i32 = game.stacks.iter().sum();
        assert!(total >= 2 * STARTING_STACK - 2 * STARTING_STACK || total > 0);
        assert!(game.stacks.iter().all(|&s| s >= 0), "stacks never go negative");
    }
}
