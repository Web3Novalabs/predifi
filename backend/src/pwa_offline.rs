//! Progressive Web App offline event browsing and background sync (#2321).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedEventListing {
    pub event_id: String,
    pub title: String,
    pub venue: String,
    pub starts_at_unix: u64,
    pub ticket_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundSyncAction {
    pub action_id: String,
    pub action_type: String,
    pub payload: String,
}

#[derive(Debug, Default)]
pub struct PwaOfflineStore {
    cache: HashMap<String, CachedEventListing>,
    sync_queue: Vec<BackgroundSyncAction>,
}

impl PwaOfflineStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn precache_event_data(&mut self, listings: Vec<CachedEventListing>) -> usize {
        let mut count = 0;
        for listing in listings {
            self.cache.insert(listing.event_id.clone(), listing);
            count += 1;
        }
        count
    }

    pub fn serve_offline_listing(&self, event_id: &str) -> Result<&CachedEventListing, String> {
        self.cache
            .get(event_id)
            .ok_or_else(|| format!("event {event_id} is not cached for offline browsing"))
    }

    pub fn queue_background_sync(&mut self, action: BackgroundSyncAction) -> usize {
        self.sync_queue.push(action);
        self.sync_queue.len()
    }

    pub fn drain_sync_queue(&mut self) -> Vec<BackgroundSyncAction> {
        std::mem::take(&mut self.sync_queue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pwa_precache_serve_and_sync_queue() {
        let mut store = PwaOfflineStore::new();
        store.precache_event_data(vec![CachedEventListing {
            event_id: "evt-100".to_string(),
            title: "Stellar Summit".to_string(),
            venue: "Main Hall".to_string(),
            starts_at_unix: 1_800_000_000,
            ticket_summary: "VIP #42".to_string(),
        }]);

        let listing = store.serve_offline_listing("evt-100").unwrap();
        assert_eq!(listing.title, "Stellar Summit");
        assert!(store.serve_offline_listing("missing").is_err());

        assert_eq!(
            store.queue_background_sync(BackgroundSyncAction {
                action_id: "act-1".to_string(),
                action_type: "bookmark".to_string(),
                payload: "evt-100".to_string(),
            }),
            1
        );
        assert_eq!(store.drain_sync_queue().len(), 1);
        assert!(store.drain_sync_queue().is_empty());
    }
}
