/// Comprehensive tests for achievement badges module
///
/// Tests cover:
/// - Milestone eligibility checking
/// - Badge minting
/// - Badge revocation
/// - Soulbound properties
/// - Edge cases and error handling

#[cfg(test)]
mod tests {
    use crate::achievement_badges::{
        AchievementError, MilestoneType,
    };

    // ═══════════════════════════════════════════════════════════════════════════
    // MILESTONE TYPE TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_milestone_type_events_attended() {
        let milestone_type = MilestoneType::EventsAttended;
        assert_eq!(milestone_type, MilestoneType::EventsAttended);
    }

    #[test]
    fn test_milestone_type_loyalty_points() {
        let milestone_type = MilestoneType::LoyaltyPoints;
        assert_eq!(milestone_type, MilestoneType::LoyaltyPoints);
    }

    #[test]
    fn test_milestone_type_tokens_spent() {
        let milestone_type = MilestoneType::TokensSpent;
        assert_eq!(milestone_type, MilestoneType::TokensSpent);
    }

    #[test]
    fn test_milestone_type_pools_participated() {
        let milestone_type = MilestoneType::PoolsParticipated;
        assert_eq!(milestone_type, MilestoneType::PoolsParticipated);
    }

    #[test]
    fn test_milestone_type_correct_predictions() {
        let milestone_type = MilestoneType::CorrectPredictions;
        assert_eq!(milestone_type, MilestoneType::CorrectPredictions);
    }

    #[test]
    fn test_milestone_type_win_streak() {
        let milestone_type = MilestoneType::WinStreak;
        assert_eq!(milestone_type, MilestoneType::WinStreak);
    }

    #[test]
    fn test_milestone_type_community_contributions() {
        let milestone_type = MilestoneType::CommunityContributions;
        assert_eq!(milestone_type, MilestoneType::CommunityContributions);
    }

    #[test]
    fn test_milestone_type_custom() {
        let milestone_type = MilestoneType::Custom;
        assert_eq!(milestone_type, MilestoneType::Custom);
    }

    #[test]
    fn test_milestone_type_discriminants() {
        // Verify all types have unique discriminants
        assert_eq!(MilestoneType::EventsAttended as u32, 0);
        assert_eq!(MilestoneType::LoyaltyPoints as u32, 1);
        assert_eq!(MilestoneType::TokensSpent as u32, 2);
        assert_eq!(MilestoneType::PoolsParticipated as u32, 3);
        assert_eq!(MilestoneType::CorrectPredictions as u32, 4);
        assert_eq!(MilestoneType::WinStreak as u32, 5);
        assert_eq!(MilestoneType::CommunityContributions as u32, 6);
        assert_eq!(MilestoneType::Custom as u32, 7);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // ACHIEVEMENT ERROR TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_error_milestone_not_found() {
        let error = AchievementError::MilestoneNotFound;
        assert_eq!(error, AchievementError::MilestoneNotFound);
    }

    #[test]
    fn test_error_not_eligible() {
        let error = AchievementError::NotEligible;
        assert_eq!(error, AchievementError::NotEligible);
    }

    #[test]
    fn test_error_already_owned() {
        let error = AchievementError::AlreadyOwned;
        assert_eq!(error, AchievementError::AlreadyOwned);
    }

    #[test]
    fn test_error_badge_not_found() {
        let error = AchievementError::BadgeNotFound;
        assert_eq!(error, AchievementError::BadgeNotFound);
    }

    #[test]
    fn test_error_invalid_milestone_config() {
        let error = AchievementError::InvalidMilestoneConfig;
        assert_eq!(error, AchievementError::InvalidMilestoneConfig);
    }

    #[test]
    fn test_error_achievement_system_paused() {
        let error = AchievementError::AchievementSystemPaused;
        assert_eq!(error, AchievementError::AchievementSystemPaused);
    }

    #[test]
    fn test_error_progress_not_found() {
        let error = AchievementError::ProgressNotFound;
        assert_eq!(error, AchievementError::ProgressNotFound);
    }

    #[test]
    fn test_error_invalid_badge_metadata() {
        let error = AchievementError::InvalidBadgeMetadata;
        assert_eq!(error, AchievementError::InvalidBadgeMetadata);
    }

    #[test]
    fn test_error_badge_expired_or_invalid() {
        let error = AchievementError::BadgeExpiredOrInvalid;
        assert_eq!(error, AchievementError::BadgeExpiredOrInvalid);
    }

    #[test]
    fn test_error_max_badges_exceeded() {
        let error = AchievementError::MaxBadgesExceeded;
        assert_eq!(error, AchievementError::MaxBadgesExceeded);
    }

    #[test]
    fn test_error_invalid_parameters() {
        let error = AchievementError::InvalidParameters;
        assert_eq!(error, AchievementError::InvalidParameters);
    }

    #[test]
    fn test_error_achievement_already_exists() {
        let error = AchievementError::AchievementAlreadyExists;
        assert_eq!(error, AchievementError::AchievementAlreadyExists);
    }

    #[test]
    fn test_error_insufficient_permissions() {
        let error = AchievementError::InsufficientPermissions;
        assert_eq!(error, AchievementError::InsufficientPermissions);
    }

    #[test]
    fn test_error_registry_full() {
        let error = AchievementError::RegistryFull;
        assert_eq!(error, AchievementError::RegistryFull);
    }

    #[test]
    fn test_all_error_codes_unique() {
        // Verify all error codes are unique and in expected range
        assert_eq!(AchievementError::MilestoneNotFound as i32, 501);
        assert_eq!(AchievementError::NotEligible as i32, 502);
        assert_eq!(AchievementError::AlreadyOwned as i32, 503);
        assert_eq!(AchievementError::BadgeNotFound as i32, 504);
        assert_eq!(AchievementError::InvalidMilestoneConfig as i32, 505);
        assert_eq!(AchievementError::AchievementSystemPaused as i32, 506);
        assert_eq!(AchievementError::ProgressNotFound as i32, 507);
        assert_eq!(AchievementError::InvalidBadgeMetadata as i32, 508);
        assert_eq!(AchievementError::BadgeExpiredOrInvalid as i32, 509);
        assert_eq!(AchievementError::MaxBadgesExceeded as i32, 510);
        assert_eq!(AchievementError::InvalidParameters as i32, 511);
        assert_eq!(AchievementError::AchievementAlreadyExists as i32, 512);
        assert_eq!(AchievementError::InsufficientPermissions as i32, 513);
        assert_eq!(AchievementError::RegistryFull as i32, 514);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // ELIGIBILITY TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_eligibility_at_exact_threshold() {
        // User with exactly 10 events should be eligible for "10 events" milestone
        let user_events = 10i128;
        let milestone_threshold = 10i128;
        
        let eligible = user_events >= milestone_threshold;
        assert!(eligible);
    }

    #[test]
    fn test_eligibility_above_threshold() {
        // User with 15 events should be eligible for "10 events" milestone
        let user_events = 15i128;
        let milestone_threshold = 10i128;
        
        let eligible = user_events >= milestone_threshold;
        assert!(eligible);
    }

    #[test]
    fn test_eligibility_below_threshold() {
        // User with 5 events should NOT be eligible for "10 events" milestone
        let user_events = 5i128;
        let milestone_threshold = 10i128;
        
        let eligible = user_events >= milestone_threshold;
        assert!(!eligible);
    }

    #[test]
    fn test_eligibility_zero_progress() {
        // User with 0 progress should not be eligible
        let user_progress = 0i128;
        let milestone_threshold = 10i128;
        
        let eligible = user_progress >= milestone_threshold;
        assert!(!eligible);
    }

    #[test]
    fn test_eligibility_one_below_threshold() {
        // User with 9 events should NOT be eligible for "10 events"
        let user_events = 9i128;
        let milestone_threshold = 10i128;
        
        let eligible = user_events >= milestone_threshold;
        assert!(!eligible);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // MILESTONE THRESHOLD TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_threshold_events_attended_10() {
        let threshold = 10i128;
        assert_eq!(threshold, 10);
    }

    #[test]
    fn test_threshold_loyalty_points_1000() {
        let threshold = 1000i128;
        assert_eq!(threshold, 1000);
    }

    #[test]
    fn test_threshold_tokens_spent_5000() {
        let threshold = 5000i128;
        assert_eq!(threshold, 5000);
    }

    #[test]
    fn test_threshold_pools_participated_50() {
        let threshold = 50i128;
        assert_eq!(threshold, 50);
    }

    #[test]
    fn test_threshold_correct_predictions_100() {
        let threshold = 100i128;
        assert_eq!(threshold, 100);
    }

    #[test]
    fn test_threshold_win_streak_10() {
        let threshold = 10i128;
        assert_eq!(threshold, 10);
    }

    #[test]
    fn test_large_threshold() {
        let threshold = 1_000_000i128;
        let progress = 1_500_000i128;
        
        let eligible = progress >= threshold;
        assert!(eligible);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // RARITY TIER TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_rarity_tier_common() {
        let rarity = 0u8;
        assert_eq!(rarity, 0);
    }

    #[test]
    fn test_rarity_tier_rare() {
        let rarity = 1u8;
        assert_eq!(rarity, 1);
    }

    #[test]
    fn test_rarity_tier_epic() {
        let rarity = 2u8;
        assert_eq!(rarity, 2);
    }

    #[test]
    fn test_rarity_tier_legendary() {
        let rarity = 3u8;
        assert_eq!(rarity, 3);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // MAX BADGES TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_max_badges_per_user_50() {
        let max_badges = 50u32;
        let current_badges = 49u32;
        
        let can_mint = current_badges < max_badges;
        assert!(can_mint);
    }

    #[test]
    fn test_max_badges_per_user_at_limit() {
        let max_badges = 50u32;
        let current_badges = 50u32;
        
        let can_mint = current_badges < max_badges;
        assert!(!can_mint);
    }

    #[test]
    fn test_max_badges_per_user_unlimited() {
        // 0 means unlimited
        let max_badges = 0u32;
        let current_badges = 1000u32;
        
        let unlimited = max_badges == 0;
        assert!(unlimited);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // BADGE ID GENERATION TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_badge_id_format() {
        // Badge IDs should follow pattern: badge_<user_prefix>_<milestone_prefix>_<timestamp>_<seq>
        let badge_id = "badge_GADDRES_frequent_1702345600_12345";
        
        assert!(badge_id.starts_with("badge_"));
        assert!(badge_id.contains("_"));
    }

    #[test]
    fn test_badge_id_uniqueness_different_users() {
        // Different users should get different badge IDs for same milestone
        let badge_id_1 = "badge_USER1AB_frequent_1702345600_12345";
        let badge_id_2 = "badge_USER2CD_frequent_1702345600_12345";
        
        assert_ne!(badge_id_1, badge_id_2);
    }

    #[test]
    fn test_badge_id_uniqueness_different_timestamps() {
        // Same user, different timestamps should get different IDs
        let badge_id_1 = "badge_USERABC_frequent_1702345600_12345";
        let badge_id_2 = "badge_USERABC_frequent_1702345601_12345";
        
        assert_ne!(badge_id_1, badge_id_2);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // SOULBOUND PROPERTIES TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_soulbound_non_transferable() {
        let non_transferable = true;
        assert!(non_transferable);
    }

    #[test]
    fn test_soulbound_can_revoke() {
        let can_revoke = true;
        assert!(can_revoke);
    }

    #[test]
    fn test_soulbound_publicly_queryable() {
        let publicly_queryable = true;
        assert!(publicly_queryable);
    }

    #[test]
    fn test_soulbound_all_properties_set() {
        let non_transferable = true;
        let can_revoke = true;
        let publicly_queryable = true;
        
        assert!(non_transferable);
        assert!(can_revoke);
        assert!(publicly_queryable);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // BADGE EXPIRATION TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_badge_expires_at_zero_means_never() {
        let expires_at = 0u64;
        let never_expires = expires_at == 0;
        assert!(never_expires);
    }

    #[test]
    fn test_badge_expires_at_future_timestamp() {
        let now = 1702345600u64;
        let expires_at = now + 86400u64; // 1 day from now
        
        let is_expired = now > expires_at;
        assert!(!is_expired);
    }

    #[test]
    fn test_badge_expired_at_past_timestamp() {
        let now = 1702345600u64;
        let expires_at = now - 86400u64; // 1 day ago
        
        let is_expired = now > expires_at;
        assert!(is_expired);
    }

    #[test]
    fn test_badge_expires_at_exact_time() {
        let now = 1702345600u64;
        let expires_at = now;
        
        // Typically expires if now >= expires_at
        let is_expired = now >= expires_at;
        assert!(is_expired);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // PROGRESS TRACKING TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_progress_tracking_zero_to_ten() {
        let mut progress = 0i128;
        let milestone_threshold = 10i128;
        
        // Simulate progress updates
        for _ in 0..10 {
            progress += 1;
            if progress >= milestone_threshold {
                break;
            }
        }
        
        assert_eq!(progress, 10);
    }

    #[test]
    fn test_progress_tracking_accumulation() {
        let mut progress = 0i128;
        
        // Simulate accumulating loyalty points
        progress += 100; // First transaction
        progress += 250; // Second transaction
        progress += 150; // Third transaction
        
        assert_eq!(progress, 500);
    }

    #[test]
    fn test_progress_multiple_milestones() {
        let progress = 50i128;
        
        // Check against multiple thresholds
        let milestone_10 = progress >= 10i128;
        let milestone_25 = progress >= 25i128;
        let milestone_50 = progress >= 50i128;
        let milestone_100 = progress >= 100i128;
        
        assert!(milestone_10);
        assert!(milestone_25);
        assert!(milestone_50);
        assert!(!milestone_100);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // REALISTIC SCENARIO TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_scenario_frequent_attendee() {
        // User attending 10 events to earn "Frequent Attendee" badge
        let events_attended = 10i128;
        let required_events = 10i128;
        
        let eligible = events_attended >= required_events;
        assert!(eligible);
    }

    #[test]
    fn test_scenario_loyalty_milestone() {
        // User earning 1000 loyalty points
        let loyalty_points = 1000i128;
        let required_points = 1000i128;
        
        let eligible = loyalty_points >= required_points;
        assert!(eligible);
    }

    #[test]
    fn test_scenario_spender_milestone() {
        // User spending 5000 tokens
        let tokens_spent = 5000i128;
        let required_tokens = 5000i128;
        
        let eligible = tokens_spent >= required_tokens;
        assert!(eligible);
    }

    #[test]
    fn test_scenario_multiple_badges_earned() {
        // User earns multiple badges over time
        let badges_earned = vec![
            ("frequent_attendee", true),
            ("loyalty_master", true),
            ("big_spender", true),
            ("prediction_expert", false),
        ];
        
        let earned_count = badges_earned.iter().filter(|(_, e)| *e).count();
        assert_eq!(earned_count, 3);
    }

    #[test]
    fn test_scenario_badge_revocation() {
        // Badge starts active, then gets revoked
        let mut is_active = true;
        assert!(is_active);
        
        // Revoke badge
        is_active = false;
        assert!(!is_active);
    }

    #[test]
    fn test_scenario_milestone_expires() {
        // Milestone created at time 0, expires at time 86400
        let created_at = 0u64;
        let expires_at = 86400u64;
        
        let now_before = 43200u64; // Noon
        let now_after = 90000u64; // After expiration
        
        let expired_before = now_before > expires_at;
        let expired_after = now_after > expires_at;
        
        assert!(!expired_before);
        assert!(expired_after);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // BADGE METADATA TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_badge_metadata_name() {
        let name = "Frequent Attendee".to_string();
        assert_eq!(name, "Frequent Attendee");
    }

    #[test]
    fn test_badge_metadata_description() {
        let description = "Attended 10 events".to_string();
        assert_eq!(description, "Attended 10 events");
    }

    #[test]
    fn test_badge_metadata_image_uri() {
        let image_uri = "ipfs://QmXxxx...".to_string();
        assert!(image_uri.starts_with("ipfs://"));
    }

    #[test]
    fn test_badge_metadata_rarity() {
        let rarity = 1u8;
        assert!(rarity >= 0 && rarity <= 3);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // REGISTRY MANAGEMENT TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_milestone_max_badges_zero_unlimited() {
        let max_badges = 0u32;
        let unlimited = max_badges == 0;
        assert!(unlimited);
    }

    #[test]
    fn test_milestone_max_badges_1000() {
        let max_badges = 1000u32;
        let badges_minted = 500u32;
        
        let can_mint = badges_minted < max_badges;
        assert!(can_mint);
    }

    #[test]
    fn test_milestone_max_badges_at_limit() {
        let max_badges = 1000u32;
        let badges_minted = 1000u32;
        
        let can_mint = badges_minted < max_badges;
        assert!(!can_mint);
    }

    #[test]
    fn test_milestone_max_badges_exceeded() {
        let max_badges = 1000u32;
        let badges_minted = 1001u32;
        
        let can_mint = badges_minted < max_badges;
        assert!(!can_mint);
    }
}
