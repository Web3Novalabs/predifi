//! Collaborative filtering event recommendation engine (#2324).

use std::collections::{HashMap, HashSet};

pub type UserProfileVector = HashMap<String, f64>;

pub fn build_user_profile_vector(
    purchased_events: &[&str],
    browsed_events: &[&str],
) -> UserProfileVector {
    let mut vec = UserProfileVector::new();
    for event_id in browsed_events {
        *vec.entry((*event_id).to_string()).or_insert(0.0) += 1.0;
    }
    for event_id in purchased_events {
        *vec.entry((*event_id).to_string()).or_insert(0.0) += 3.0;
    }
    vec
}

pub fn compute_similarity_scores(
    target: &UserProfileVector,
    peers: &HashMap<String, UserProfileVector>,
) -> HashMap<String, f64> {
    let norm = |v: &UserProfileVector| -> f64 { v.values().map(|x| x * x).sum::<f64>().sqrt() };
    let target_norm = norm(target);
    let mut scores = HashMap::new();

    if target_norm == 0.0 {
        return scores;
    }

    for (peer_id, peer_vec) in peers {
        let dot: f64 = target
            .iter()
            .filter_map(|(k, v)| peer_vec.get(k).map(|pv| v * pv))
            .sum();
        let denom = target_norm * norm(peer_vec);
        let sim = if denom > 0.0 { dot / denom } else { 0.0 };
        scores.insert(peer_id.clone(), sim);
    }
    scores
}

pub fn rank_recommendations(
    target_purchased: &[&str],
    peers: &HashMap<String, UserProfileVector>,
    similarities: &HashMap<String, f64>,
    limit: usize,
) -> Vec<(String, f64)> {
    let owned: HashSet<&str> = target_purchased.iter().copied().collect();
    let mut event_scores: HashMap<String, f64> = HashMap::new();

    for (peer_id, peer_vec) in peers {
        let sim = *similarities.get(peer_id).unwrap_or(&0.0);
        if sim <= 0.0 {
            continue;
        }
        for (event_id, weight) in peer_vec {
            if !owned.contains(event_id.as_str()) {
                *event_scores.entry(event_id.clone()).or_insert(0.0) += sim * weight;
            }
        }
    }

    let mut ranked: Vec<(String, f64)> = event_scores.into_iter().collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    ranked.truncate(limit);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_collaborative_filtering_recommendations() {
        let alice = build_user_profile_vector(&["evt-1"], &["evt-2"]);
        let mut peers = HashMap::new();
        peers.insert(
            "bob".to_string(),
            build_user_profile_vector(&["evt-1", "evt-3"], &["evt-4"]),
        );
        peers.insert(
            "carol".to_string(),
            build_user_profile_vector(&["evt-9"], &[]),
        );

        let sims = compute_similarity_scores(&alice, &peers);
        assert!(sims["bob"] > sims["carol"]);

        let recs = rank_recommendations(&["evt-1"], &peers, &sims, 2);
        assert_eq!(recs[0].0, "evt-3");
    }
}
