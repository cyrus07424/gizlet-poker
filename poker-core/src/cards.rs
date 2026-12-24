//! Card encoding and a small seedable PRNG, ported from the web version's
//! `src/server/cards.ts`.
//!
//! Card id = suit * 13 + rankIndex (rankIndex 0 = '2', 12 = 'A');
//! suits 0=c, 1=d, 2=h, 3=s.

pub type Card = u8;

pub const RANKS: &[u8; 13] = b"23456789TJQKA";
pub const SUITS: &[u8; 4] = b"cdhs";

/// Parse a two-character card string such as "As" or "Td".
pub fn parse_card(value: &str) -> Result<Card, String> {
    let bytes = value.as_bytes();
    if bytes.len() != 2 {
        return Err(format!("Invalid card: {value}"));
    }
    let rank = RANKS
        .iter()
        .position(|&r| r == bytes[0].to_ascii_uppercase())
        .ok_or_else(|| format!("Invalid card: {value}"))?;
    let suit = SUITS
        .iter()
        .position(|&s| s == bytes[1].to_ascii_lowercase())
        .ok_or_else(|| format!("Invalid card: {value}"))?;
    Ok((suit * 13 + rank) as Card)
}

/// Internal two-character form ("Ts" for the ten of spades). Display code
/// should use [`display_rank`] so players see "10", never "T".
pub fn format_card(card: Card) -> String {
    assert!(card < 52, "Invalid card index");
    let rank = RANKS[(card % 13) as usize] as char;
    let suit = SUITS[(card / 13) as usize] as char;
    format!("{rank}{suit}")
}

/// Rank label for display: "2".."9", "10", "J", "Q", "K", "A".
pub fn display_rank(card: Card) -> &'static str {
    match card % 13 {
        0 => "2",
        1 => "3",
        2 => "4",
        3 => "5",
        4 => "6",
        5 => "7",
        6 => "8",
        7 => "9",
        8 => "10",
        9 => "J",
        10 => "Q",
        11 => "K",
        _ => "A",
    }
}

/// Suit as a Unicode symbol: ♣ ♦ ♥ ♠.
pub fn suit_symbol(card: Card) -> char {
    match card / 13 {
        0 => '♣',
        1 => '♦',
        2 => '♥',
        _ => '♠',
    }
}

/// Hearts and diamonds are the red suits.
pub fn is_red(card: Card) -> bool {
    matches!(card / 13, 1 | 2)
}

/// Rank value 2..=14 (ace high).
pub fn rank_value(card: Card) -> u8 {
    (card % 13) + 2
}

pub fn validate_distinct(cards: &[Card]) -> Result<(), String> {
    let mut seen = [false; 52];
    for &card in cards {
        if card >= 52 || seen[card as usize] {
            return Err("Invalid or duplicate card".to_string());
        }
        seen[card as usize] = true;
    }
    Ok(())
}

/// mulberry32: small seedable PRNG so simulations and shuffles are
/// reproducible in tests (same algorithm as the web version).
#[derive(Debug, Clone)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng { state: seed }
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut a = self.state;
        a = a.wrapping_add(0x6D2B_79F5);
        self.state = a;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        (t ^ (t >> 14)) >> 0
    }

    /// Uniform float in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        self.next_u32() as f64 / 4294967296.0
    }

    /// Uniform integer in [0, n).
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_f64() * n as f64) as usize
    }
}

/// A freshly shuffled 52-card deck (Fisher-Yates, driven by `rng`).
pub fn shuffled_deck(rng: &mut Rng) -> Vec<Card> {
    let mut deck: Vec<Card> = (0..52).collect();
    for i in (1..deck.len()).rev() {
        let j = rng.below(i + 1);
        deck.swap(i, j);
    }
    deck
}
