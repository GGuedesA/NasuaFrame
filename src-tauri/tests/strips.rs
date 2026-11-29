#![cfg(windows)]

use nasua_core::model::Item;
use nasua_core::reward::{self, Catalog};
use nasuaframe_lib::scan;

type Card<'a> = (f32, Option<&'a str>);

fn catalog() -> Catalog {
    let items = include_str!("fixtures/relic_items.txt")
        .lines()
        .map(|line| {
            let (name, name_en) = line.split_once(';').unwrap();
            Item {
                id: name_en.into(),
                slug: name_en.to_lowercase().replace(' ', "_"),
                name: name.into(),
                name_en: name_en.into(),
                max_rank: None,
                subtypes: Vec::new(),
                ducats: None,
                game_ref: String::new(),
            }
        })
        .collect();
    Catalog::new(items)
}

fn read(catalog: &Catalog, strip: &str) -> Vec<(f32, Option<String>)> {
    let path = format!(
        "{}/tests/fixtures/strips/{strip}.png",
        env!("CARGO_MANIFEST_DIR")
    );
    let img = image::open(path).unwrap().to_rgba8();
    let (words, prepared) = scan::read_names(&img, None).unwrap();
    let width = prepared.width() as f32;
    reward::cards(&words, width, width / 4.0)
        .into_iter()
        .map(|(slot, text)| {
            let found = catalog
                .best_match(&text)
                .filter(|(_, score)| *score >= reward::MIN_SCORE)
                .map(|(item, _)| item.name_en.clone());
            (slot, found)
        })
        .collect()
}

#[test]
fn real_strips_read_every_tradable_card() {
    let catalog = catalog();
    let cases: &[(&str, &[Card])] = &[
        (
            "en-1",
            &[
                (-0.5, Some("Grendel Prime Neuroptics Blueprint")),
                (0.5, Some("Sarofang Prime Handle")),
            ],
        ),
        (
            "en-2",
            &[
                (-0.5, Some("Okina Prime Handle")),
                (0.5, Some("Dual Zoren Prime Handle")),
            ],
        ),
        (
            "en-3",
            &[
                (-1.5, Some("Cedo Prime Stock")),
                (-0.5, Some("Braton Prime Barrel")),
                (0.5, Some("Pangolin Prime Handle")),
                (1.5, Some("Burston Prime Blueprint")),
            ],
        ),
        (
            "en-4",
            &[
                (-1.5, Some("Paris Prime String")),
                (-0.5, Some("Fang Prime Blueprint")),
                (0.5, None),
                (1.5, Some("Dual Zoren Prime Handle")),
            ],
        ),
        (
            "en-5",
            &[
                (-0.5, Some("Fang Prime Blade")),
                (0.5, Some("Burston Prime Blueprint")),
            ],
        ),
        (
            "pt-1",
            &[
                (-1.5, Some("Dual Zoren Prime Handle")),
                (-0.5, Some("Styanax Prime Neuroptics Blueprint")),
                (0.5, Some("Protea Prime Blueprint")),
                (1.5, Some("Sevagoth Prime Systems Blueprint")),
            ],
        ),
        (
            "pt-2",
            &[
                (-1.5, Some("Sevagoth Prime Systems Blueprint")),
                (-0.5, Some("Braton Prime Barrel")),
                (0.5, Some("Steflos Prime Receiver")),
                (1.5, Some("Bronco Prime Blueprint")),
            ],
        ),
        (
            "pt-3",
            &[
                (-1.0, None),
                (0.0, Some("Kestrel Prime Blade")),
                (1.0, Some("Dual Zoren Prime Blueprint")),
            ],
        ),
        (
            "pt-4",
            &[
                (-1.5, Some("Burston Prime Receiver")),
                (-0.5, Some("Burston Prime Stock")),
                (0.5, Some("Corufell Prime Blueprint")),
                (1.5, Some("Perigale Prime Blueprint")),
            ],
        ),
        (
            "pt-blue",
            &[
                (-1.5, Some("Kestrel Prime Grip")),
                (-0.5, Some("Afuris Prime Blueprint")),
                (0.5, Some("Epitaph Prime Blueprint")),
                (1.5, Some("Bronco Prime Blueprint")),
            ],
        ),
    ];
    for (strip, expected) in cases {
        let expected: Vec<(f32, Option<String>)> = expected
            .iter()
            .map(|(slot, name)| (*slot, name.map(String::from)))
            .collect();
        assert_eq!(read(&catalog, strip), expected, "{strip}");
    }
}
