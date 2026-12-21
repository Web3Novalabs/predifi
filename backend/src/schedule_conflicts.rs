use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSlot {
    pub event_id: String,
    pub venue_id: String,
    pub start_epoch_sec: u64,
    pub end_epoch_sec: u64,
}

pub fn detect_schedule_conflict(candidate: &TimeSlot, existing: &[TimeSlot]) -> Vec<TimeSlot> {
    existing
        .iter()
        .filter(|slot| {
            slot.venue_id == candidate.venue_id
                && slot.event_id != candidate.event_id
                && candidate.start_epoch_sec < slot.end_epoch_sec
                && slot.start_epoch_sec < candidate.end_epoch_sec
        })
        .cloned()
        .collect()
}

pub fn suggest_alternative_slots(
    candidate: &TimeSlot,
    existing: &[TimeSlot],
    search_step_sec: u64,
    max_suggestions: usize,
) -> Vec<TimeSlot> {
    let duration = candidate
        .end_epoch_sec
        .saturating_sub(candidate.start_epoch_sec);
    let step = search_step_sec.max(1);
    let mut suggestions = Vec::new();
    let mut offset = step;
    while suggestions.len() < max_suggestions && offset <= step * 48 {
        let proposal = TimeSlot {
            event_id: candidate.event_id.clone(),
            venue_id: candidate.venue_id.clone(),
            start_epoch_sec: candidate.start_epoch_sec + offset,
            end_epoch_sec: candidate.start_epoch_sec + offset + duration,
        };
        if detect_schedule_conflict(&proposal, existing).is_empty() {
            suggestions.push(proposal);
        }
        offset += step;
    }
    suggestions
}

pub fn resolve_conflict(
    candidate: &TimeSlot,
    existing: &mut Vec<TimeSlot>,
    chosen_slot: TimeSlot,
) -> Result<TimeSlot, String> {
    if chosen_slot.end_epoch_sec <= chosen_slot.start_epoch_sec {
        return Err("invalid slot duration".to_string());
    }
    if !detect_schedule_conflict(&chosen_slot, existing).is_empty() {
        return Err("chosen slot still conflicts with existing schedule".to_string());
    }
    existing.retain(|slot| slot.event_id != candidate.event_id);
    existing.push(chosen_slot.clone());
    Ok(chosen_slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_suggests_and_resolves_schedule_conflict() {
        let mut existing = vec![TimeSlot {
            event_id: "evt-1".to_string(),
            venue_id: "hall-a".to_string(),
            start_epoch_sec: 1_000,
            end_epoch_sec: 2_000,
        }];
        let candidate = TimeSlot {
            event_id: "evt-2".to_string(),
            venue_id: "hall-a".to_string(),
            start_epoch_sec: 1_500,
            end_epoch_sec: 2_500,
        };

        let conflicts = detect_schedule_conflict(&candidate, &existing);
        assert_eq!(conflicts.len(), 1);

        let suggestions = suggest_alternative_slots(&candidate, &existing, 500, 2);
        assert_eq!(suggestions.len(), 2);
        assert_eq!(suggestions[0].start_epoch_sec, 2_000);

        let resolved = resolve_conflict(&candidate, &mut existing, suggestions[0].clone())
            .expect("resolution should succeed");
        assert_eq!(resolved.start_epoch_sec, 2_000);
        assert_eq!(existing.len(), 2);
    }
}
