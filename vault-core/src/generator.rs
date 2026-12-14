use rand::seq::{IndexedRandom, SliceRandom};

use crate::error::{Result, VaultError};

pub struct PasswordOptions {
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
    /// Excludes easy mistakable characters (I, l, 1, O, 0, o)
    pub avoid_ambiguous: bool
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 20,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            avoid_ambiguous: false,
        }
    }
}

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.?";
const AMBIGUOUS: &str = "Il1O0o";

pub fn generate(opts: &PasswordOptions) -> Result<String> {
    // Collect Characterclasses
    let mut classes: Vec<Vec<char>> = Vec::new();
    let candidates = [
        (opts.lowercase, LOWER),
        (opts.uppercase, UPPER),
        (opts.digits, DIGITS),
        (opts.symbols, SYMBOLS),
    ];
    for (enabled, set) in candidates {
        if !enabled {
            continue;
        }
        let chars: Vec<char> = set
            .chars()
            .filter(|c| !(opts.avoid_ambiguous && AMBIGUOUS.contains(*c)))
            .collect();
        if !chars.is_empty() {
            classes.push(chars);
        }
    }

    if classes.is_empty() {
        return Err(VaultError::InvalidOptions("At least one Characterclass needed"));
    }
    if opts.length < classes.len() || opts.length > 256 {
        return Err(VaultError::InvalidOptions("Invalid Password length"));
    }

    let mut rng = rand::rng();
    let mut result: Vec<char> = Vec::with_capacity(opts.length);

    // For each chosen class at least one character is guranteed
    for class in &classes {
        result.push(*class.choose(&mut rng).unwrap());
    }

    // Fill rest with all allowed characters
    let all: Vec<char> = classes.concat();
    while result.len() < opts.length {
        result.push(*all.choose(&mut rng).unwrap());
    }

    // Shuffle, so the guranteed characters are not in front
    result.shuffle(&mut rng);
    Ok(result.into_iter().collect())
}