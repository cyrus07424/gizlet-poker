# Heads-Up Poker — Texas Hold'em

Launch it and you are already seated. Heads-Up Poker is a 1 vs 1
No-Limit Texas Hold'em game against a single AI opponent: no menus, no name
entry, no lobby. The first hand is dealt the moment the game starts,
and the next one follows automatically.

## How to play

- Blinds are 10/20 and both players start with 1000 chips. You are
  the button in the first hand; the button alternates after that.
- On your turn, choose **Fold**, **Check** or **Call**, or open the
  **Raise** menu and pick a preset: Min, Pot, or All-in.
- When either stack drops below the big blind it is topped back up
  to 1000 automatically (auto-rebuy), so the game never ends — play
  for as long as you like.

## Features

- **A real opponent.** The AI estimates its equity with Monte Carlo
  simulation, plays pot odds, raises for value, bluffs now and then,
  and adjusts to how you have been playing.
- **Win-rate badges.** A badge by your cards shows your current
  winning percentage on every street. At showdown, both seats show
  the exact odds the hands had against each other, updating as each
  card of an all-in runout lands.
- **A table that shows the game.** Cards are dealt in one at a time,
  board cards flip over, chips fly to the pot and then to the
  winner, the pot grows as a pile of chips, every action is labelled
  at the seat, and the winner's best five cards light up at
  showdown.
- **Sound effects.** Short synthesized sounds for the deal, card
  flips, chips, and a win. Press Y to turn them on or off.

## Controls

- **D-pad** — move focus between actions
- **A** — confirm the focused action
- **B** — back (closes the raise menu)
- **Y** — toggle sound on/off

## Tips

- The win-rate badge is your equity against a random hand, not a
  promise: position and the size of the pot still matter.
- Watch how the AI's habits change over a session — it is watching
  yours too.

## Credits

Written in Rust with raylib and rayui for Gizlet OS. Heads-Up Poker
is a port of the author's web poker game, reduced to its heads-up essence.
MIT licensed; the icon and cover art are drawn programmatically
with Python/PIL, and the sound effects are synthesized in code — no
third-party assets.
