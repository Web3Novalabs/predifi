//! Calendar sync integration for purchased events (Google, Apple, Outlook) (#2317).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEventInput {
    pub event_id: String,
    pub title: String,
    pub location: String,
    pub start_utc: String,
    pub end_utc: String,
    pub sequence: u32,
}

#[derive(Debug, Default)]
pub struct CalendarSyncRegistry {
    events: HashMap<String, String>,
}

pub fn generate_ical_event(input: &CalendarEventInput) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//PrediFi//CalendarSync//EN\r\nBEGIN:VEVENT\r\nUID:{uid}@predifi.io\r\nSEQUENCE:{seq}\r\nSUMMARY:{title}\r\nLOCATION:{loc}\r\nDTSTART:{start}\r\nDTEND:{end}\r\nSTATUS:CONFIRMED\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        uid = input.event_id,
        seq = input.sequence,
        title = input.title,
        loc = input.location,
        start = input.start_utc,
        end = input.end_utc,
    )
}

impl CalendarSyncRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sync_calendar_update(&mut self, input: &CalendarEventInput) -> String {
        let ics = generate_ical_event(input);
        self.events.insert(input.event_id.clone(), ics.clone());
        ics
    }

    pub fn remove_cancelled_event(&mut self, event_id: &str, sequence: u32) -> String {
        self.events.remove(event_id);
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//PrediFi//CalendarSync//EN\r\nBEGIN:VEVENT\r\nUID:{event_id}@predifi.io\r\nSEQUENCE:{sequence}\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ical_generation_update_and_cancellation() {
        let mut reg = CalendarSyncRegistry::new();
        let ics = reg.sync_calendar_update(&CalendarEventInput {
            event_id: "evt-77".to_string(),
            title: "Meridian Conference".to_string(),
            location: "London".to_string(),
            start_utc: "20261010T090000Z".to_string(),
            end_utc: "20261010T170000Z".to_string(),
            sequence: 1,
        });
        assert!(ics.contains("STATUS:CONFIRMED"));
        assert!(ics.contains("Meridian Conference"));

        let cancelled = reg.remove_cancelled_event("evt-77", 2);
        assert!(cancelled.contains("STATUS:CANCELLED"));
        assert!(cancelled.contains("SEQUENCE:2"));
    }
}
