//! Reciprocal Rank Fusion of the word list and the vector list.

use std::collections::HashMap;

use super::{Key, Source};

/// RRF constant of the original paper.
const K: f32 = 60.0;

/// One record after the merge.
pub(super) struct Ranked {
    pub score: f32,
    pub similarity: Option<f32>,
    pub source: Source,
}

/// Both lists best first; the result is best first (equal scores by key).
pub(super) fn fuse(text: &[Key], vector: &[(Key, f32)]) -> Vec<(Key, Ranked)> {
    let mut merged: HashMap<Key, Ranked> = HashMap::new();
    let share = |rank: usize| 1.0 / (K + rank as f32 + 1.0);
    for (rank, k) in text.iter().enumerate() {
        merged.insert(
            k.clone(),
            Ranked {
                score: share(rank),
                similarity: None,
                source: Source::Text,
            },
        );
    }
    for (rank, (k, similarity)) in vector.iter().enumerate() {
        let entry = merged.entry(k.clone()).or_insert(Ranked {
            score: 0.0,
            similarity: None,
            source: Source::Vector,
        });
        if entry.score > 0.0 {
            entry.source = Source::Both;
        }
        entry.score += share(rank);
        entry.similarity = Some(*similarity);
    }
    let mut list: Vec<(Key, Ranked)> = merged.into_iter().collect();
    list.sort_by(|a, b| b.1.score.total_cmp(&a.1.score).then_with(|| a.0.cmp(&b.0)));
    list
}
