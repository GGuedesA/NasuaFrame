use std::collections::{BTreeMap, HashMap};

use crate::model::{Item, Order, OrderType};

pub const MIN_SCORE: f32 = 0.8;

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub line: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

const NO_DUCATS: &[&str] = &[
    "Ayatan Amber Star",
    "Fass",
    "Jahu",
    "Khra",
    "Lohk",
    "Netra",
    "Ris",
    "Vome",
    "Xata",
];

pub fn is_relic_reward(item: &Item) -> bool {
    (item.ducats.is_some() && !item.name_en.ends_with(" Set"))
        || NO_DUCATS.contains(&item.name_en.as_str())
}

#[derive(Debug, PartialEq)]
pub enum LogEvent {
    OwnReward(String),
    GotRewards,
    Closed,
}

pub fn log_event(line: &str) -> Option<LogEvent> {
    let line = line.trim_end();
    if let Some((_, path)) = line.split_once("VoidProjections: ") {
        let (_, path) = path.split_once(" gets reward ")?;
        return Some(LogEvent::OwnReward(path.replacen("/StoreItems", "", 1)));
    }
    if line.ends_with("ProjectionRewardChoice.lua: Got rewards") {
        Some(LogEvent::GotRewards)
    } else if line.ends_with("ProjectionRewardChoice.lua: Relic reward screen shut down") {
        Some(LogEvent::Closed)
    } else {
        None
    }
}

pub fn lowest_sell(orders: &[Order]) -> Option<u32> {
    orders
        .iter()
        .filter(|o| o.order_type == OrderType::Sell)
        .map(|o| o.platinum)
        .min()
}

/// cards are centered, so their edges sit on whole or half card widths from the image center,
/// each card comes with its center in card widths from the image center
pub fn cards(words: &[Word], image_width: f32, card_width: f32) -> Vec<(f32, String)> {
    let pos = |x: f32| (x - image_width / 2.0) / card_width;
    let splits = |shift: f32| {
        words
            .iter()
            .filter(|w| (pos(w.x) + shift).floor() != (pos(w.x + w.width) + shift).floor())
            .count()
    };
    let shift = if splits(0.5) < splits(0.0) { 0.5 } else { 0.0 };

    let mut groups: BTreeMap<i32, Vec<&Word>> = BTreeMap::new();
    for word in words {
        let card = (pos(word.x + word.width / 2.0) + shift).floor() as i32;
        groups.entry(card).or_default().push(word);
    }
    groups
        .into_iter()
        .map(|(card, mut group)| {
            group.sort_by(|a, b| a.line.cmp(&b.line).then(a.x.total_cmp(&b.x)));
            let text = group
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            (card as f32 + 0.5 - shift, text)
        })
        .filter(|(_, text)| text.chars().filter(|c| c.is_alphanumeric()).count() >= 3)
        .collect()
}

pub fn game_language(first_log_line: &str) -> Option<&str> {
    first_log_line
        .split_whitespace()
        .find_map(|arg| arg.strip_prefix("-language:"))
}

pub struct Catalog {
    items: Vec<Item>,
    names: Vec<Vec<String>>,
}

impl Catalog {
    pub fn new(items: Vec<Item>) -> Self {
        let names = items
            .iter()
            .map(|i| vec![normalize(&i.name), normalize(&i.name_en)])
            .collect();
        Catalog { items, names }
    }

    pub fn add_names(&mut self, other: &[Item]) {
        let by_slug: HashMap<&str, &str> = other
            .iter()
            .map(|i| (i.slug.as_str(), i.name.as_str()))
            .collect();
        for (item, names) in self.items.iter().zip(&mut self.names) {
            if let Some(name) = by_slug.get(item.slug.as_str()) {
                names.push(normalize(name));
            }
        }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn best_match(&self, text: &str) -> Option<(&Item, f32)> {
        let text = normalize(text);
        let words: Vec<&str> = text.split(' ').collect();
        self.items
            .iter()
            .zip(&self.names)
            .map(|(item, names)| {
                let score = names
                    .iter()
                    .map(|n| span_score(&words, n) * fit(&text, n))
                    .fold(0.0, f32::max);
                let whole = names
                    .iter()
                    .map(|n| similarity(&text, n))
                    .fold(0.0, f32::max);
                (item, score, whole)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)))
            .map(|(item, score, _)| (item, score))
    }
}

/// a card holds one name, so text much longer than it means a short name hid in a misread long one
fn fit(text: &str, name: &str) -> f32 {
    let (text, name) = (text.chars().count() as f32, name.chars().count() as f32);
    ((name + 4.0) / text).min(1.0)
}

fn span_score(words: &[&str], name: &str) -> f32 {
    let size = name.split(' ').count();
    let mut best = 0.0f32;
    for len in size.saturating_sub(1).max(1)..=size + 1 {
        for run in words.windows(len.min(words.len())) {
            best = best.max(similarity(&run.join(" "), name));
        }
    }
    best
}

fn normalize(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = fold(c);
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim_end().to_string()
}

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' | 'ć' => 'c',
        'ñ' | 'ń' => 'n',
        'ł' => 'l',
        'ś' => 's',
        'ż' | 'ź' => 'z',
        _ => c,
    }
}

fn similarity(a: &str, b: &str) -> f32 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 0.0;
    }
    1.0 - levenshtein(&a, &b) as f32 / longest as f32
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if ca == cb {
                diagonal
            } else {
                1 + diagonal.min(above).min(row[j])
            };
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, name_en: &str) -> Item {
        Item {
            id: name_en.to_string(),
            slug: name_en.to_lowercase().replace(' ', "_"),
            name: name.to_string(),
            name_en: name_en.to_string(),
            max_rank: None,
            subtypes: Vec::new(),
            ducats: None,
            game_ref: String::new(),
        }
    }

    fn word(text: &str, line: usize, x: f32) -> Word {
        Word {
            text: text.to_string(),
            line,
            x,
            y: 0.0,
            width: text.len() as f32 * 10.0,
            height: 20.0,
        }
    }

    fn line(text: &str, line: usize, center: f32) -> Vec<Word> {
        let width = text.len() as f32 * 10.0;
        let mut x = center - width / 2.0;
        text.split(' ')
            .map(|t| {
                let w = word(t, line, x);
                x += w.width + 6.0;
                w
            })
            .collect()
    }

    #[test]
    fn normalize_drops_case_accents_and_symbols() {
        assert_eq!(normalize("  Cânone-PRIME: Cano!! "), "canone prime cano");
    }

    #[test]
    fn levenshtein_counts_edits() {
        let chars = |s: &str| s.chars().collect::<Vec<_>>();
        assert_eq!(levenshtein(&chars("kitten"), &chars("sitting")), 3);
        assert_eq!(levenshtein(&chars(""), &chars("abc")), 3);
        assert_eq!(levenshtein(&chars("same"), &chars("same")), 0);
    }

    #[test]
    fn relic_rewards_are_parts_with_ducats_and_requiem_mods() {
        let with_ducats = |name_en| Item {
            ducats: Some(45),
            ..item("x", name_en)
        };
        assert!(is_relic_reward(&with_ducats("Ash Prime Systems Blueprint")));
        assert!(!is_relic_reward(&with_ducats("Ash Prime Set")));
        assert!(is_relic_reward(&item("x", "Lohk")));
        assert!(!is_relic_reward(&item("x", "Primed Continuity")));
        assert!(!is_relic_reward(&item("x", "Neo A1 Relic")));
    }

    #[test]
    fn cards_keep_wrapped_lines_together() {
        let words = [
            line("Ash Prime", 0, 150.0),
            line("Systems Blueprint", 1, 152.0),
            line("Forma Blueprint", 0, 450.0),
            vec![word("i", 0, 1000.0)],
        ]
        .concat();
        assert_eq!(
            cards(&words, 1200.0, 300.0),
            [
                (-1.5, "Ash Prime Systems Blueprint".to_string()),
                (-0.5, "Forma Blueprint".to_string())
            ]
        );
    }

    #[test]
    fn cards_split_names_that_share_an_ocr_line() {
        let words = [
            line("Stradavar Prime Barrel", 0, 300.0),
            line("Lex Prime Blueprint", 0, 600.0),
            line("Forma Blueprint", 0, 900.0),
        ]
        .concat();
        assert_eq!(
            cards(&words, 1200.0, 300.0),
            [
                (-1.0, "Stradavar Prime Barrel".to_string()),
                (0.0, "Lex Prime Blueprint".to_string()),
                (1.0, "Forma Blueprint".to_string())
            ]
        );
    }

    #[test]
    fn cards_keep_words_the_item_art_split_off() {
        let words = [
            vec![word("Zoren", 0, 40.0)],
            line("Duplas Prime:", 1, 170.0),
            line("Cabo", 2, 150.0),
            vec![word("Sevago", 0, 330.0), word("Prime:", 0, 450.0)],
            line("Sistemas (Diagrama)", 1, 450.0),
        ]
        .concat();
        assert_eq!(
            cards(&words, 1200.0, 300.0),
            [
                (-1.5, "Zoren Duplas Prime: Cabo".to_string()),
                (-0.5, "Sevago Prime: Sistemas (Diagrama)".to_string())
            ]
        );
    }

    #[test]
    fn matches_game_language_or_english() {
        let items = [
            item("Cano de Akstiletto Prime", "Akstiletto Prime Barrel"),
            item("Sistemas de Ash Prime", "Ash Prime Systems"),
        ];
        let catalog = Catalog::new(items.to_vec());

        let (found, score) = catalog.best_match("Cano de Akstilett0 Prime").unwrap();
        assert_eq!(found.name_en, "Akstiletto Prime Barrel");
        assert!(score >= MIN_SCORE);

        let (found, score) = catalog.best_match("ASH PRIME SYSTEMS").unwrap();
        assert_eq!(found.name_en, "Ash Prime Systems");
        assert_eq!(score, 1.0);
    }

    #[test]
    fn stray_words_around_the_name_are_ignored() {
        let items = [
            item("Lex Prime Blueprint", "Lex Prime Blueprint"),
            item("Lex Prime Barrel", "Lex Prime Barrel"),
        ];
        let catalog = Catalog::new(items.to_vec());
        let (found, score) = catalog.best_match("3' Owned Lex Prime Blueprint").unwrap();
        assert_eq!(found.name_en, "Lex Prime Blueprint");
        assert!(score >= MIN_SCORE);
    }

    #[test]
    fn longer_name_wins_a_tie() {
        for items in [
            [
                item("x", "Ash Prime Systems"),
                item("y", "Ash Prime Systems Blueprint"),
            ],
            [
                item("y", "Ash Prime Systems Blueprint"),
                item("x", "Ash Prime Systems"),
            ],
        ] {
            let catalog = Catalog::new(items.to_vec());
            let (found, _) = catalog.best_match("Ash Prime Systems Blueprint").unwrap();
            assert_eq!(found.name_en, "Ash Prime Systems Blueprint");
            let (found, _) = catalog.best_match("Ash Prime Systems").unwrap();
            assert_eq!(found.name_en, "Ash Prime Systems");
        }
    }

    #[test]
    fn unrelated_text_scores_low() {
        let catalog = Catalog::new(vec![item("Sistemas de Ash Prime", "Ash Prime Systems")]);
        let (_, score) = catalog.best_match("Squad vote ends in 10").unwrap();
        assert!(score < MIN_SCORE);
    }

    #[test]
    fn short_name_loses_inside_a_misread_long_one() {
        let catalog = Catalog::new(vec![item("Gram Prime (Diagrama)", "Gram Prime Blueprint")]);
        let (_, score) = catalog
            .best_match("FIB on o' r c Prime (Diagrama)")
            .unwrap();
        assert!(score < MIN_SCORE);
    }

    #[test]
    fn added_names_match_too() {
        let mut catalog = Catalog::new(vec![item("Ash Prime Systems", "Ash Prime Systems")]);
        catalog.add_names(&[item("Sistemas de Ash Prime", "Ash Prime Systems")]);
        let (found, score) = catalog.best_match("Sistemas de Ash Prime").unwrap();
        assert_eq!(found.name, "Ash Prime Systems");
        assert_eq!(score, 1.0);
    }

    #[test]
    fn game_language_comes_from_the_launch_args() {
        assert_eq!(
            game_language("0.000 Sys [Diag]: Command line: -dx11 -cluster:public -language:pt -x"),
            Some("pt")
        );
        assert_eq!(game_language("0.000 Sys [Diag]: Command line: -dx11"), None);
    }

    #[test]
    fn log_lines_become_events() {
        assert_eq!(
            log_event(
                "1001.952 Sys [Info]: VoidProjections: 000000000000000000000001 gets reward /Lotus/StoreItems/Types/Recipes/WarframeRecipes/LavosPrimeChassisBlueprint\r"
            ),
            Some(LogEvent::OwnReward(
                "/Lotus/Types/Recipes/WarframeRecipes/LavosPrimeChassisBlueprint".into()
            ))
        );
        assert_eq!(
            log_event("1002.314 Script [Info]: ProjectionRewardChoice.lua: Got rewards"),
            Some(LogEvent::GotRewards)
        );
        assert_eq!(
            log_event(
                "1017.321 Script [Info]: ProjectionRewardChoice.lua: Relic reward screen shut down"
            ),
            Some(LogEvent::Closed)
        );
        for other in [
            "1001.952 Sys [Info]: VoidProjections: Client got reward info from 000000000000000000000001",
            "1001.535 Sys [Info]: VoidProjections: OpenVoidProjectionRewardScreenRMI",
            "1002.314 Script [Info]: ProjectionsCountdown.lua: Relic timer closed",
            "",
        ] {
            assert_eq!(log_event(other), None);
        }
    }

    #[test]
    fn lowest_sell_skips_buy_orders() {
        use crate::model::{Platform, Status, Trader};
        let order = |order_type, platinum| Order {
            id: "id".into(),
            item_id: "item".into(),
            order_type,
            platinum,
            rank: None,
            subtype: None,
            user: Trader {
                ingame_name: "TestTrader".into(),
                platform: Platform::Pc,
                crossplay: true,
                status: Status::Ingame,
            },
        };
        let orders = [
            order(OrderType::Sell, 12),
            order(OrderType::Sell, 9),
            order(OrderType::Buy, 20),
        ];
        assert_eq!(lowest_sell(&orders), Some(9));
        assert_eq!(lowest_sell(&orders[2..]), None);
    }
}
