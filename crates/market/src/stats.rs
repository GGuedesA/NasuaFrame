use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TradeHour {
    pub volume: u32,
    pub min_price: f64,
    pub max_price: f64,
    pub median: f64,
    pub mod_rank: Option<u8>,
    pub subtype: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TradeStats {
    pub rank: Option<u8>,
    pub subtype: Option<String>,
    pub volume: u32,
    pub min: f64,
    pub max: f64,
    pub median: f64,
}

pub fn summarize(hours: Vec<TradeHour>) -> Vec<TradeStats> {
    let mut groups: BTreeMap<_, Vec<TradeHour>> = BTreeMap::new();
    for hour in hours {
        groups
            .entry((hour.mod_rank, hour.subtype.clone()))
            .or_default()
            .push(hour);
    }
    groups
        .into_iter()
        .map(|((rank, subtype), mut hours)| TradeStats {
            rank,
            subtype,
            volume: hours.iter().map(|h| h.volume).sum(),
            min: hours
                .iter()
                .map(|h| h.min_price)
                .fold(f64::INFINITY, f64::min),
            max: hours.iter().map(|h| h.max_price).fold(0.0, f64::max),
            median: weighted_median(&mut hours),
        })
        .collect()
}

fn weighted_median(hours: &mut [TradeHour]) -> f64 {
    hours.sort_by(|a, b| a.median.total_cmp(&b.median));
    let total: u32 = hours.iter().map(|h| h.volume).sum();
    let mut seen = 0;
    for (i, hour) in hours.iter().enumerate() {
        seen += hour.volume;
        if seen * 2 > total {
            return hour.median;
        }
        if seen * 2 == total {
            let next = hours.get(i + 1).unwrap_or(hour);
            return (hour.median + next.median) / 2.0;
        }
    }
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hour(rank: Option<u8>, volume: u32, min: f64, median: f64, max: f64) -> TradeHour {
        TradeHour {
            volume,
            min_price: min,
            max_price: max,
            median,
            mod_rank: rank,
            subtype: None,
        }
    }

    #[test]
    fn ranks_are_never_mixed() {
        let stats = summarize(vec![
            hour(Some(5), 2, 100.0, 110.0, 120.0),
            hour(Some(0), 3, 5.0, 7.0, 9.0),
            hour(Some(5), 1, 90.0, 95.0, 130.0),
        ]);
        assert_eq!(
            stats,
            [
                TradeStats {
                    rank: Some(0),
                    subtype: None,
                    volume: 3,
                    min: 5.0,
                    max: 9.0,
                    median: 7.0,
                },
                TradeStats {
                    rank: Some(5),
                    subtype: None,
                    volume: 3,
                    min: 90.0,
                    max: 130.0,
                    median: 110.0,
                },
            ]
        );
    }

    #[test]
    fn subtypes_are_never_mixed() {
        let relic = |subtype: &str, price| TradeHour {
            subtype: Some(subtype.into()),
            ..hour(None, 1, price, price, price)
        };
        let stats = summarize(vec![relic("radiant", 20.0), relic("intact", 4.0)]);
        let summary: Vec<_> = stats
            .iter()
            .map(|s| (s.subtype.as_deref(), s.median))
            .collect();
        assert_eq!(summary, [(Some("intact"), 4.0), (Some("radiant"), 20.0)]);
    }

    #[test]
    fn median_counts_trades_not_hours() {
        let stats = summarize(vec![
            hour(None, 1, 500.0, 500.0, 500.0),
            hour(None, 10, 9.0, 10.0, 11.0),
            hour(None, 1, 400.0, 400.0, 400.0),
        ]);
        assert_eq!(stats[0].median, 10.0);
        assert_eq!(stats[0].max, 500.0);
    }

    #[test]
    fn median_between_two_halves_is_their_middle() {
        let stats = summarize(vec![
            hour(None, 2, 10.0, 10.0, 10.0),
            hour(None, 2, 13.0, 13.0, 13.0),
        ]);
        assert_eq!(stats[0].median, 11.5);
    }

    #[test]
    fn no_trades_no_stats() {
        assert!(summarize(vec![]).is_empty());
    }
}
