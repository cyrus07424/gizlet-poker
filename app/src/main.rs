//! Poker for Gizlet OS: heads-up Texas Hold'em against one AI.
//! Scaffold: the table UI lands in a later commit.

use rayui::prelude::*;

#[derive(Default)]
struct PokerApp;

#[derive(Clone)]
enum Msg {}

impl App for PokerApp {
    type Msg = Msg;

    fn view(&self) -> Element<Msg> {
        page("Poker")
            .body(
                column([text("Texas Hold'em").style(Type::Display)])
                    .center()
                    .fill(),
            )
            .into()
    }

    fn update(&mut self, _msg: Msg, _cx: &mut Cx) {}

    fn title(&self) -> String {
        "Poker".into()
    }
}

fn main() {
    rayui::run(PokerApp);
}
