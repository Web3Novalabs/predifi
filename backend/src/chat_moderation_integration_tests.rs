//! Integration tests for the chat moderation system
//!
//! Tests cover the full lifecycle of moderation operations:
//! - Banning and unbanning users
//! - Muting and unmuting users
//! - Configuring slow mode
//! - Creating and managing word filters
//! - Moderating messages with various configurations
//! - Audit trail logging

#[cfg(test)]
mod tests {
    use predifi_backend::chat_moderation::{ChatModerationManager, ModerationError, ModerationAction};
    use chrono::Utc;

    #[tokio::test]
    async fn test_complete_ban_lifecycle() {
        let manager = ChatModerationManager::new();
        let pool_id = 1u64;
        let user = "0x123abc";
        let moderator = "0xmod123";

        // User should not be banned initially
        assert!(!manager.is_banned(pool_id, user).await);

        // Ban user
        let result = manager.ban_chat_user(pool_id, user, "spam", moderator, None).await;
        assert!(result.is_ok());

        // User should now be banned
        assert!(manager.is_banned(pool_id, user).await);

        // Cannot ban same user twice
        let result = manager.ban_chat_user(pool_id, user, "spam", moderator, None).await;
        assert!(matches!(result, Err(ModerationError::AlreadyBanned)));

        // Unban user
        let result = manager.unban_chat_user(pool_id, user, moderator).await;
        assert!(result.is_ok());

        // User should no longer be banned
        assert!(!manager.is_banned(pool_id, user).await);

        // Should have 2 log entries
        let logs = manager.get_moderation_logs(pool_id, 10).await;
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[1].action, ModerationAction::Ban);
        assert_eq!(logs[0].action, ModerationAction::Unban);
    }

    #[tokio::test]
    async fn test_mute_lifecycle() {
        let manager = ChatModerationManager::new();
        let pool_id = 2u64;
        let user = "0x456def";
        let moderator = "0xmod456";

        // User should not be muted initially
        assert!(!manager.is_muted(pool_id, user).await);

        // Mute user for 5 minutes
        let result = manager.mute_user(pool_id, user, moderator, Some(5)).await;
        assert!(result.is_ok());

        // User should now be muted
        assert!(manager.is_muted(pool_id, user).await);

        // Unmute user
        let result = manager.unmute_user(pool_id, user, moderator).await;
        assert!(result.is_ok());

        // User should no longer be muted
        assert!(!manager.is_muted(pool_id, user).await);
    }

    #[tokio::test]
    async fn test_slow_mode_configuration() {
        let manager = ChatModerationManager::new();
        let pool_id = 3u64;
        let moderator = "0xmod789";

        // Slow mode should not be active initially
        assert!(!manager.is_slow_mode_active(pool_id).await);

        // Enable slow mode
        let result = manager.set_slow_mode(pool_id, true, 5, moderator).await;
        assert!(result.is_ok());

        // Slow mode should now be active
        assert!(manager.is_slow_mode_active(pool_id).await);

        // Check configuration
        let config = manager.get_slow_mode(pool_id).await;
        assert!(config.is_some());
        let config = config.unwrap();
        assert!(config.enabled);
        assert_eq!(config.seconds_between_messages, 5);

        // Disable slow mode
        let result = manager.set_slow_mode(pool_id, false, 0, moderator).await;
        assert!(result.is_ok());

        // Slow mode should now be inactive
        assert!(!manager.is_slow_mode_active(pool_id).await);
    }

    #[tokio::test]
    async fn test_word_filter_lifecycle() {
        let manager = ChatModerationManager::new();
        let pool_id = 4u64;
        let moderator = "0xmod111";

        // Should have no filters initially
        let filters = manager.get_word_filters(pool_id).await;
        assert_eq!(filters.len(), 0);

        // Add first filter
        let filter_id1 = manager.add_word_filter(
            pool_id,
            "spam",
            "****",
            false,
            moderator,
        ).await.unwrap();

        // Add second filter
        let filter_id2 = manager.add_word_filter(
            pool_id,
            "badword",
            "[filtered]",
            true,
            moderator,
        ).await.unwrap();

        // Should now have 2 filters
        let filters = manager.get_word_filters(pool_id).await;
        assert_eq!(filters.len(), 2);

        // Remove first filter
        let result = manager.remove_word_filter(pool_id, &filter_id1, moderator).await;
        assert!(result.is_ok());

        // Should now have 1 filter
        let filters = manager.get_word_filters(pool_id).await;
        assert_eq!(filters.len(), 1);
        assert_eq!(filters[0].id, filter_id2);
    }

    #[tokio::test]
    async fn test_message_moderation_with_filters() {
        let manager = ChatModerationManager::new();
        let pool_id = 5u64;
        let user = "0x777aaa";
        let moderator = "0xmod222";

        // Add filters
        manager.add_word_filter(pool_id, "spam", "****", false, moderator).await.ok();
        manager.add_word_filter(pool_id, "BadWord", "[X]", true, moderator).await.ok();

        // Test case-insensitive filter
        let result = manager.moderate_chat_message(
            pool_id,
            user,
            "this is SPAM content",
        ).await.unwrap();
        assert!(result.allowed);
        assert_eq!(result.moderated_text, "this is **** content");
        assert_eq!(result.filtered_words, vec!["spam"]);

        // Test case-sensitive filter with exact match
        let result = manager.moderate_chat_message(
            pool_id,
            user,
            "this contains BadWord",
        ).await.unwrap();
        assert!(result.allowed);
        assert!(result.moderated_text.contains("[X]"));

        // Test case-sensitive filter with no match (different case)
        let result = manager.moderate_chat_message(
            pool_id,
            user,
            "this contains badword",
        ).await.unwrap();
        assert!(result.allowed);
        // Should not be filtered because case doesn't match
        assert_eq!(result.filtered_words.len(), 0);

        // Test multiple filters in one message
        let result = manager.moderate_chat_message(
            pool_id,
            user,
            "this is spam and BadWord",
        ).await.unwrap();
        assert!(result.allowed);
        assert_eq!(result.filtered_words.len(), 2);
    }

    #[tokio::test]
    async fn test_banned_user_cannot_send_message() {
        let manager = ChatModerationManager::new();
        let pool_id = 6u64;
        let user = "0x888bbb";
        let moderator = "0xmod333";

        // Ban the user
        manager.ban_chat_user(pool_id, user, "spam", moderator, None).await.ok();

        // Try to moderate a message from banned user
        let result = manager.moderate_chat_message(
            pool_id,
            user,
            "hello world",
        ).await.unwrap();

        assert!(!result.allowed);
        assert_eq!(result.reason, Some("User is banned from chat".to_string()));
        assert!(result.moderated_text.is_empty());
    }

    #[tokio::test]
    async fn test_muted_user_cannot_send_message() {
        let manager = ChatModerationManager::new();
        let pool_id = 7u64;
        let user = "0x999ccc";
        let moderator = "0xmod444";

        // Mute the user
        manager.mute_user(pool_id, user, moderator, Some(5)).await.ok();

        // Try to moderate a message from muted user
        let result = manager.moderate_chat_message(
            pool_id,
            user,
            "hello world",
        ).await.unwrap();

        assert!(!result.allowed);
        assert_eq!(result.reason, Some("User is muted".to_string()));
    }

    #[tokio::test]
    async fn test_slow_mode_rate_limiting() {
        let manager = ChatModerationManager::new();
        let pool_id = 8u64;
        let user = "0xdddee";
        let moderator = "0xmod555";

        // Enable slow mode with 2 second delay
        manager.set_slow_mode(pool_id, true, 2, moderator).await.ok();

        // First message should be allowed
        let result = manager.moderate_chat_message(pool_id, user, "first message").await.unwrap();
        assert!(result.allowed);

        // Immediate second message should be blocked
        let result = manager.moderate_chat_message(pool_id, user, "second message").await.unwrap();
        assert!(!result.allowed);
        assert!(result.reason.as_ref().unwrap().contains("Slow mode active"));

        // Wait a bit and try again (but not long enough)
        tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
        let result = manager.moderate_chat_message(pool_id, user, "third message").await.unwrap();
        assert!(!result.allowed);

        // Wait long enough
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
        let result = manager.moderate_chat_message(pool_id, user, "fourth message").await.unwrap();
        assert!(result.allowed);
    }

    #[tokio::test]
    async fn test_banned_users_list() {
        let manager = ChatModerationManager::new();
        let pool_id = 9u64;
        let moderator = "0xmod666";

        // Ban multiple users
        manager.ban_chat_user(pool_id, "0xuser1", "spam", moderator, None).await.ok();
        manager.ban_chat_user(pool_id, "0xuser2", "harassment", moderator, None).await.ok();
        manager.ban_chat_user(pool_id, "0xuser3", "ads", moderator, None).await.ok();

        // Get banned users
        let banned = manager.get_banned_users(pool_id).await;
        assert_eq!(banned.len(), 3);
        assert!(banned.contains(&"0xuser1".to_string()));
        assert!(banned.contains(&"0xuser2".to_string()));
        assert!(banned.contains(&"0xuser3".to_string()));

        // Unban one user
        manager.unban_chat_user(pool_id, "0xuser2", moderator).await.ok();

        // Get banned users again
        let banned = manager.get_banned_users(pool_id).await;
        assert_eq!(banned.len(), 2);
        assert!(!banned.contains(&"0xuser2".to_string()));
    }

    #[tokio::test]
    async fn test_muted_users_list() {
        let manager = ChatModerationManager::new();
        let pool_id = 10u64;
        let moderator = "0xmod777";

        // Mute multiple users
        manager.mute_user(pool_id, "0xuser1", moderator, Some(5)).await.ok();
        manager.mute_user(pool_id, "0xuser2", moderator, Some(10)).await.ok();

        // Get muted users
        let muted = manager.get_muted_users(pool_id).await;
        assert_eq!(muted.len(), 2);
        assert!(muted.contains(&"0xuser1".to_string()));
        assert!(muted.contains(&"0xuser2".to_string()));

        // Unmute one user
        manager.unmute_user(pool_id, "0xuser1", moderator).await.ok();

        // Get muted users again
        let muted = manager.get_muted_users(pool_id).await;
        assert_eq!(muted.len(), 1);
        assert!(!muted.contains(&"0xuser1".to_string()));
    }

    #[tokio::test]
    async fn test_moderation_logs_tracking() {
        let manager = ChatModerationManager::new();
        let pool_id = 11u64;
        let moderator = "0xmod888";

        // Perform various moderation actions
        manager.ban_chat_user(pool_id, "0xuser1", "spam", moderator, None).await.ok();
        manager.mute_user(pool_id, "0xuser2", moderator, Some(5)).await.ok();
        manager.set_slow_mode(pool_id, true, 3, moderator).await.ok();
        manager.add_word_filter(pool_id, "badword", "****", false, moderator).await.ok();

        // Get logs
        let logs = manager.get_moderation_logs(pool_id, 10).await;
        assert_eq!(logs.len(), 4);

        // Verify log entries (most recent first due to reverse order)
        assert_eq!(logs[0].action, ModerationAction::WordFilterAdded);
        assert_eq!(logs[1].action, ModerationAction::SlowModeEnabled);
        assert_eq!(logs[2].action, ModerationAction::Mute);
        assert_eq!(logs[3].action, ModerationAction::Ban);

        // All logs should have the same pool_id
        for log in &logs {
            assert_eq!(log.pool_id, pool_id);
        }
    }

    #[tokio::test]
    async fn test_moderation_isolation_between_pools() {
        let manager = ChatModerationManager::new();
        let moderator = "0xmod999";

        // Ban user in pool 1
        manager.ban_chat_user(1, "0xuser1", "spam", moderator, None).await.ok();

        // User should be banned in pool 1
        assert!(manager.is_banned(1, "0xuser1").await);

        // But allowed in pool 2
        assert!(!manager.is_banned(2, "0xuser1").await);

        // Message moderation should respect pool isolation
        let result = manager.moderate_chat_message(1, "0xuser1", "hello").await.unwrap();
        assert!(!result.allowed);

        let result = manager.moderate_chat_message(2, "0xuser1", "hello").await.unwrap();
        assert!(result.allowed);
    }

    #[tokio::test]
    async fn test_concurrent_operations() {
        let manager = std::sync::Arc::new(ChatModerationManager::new());
        let pool_id = 12u64;
        let moderator = "0xmod1000";

        // Spawn multiple concurrent tasks
        let mut handles = vec![];

        for i in 0..10 {
            let mgr = manager.clone();
            let handle = tokio::spawn(async move {
                let user = format!("0xuser{}", i);
                mgr.ban_chat_user(pool_id, &user, "concurrent test", moderator, None).await
            });
            handles.push(handle);
        }

        // Wait for all tasks to complete
        for handle in handles {
            let result = handle.await.unwrap();
            assert!(result.is_ok());
        }

        // Verify all users were banned
        let banned = manager.get_banned_users(pool_id).await;
        assert_eq!(banned.len(), 10);
    }
}
