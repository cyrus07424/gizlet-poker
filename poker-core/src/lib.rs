//! poker-core: heads-up Texas Hold'em logic for the Gizlet poker app.
//!
//! Ported from the TypeScript server of the user's web poker game
//! (`cards.ts`, `evaluator.ts`, `bot.ts`, `engine.ts`) and simplified
//! for 1 vs 1 play against one AI. Nothing in this crate depends on
//! raylib or any UI: it is fully unit-testable on a desktop.

pub mod bot;
pub mod cards;
pub mod equity;
pub mod evaluator;
pub mod game;
