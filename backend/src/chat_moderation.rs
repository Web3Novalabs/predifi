/// Chat moderation module
///
/// Provides real-time chat moderation controls for livestream events, including:
/// - Message moderation with word filters
/// - User muting and banning
/// - Slow mode rate limiting
/// - Moderation logging and audit trail

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Chat moderation error types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ModerationError {
    UserNotFound,
    PoolNotFound,
    InvalidAction,
    AlreadyBanned,
    NotBanned,
    InvalidWordFilter,
}

/// Moderation action types for audit trail
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModerationAction {
    Mute,
    Unmute,
    Ban,
    Unban,
    WordFilterAdded,
    WordFilterRemoved,
    SlowModeEnabled,
    SlowModeDisabled,
    MessageModerated,
}

/// Detailed moderation action log entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModerationLogEntry {
    pub id: String,
    pub pool_id: u64,
    pub moderator_address: String,
    pub action: ModerationAction,
    pub target_user: Option<String>,
    pub details: String,
    pub timestamp: DateTime<Utc>,
}

/// Word filter configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordFilter {
    pub id: String,
    pub pattern: String,
    pub replacement: String,
    pub case_sensitive: bool,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
}

/// User mute status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MutedUser {
    pub user_address: String,
    pub pool_id: u64,
    pub muted_at: DateTime<Utc>,
    pub muted_until: Option<DateTime<Utc>>, // None = permanent
}

/// User ban status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BannedUser {
    pub user_address: String,
    pub pool_id: u64,
    pub banned_at: DateTime<Utc>,
    pub banned_until: Option<DateTime<Utc>>, // None = permanent
    pub reason: String,
}

/// Slow mode configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlowMode {
    pub pool_id: u64,
    pub enabled: bool,
    pub seconds_between_messages: u32,
}

/// Chat message moderation result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModerationResult {
    pub allowed: bool,
    pub moderated_text: String,
    pub filtered_words: Vec<String>,
    pub reason: Option<String>,
}

/// Chat moderation state manager
#[derive(Clone)]
pub struct ChatModerationManager {
    // Pool -> Set of banned users
    banned_users: Arc<RwLock<HashMap<u64, HashSet<String>>>>,
    
    // Pool -> Set of muted users
    muted_users: Arc<RwLock<HashMap<u64, HashSet<String>>>>,
    
    // Pool -> Slow mode config
    slow_modes: Arc<RwLock<HashMap<u64, SlowMode>>>,
    
    // Pool -> Word filters
    word_filters: Arc<RwLock<HashMap<u64, Vec<WordFilter>>>>,
    
    // Pool -> Moderation logs
    moderation_logs: Arc<RwLock<HashMap<u64, Vec<ModerationLogEntry>>>>,
    
    // Track last message time per user per pool for slow mode
    last_message_time: Arc<RwLock<HashMap<(u64, String), DateTime<Utc>>>>,
}

impl ChatModerationManager {
    pub fn new() -> Self {
        Self {
            banned_users: Arc::new(RwLock::new(HashMap::new())),
            muted_users: Arc::new(RwLock::new(HashMap::new())),
            slow_modes: Arc::new(RwLock::new(HashMap::new())),
            word_filters: Arc::new(RwLock::new(HashMap::new())),
            moderation_logs: Arc::new(RwLock::new(HashMap::new())),
            last_message_time: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Ban a user from a pool's chat
    pub async fn ban_chat_user(
        &self,
        pool_id: u64,
        user_address: &str,
        reason: &str,
        moderator: &str,
        duration_minutes: Option<u32>,
    ) -> Result<(), ModerationError> {
        // Check if already banned
        let banned_set = self.banned_users.read().await;
        if banned_set.get(&pool_id).map_or(false, |users| users.contains(user_address)) {
            return Err(ModerationError::AlreadyBanned);
        }
        drop(banned_set);

        // Add to banned set
        let mut banned_set = self.banned_users.write().await;
        banned_set.entry(pool_id).or_insert_with(HashSet::new).insert(user_address.to_string());

        // Log the action
        self.log_moderation_action(
            pool_id,
            moderator,
            ModerationAction::Ban,
            Some(user_address),
            format!("Ban reason: {}", reason),
        ).await;

        Ok(())
    }

    /// Unban a user from a pool's chat
    pub async fn unban_chat_user(
        &self,
        pool_id: u64,
        user_address: &str,
        moderator: &str,
    ) -> Result<(), ModerationError> {
        let mut banned_set = self.banned_users.write().await;
        let users = banned_set.get_mut(&pool_id).ok_or(ModerationError::PoolNotFound)?;
        
        if !users.remove(user_address) {
            return Err(ModerationError::NotBanned);
        }

        // Log the action
        self.log_moderation_action(
            pool_id,
            moderator,
            ModerationAction::Unban,
            Some(user_address),
            "User unbanned".to_string(),
        ).await;

        Ok(())
    }

    /// Check if a user is banned
    pub async fn is_banned(&self, pool_id: u64, user_address: &str) -> bool {
        self.banned_users
            .read()
            .await
            .get(&pool_id)
            .map_or(false, |users| users.contains(user_address))
    }

    /// Mute a user temporarily
    pub async fn mute_user(
        &self,
        pool_id: u64,
        user_address: &str,
        moderator: &str,
        duration_minutes: Option<u32>,
    ) -> Result<(), ModerationError> {
        let mut muted_set = self.muted_users.write().await;
        muted_set.entry(pool_id).or_insert_with(HashSet::new).insert(user_address.to_string());

        let duration_text = duration_minutes
            .map(|d| format!(" for {} minutes", d))
            .unwrap_or_else(|| " permanently".to_string());

        self.log_moderation_action(
            pool_id,
            moderator,
            ModerationAction::Mute,
            Some(user_address),
            format!("User muted{}", duration_text),
        ).await;

        Ok(())
    }

    /// Unmute a user
    pub async fn unmute_user(
        &self,
        pool_id: u64,
        user_address: &str,
        moderator: &str,
    ) -> Result<(), ModerationError> {
        let mut muted_set = self.muted_users.write().await;
        let users = muted_set.get_mut(&pool_id).ok_or(ModerationError::PoolNotFound)?;
        
        if !users.remove(user_address) {
            return Err(ModerationError::UserNotFound);
        }

        self.log_moderation_action(
            pool_id,
            moderator,
            ModerationAction::Unmute,
            Some(user_address),
            "User unmuted".to_string(),
        ).await;

        Ok(())
    }

    /// Check if a user is muted
    pub async fn is_muted(&self, pool_id: u64, user_address: &str) -> bool {
        self.muted_users
            .read()
            .await
            .get(&pool_id)
            .map_or(false, |users| users.contains(user_address))
    }

    /// Enable or disable slow mode for a pool
    pub async fn set_slow_mode(
        &self,
        pool_id: u64,
        enabled: bool,
        seconds_between_messages: u32,
        moderator: &str,
    ) -> Result<(), ModerationError> {
        let mut slow_modes = self.slow_modes.write().await;
        
        slow_modes.insert(pool_id, SlowMode {
            pool_id,
            enabled,
            seconds_between_messages,
        });

        let action = if enabled {
            ModerationAction::SlowModeEnabled
        } else {
            ModerationAction::SlowModeDisabled
        };

        self.log_moderation_action(
            pool_id,
            moderator,
            action,
            None,
            format!("Slow mode: {} ({} seconds between messages)", enabled, seconds_between_messages),
        ).await;

        Ok(())
    }

    /// Check if slow mode is active
    pub async fn is_slow_mode_active(&self, pool_id: u64) -> bool {
        self.slow_modes
            .read()
            .await
            .get(&pool_id)
            .map_or(false, |sm| sm.enabled)
    }

    /// Get slow mode config
    pub async fn get_slow_mode(&self, pool_id: u64) -> Option<SlowMode> {
        self.slow_modes.read().await.get(&pool_id).cloned()
    }

    /// Add a word filter to a pool
    pub async fn add_word_filter(
        &self,
        pool_id: u64,
        pattern: &str,
        replacement: &str,
        case_sensitive: bool,
        moderator: &str,
    ) -> Result<String, ModerationError> {
        let filter_id = uuid::Uuid::new_v4().to_string();
        let filter = WordFilter {
            id: filter_id.clone(),
            pattern: pattern.to_string(),
            replacement: replacement.to_string(),
            case_sensitive,
            enabled: true,
            created_at: Utc::now(),
        };

        let mut filters = self.word_filters.write().await;
        filters.entry(pool_id).or_insert_with(Vec::new).push(filter);

        self.log_moderation_action(
            pool_id,
            moderator,
            ModerationAction::WordFilterAdded,
            None,
            format!("Filter: {} -> {}", pattern, replacement),
        ).await;

        Ok(filter_id)
    }

    /// Remove a word filter
    pub async fn remove_word_filter(
        &self,
        pool_id: u64,
        filter_id: &str,
        moderator: &str,
    ) -> Result<(), ModerationError> {
        let mut filters = self.word_filters.write().await;
        let pool_filters = filters.get_mut(&pool_id).ok_or(ModerationError::PoolNotFound)?;
        
        let initial_len = pool_filters.len();
        pool_filters.retain(|f| f.id != filter_id);
        
        if pool_filters.len() == initial_len {
            return Err(ModerationError::InvalidWordFilter);
        }

        self.log_moderation_action(
            pool_id,
            moderator,
            ModerationAction::WordFilterRemoved,
            None,
            format!("Filter {} removed", filter_id),
        ).await;

        Ok(())
    }

    /// Get all word filters for a pool
    pub async fn get_word_filters(&self, pool_id: u64) -> Vec<WordFilter> {
        self.word_filters
            .read()
            .await
            .get(&pool_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Moderate a chat message
    pub async fn moderate_chat_message(
        &self,
        pool_id: u64,
        user_address: &str,
        message: &str,
    ) -> Result<ModerationResult, ModerationError> {
        // Check if user is banned
        if self.is_banned(pool_id, user_address).await {
            return Ok(ModerationResult {
                allowed: false,
                moderated_text: String::new(),
                filtered_words: vec![],
                reason: Some("User is banned from chat".to_string()),
            });
        }

        // Check if user is muted
        if self.is_muted(pool_id, user_address).await {
            return Ok(ModerationResult {
                allowed: false,
                moderated_text: String::new(),
                filtered_words: vec![],
                reason: Some("User is muted".to_string()),
            });
        }

        // Check slow mode
        if self.is_slow_mode_active(pool_id).await {
            if let Some(slow_mode) = self.get_slow_mode(pool_id).await {
                let key = (pool_id, user_address.to_string());
                let last_time = self.last_message_time.read().await.get(&key).copied();
                
                if let Some(last_time) = last_time {
                    let elapsed = (Utc::now() - last_time).num_seconds();
                    if elapsed < slow_mode.seconds_between_messages as i64 {
                        return Ok(ModerationResult {
                            allowed: false,
                            moderated_text: String::new(),
                            filtered_words: vec![],
                            reason: Some(format!(
                                "Slow mode active. Wait {} more seconds",
                                slow_mode.seconds_between_messages as i64 - elapsed
                            )),
                        });
                    }
                }
                
                // Update last message time
                self.last_message_time.write().await.insert(key, Utc::now());
            }
        }

        // Apply word filters
        let filters = self.get_word_filters(pool_id).await;
        let mut moderated_text = message.to_string();
        let mut filtered_words = Vec::new();

        for filter in filters {
            if !filter.enabled {
                continue;
            }

            if filter.case_sensitive {
                if moderated_text.contains(&filter.pattern) {
                    filtered_words.push(filter.pattern.clone());
                    moderated_text = moderated_text.replace(&filter.pattern, &filter.replacement);
                }
            } else {
                let pattern_lower = filter.pattern.to_lowercase();
                let text_lower = moderated_text.to_lowercase();
                if text_lower.contains(&pattern_lower) {
                    filtered_words.push(filter.pattern.clone());
                    // Case-insensitive replacement
                    moderated_text = regex::Regex::new(&format!("(?i){}",regex::escape(&filter.pattern)))
                        .unwrap_or_else(|_| regex::Regex::new("").unwrap())
                        .replace_all(&moderated_text, &filter.replacement)
                        .to_string();
                }
            }
        }

        // Log if message was moderated
        if !filtered_words.is_empty() {
            self.log_moderation_action(
                pool_id,
                user_address,
                ModerationAction::MessageModerated,
                None,
                format!("Filtered words: {:?}", filtered_words),
            ).await;
        }

        Ok(ModerationResult {
            allowed: true,
            moderated_text,
            filtered_words,
            reason: None,
        })
    }

    /// Log a moderation action
    async fn log_moderation_action(
        &self,
        pool_id: u64,
        moderator_address: &str,
        action: ModerationAction,
        target_user: Option<&str>,
        details: String,
    ) {
        let entry = ModerationLogEntry {
            id: uuid::Uuid::new_v4().to_string(),
            pool_id,
            moderator_address: moderator_address.to_string(),
            action,
            target_user: target_user.map(|u| u.to_string()),
            details,
            timestamp: Utc::now(),
        };

        let mut logs = self.moderation_logs.write().await;
        logs.entry(pool_id).or_insert_with(Vec::new).push(entry);
    }

    /// Get moderation logs for a pool
    pub async fn get_moderation_logs(&self, pool_id: u64, limit: usize) -> Vec<ModerationLogEntry> {
        self.moderation_logs
            .read()
            .await
            .get(&pool_id)
            .map(|logs| logs.iter().rev().take(limit).cloned().collect())
            .unwrap_or_default()
    }

    /// Get all banned users in a pool
    pub async fn get_banned_users(&self, pool_id: u64) -> Vec<String> {
        self.banned_users
            .read()
            .await
            .get(&pool_id)
            .map(|users| users.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Get all muted users in a pool
    pub async fn get_muted_users(&self, pool_id: u64) -> Vec<String> {
        self.muted_users
            .read()
            .await
            .get(&pool_id)
            .map(|users| users.iter().cloned().collect())
            .unwrap_or_default()
    }
}

impl Default for ChatModerationManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_ban_user() {
        let manager = ChatModerationManager::new();
        let result = manager.ban_chat_user(1, "user1", "spam", "mod1", None).await;
        assert!(result.is_ok());
        assert!(manager.is_banned(1, "user1").await);
    }

    #[tokio::test]
    async fn test_cannot_ban_same_user_twice() {
        let manager = ChatModerationManager::new();
        manager.ban_chat_user(1, "user1", "spam", "mod1", None).await.ok();
        let result = manager.ban_chat_user(1, "user1", "spam", "mod1", None).await;
        assert!(matches!(result, Err(ModerationError::AlreadyBanned)));
    }

    #[tokio::test]
    async fn test_unban_user() {
        let manager = ChatModerationManager::new();
        manager.ban_chat_user(1, "user1", "spam", "mod1", None).await.ok();
        let result = manager.unban_chat_user(1, "user1", "mod1").await;
        assert!(result.is_ok());
        assert!(!manager.is_banned(1, "user1").await);
    }

    #[tokio::test]
    async fn test_mute_user() {
        let manager = ChatModerationManager::new();
        let result = manager.mute_user(1, "user1", "mod1", Some(5)).await;
        assert!(result.is_ok());
        assert!(manager.is_muted(1, "user1").await);
    }

    #[tokio::test]
    async fn test_slow_mode() {
        let manager = ChatModerationManager::new();
        let result = manager.set_slow_mode(1, true, 5, "mod1").await;
        assert!(result.is_ok());
        assert!(manager.is_slow_mode_active(1).await);
    }

    #[tokio::test]
    async fn test_word_filter() {
        let manager = ChatModerationManager::new();
        let filter_id = manager.add_word_filter(1, "badword", "***", false, "mod1")
            .await
            .unwrap();
        
        let filters = manager.get_word_filters(1).await;
        assert_eq!(filters.len(), 1);
        assert_eq!(filters[0].id, filter_id);
    }

    #[tokio::test]
    async fn test_moderate_message_with_filter() {
        let manager = ChatModerationManager::new();
        manager.add_word_filter(1, "spam", "****", false, "mod1").await.ok();
        
        let result = manager.moderate_chat_message(1, "user1", "this is spam").await.unwrap();
        assert!(result.allowed);
        assert_eq!(result.moderated_text, "this is ****");
        assert_eq!(result.filtered_words, vec!["spam"]);
    }

    #[tokio::test]
    async fn test_banned_user_cannot_send_message() {
        let manager = ChatModerationManager::new();
        manager.ban_chat_user(1, "user1", "spam", "mod1", None).await.ok();
        
        let result = manager.moderate_chat_message(1, "user1", "hello").await.unwrap();
        assert!(!result.allowed);
        assert_eq!(result.reason, Some("User is banned from chat".to_string()));
    }

    #[tokio::test]
    async fn test_moderation_logs() {
        let manager = ChatModerationManager::new();
        manager.ban_chat_user(1, "user1", "spam", "mod1", None).await.ok();
        manager.mute_user(1, "user2", "mod1", None).await.ok();
        
        let logs = manager.get_moderation_logs(1, 10).await;
        assert_eq!(logs.len(), 2);
    }
}
