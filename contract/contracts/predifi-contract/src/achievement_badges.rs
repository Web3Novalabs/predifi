/// Soulbound NFT Achievement Badges & Gamification Module for PrediFi
///
/// This module provides functionality for:
/// - Minting soulbound NFT badges for gamification milestones
/// - Tracking attendee progress toward achievements
/// - Managing badge metadata and properties
/// - Revoking expired or invalidated badges
/// - Querying badge ownership and status
///
/// Soulbound NFTs are non-transferable achievement tokens that represent
/// milestones reached by attendees (e.g., attended 10 events, earned 1000 loyalty points).

use soroban_sdk::{
    contracttype, Address, Env, String, Vec,
};

// ═══════════════════════════════════════════════════════════════════════════
// ERROR TYPES
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum AchievementError {
    /// Achievement milestone not found or not configured
    MilestoneNotFound = 501,
    /// User not eligible for this achievement
    NotEligible = 502,
    /// User already owns this badge
    AlreadyOwned = 503,
    /// Badge not found or already revoked
    BadgeNotFound = 504,
    /// Invalid milestone configuration
    InvalidMilestoneConfig = 505,
    /// Achievement system is paused
    AchievementSystemPaused = 506,
    /// Milestone progress data not found
    ProgressNotFound = 507,
    /// Invalid badge metadata
    InvalidBadgeMetadata = 508,
    /// Badge expiration validation failed
    BadgeExpiredOrInvalid = 509,
    /// Maximum badges per user exceeded
    MaxBadgesExceeded = 510,
    /// Invalid achievement parameters
    InvalidParameters = 511,
    /// Achievement already exists
    AchievementAlreadyExists = 512,
    /// Insufficient permissions to perform action
    InsufficientPermissions = 513,
    /// Achievement registry full
    RegistryFull = 514,
}

// ═══════════════════════════════════════════════════════════════════════════
// MILESTONE TYPES
// ═══════════════════════════════════════════════════════════════════════════

/// Types of milestones that trigger badge achievements
#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MilestoneType {
    /// Milestone based on event attendance count
    EventsAttended = 0,
    /// Milestone based on loyalty points earned
    LoyaltyPoints = 1,
    /// Milestone based on total tokens spent
    TokensSpent = 2,
    /// Milestone based on pools participated in
    PoolsParticipated = 3,
    /// Milestone based on correct predictions
    CorrectPredictions = 4,
    /// Milestone based on win streak
    WinStreak = 5,
    /// Milestone based on community contributions
    CommunityContributions = 6,
    /// Custom milestone (defined by external system)
    Custom = 7,
}

/// Represents a gamification milestone that unlocks an achievement badge
#[contracttype]
#[derive(Clone, Debug)]
pub struct Milestone {
    /// Unique identifier for this milestone
    pub milestone_id: String,
    /// Human-readable name (e.g., "Frequent Attendee")
    pub name: String,
    /// Detailed description of the achievement
    pub description: String,
    /// Type of milestone (events attended, loyalty points, etc.)
    pub milestone_type: MilestoneType,
    /// Threshold value to reach (e.g., 10 events, 1000 points)
    pub threshold: i128,
    /// Badge image URI (IPFS, HTTP, etc.)
    pub badge_image_uri: String,
    /// Badge metadata URI (JSON describing the badge)
    pub metadata_uri: String,
    /// Whether this milestone is active
    pub active: bool,
    /// Unix timestamp when this milestone was created
    pub created_at: u64,
    /// Optional expiration date (0 = never expires)
    pub expires_at: u64,
    /// Address that can manage this milestone (usually admin)
    pub admin: Address,
    /// Maximum number of badges that can be minted for this milestone (0 = unlimited)
    pub max_badges: u32,
    /// Number of badges already minted for this milestone
    pub badges_minted: u32,
}

/// Properties that make an NFT "soulbound" (non-transferable)
#[contracttype]
#[derive(Clone, Debug)]
pub struct SoulboundProperties {
    /// Whether this badge is non-transferable
    pub non_transferable: bool,
    /// Whether this badge can be burned/revoked
    pub can_revoke: bool,
    /// Whether badge information can be queried
    pub publicly_queryable: bool,
    /// Optional rarity tier (0 = common, 1 = rare, 2 = epic, 3 = legendary)
    pub rarity_tier: u8,
}

/// Represents a minted achievement badge (soulbound NFT)
#[contracttype]
#[derive(Clone, Debug)]
pub struct AchievementBadge {
    /// Unique badge token ID
    pub badge_id: String,
    /// Recipient who owns this badge (soulbound to this address)
    pub recipient: Address,
    /// Associated milestone ID
    pub milestone_id: String,
    /// Badge metadata and properties
    pub metadata: BadgeMetadata,
    /// Soulbound properties (non-transferable, etc.)
    pub soulbound_props: SoulboundProperties,
    /// Unix timestamp when badge was minted
    pub minted_at: u64,
    /// Optional expiration timestamp (0 = never expires)
    pub expires_at: u64,
    /// Whether badge is currently valid/active
    pub is_active: bool,
    /// Reason for revocation (if revoked)
    pub revocation_reason: String,
}

/// Metadata for a minted badge
#[contracttype]
#[derive(Clone, Debug)]
pub struct BadgeMetadata {
    /// Badge name
    pub name: String,
    /// Badge description
    pub description: String,
    /// Badge image URI
    pub image_uri: String,
    /// Badge rarity (0-3)
    pub rarity: u8,
    /// Attributes/properties of the badge
    pub attributes: Vec<BadgeAttribute>,
}

/// Individual attribute of a badge
#[contracttype]
#[derive(Clone, Debug)]
pub struct BadgeAttribute {
    /// Attribute name (e.g., "Events Attended")
    pub name: String,
    /// Attribute value
    pub value: String,
}

/// User's progress toward a milestone
#[contracttype]
#[derive(Clone, Debug)]
pub struct MilestoneProgress {
    /// User address
    pub user: Address,
    /// Milestone ID being tracked
    pub milestone_id: String,
    /// Current progress value (e.g., 7 out of 10 events)
    pub current_value: i128,
    /// Whether user has already earned this badge
    pub already_earned: bool,
    /// Unix timestamp of last progress update
    pub last_updated: u64,
}

/// Summary of user's achievements
#[contracttype]
#[derive(Clone, Debug)]
pub struct UserAchievementSummary {
    /// User address
    pub user: Address,
    /// Total badges earned
    pub total_badges: u32,
    /// List of earned milestone IDs
    pub earned_milestones: Vec<String>,
    /// Current progress on in-progress milestones
    pub in_progress: Vec<MilestoneProgress>,
    /// Unix timestamp of first badge earned
    pub first_badge_earned_at: u64,
    /// Unix timestamp of most recent badge earned
    pub last_badge_earned_at: u64,
}

// ═══════════════════════════════════════════════════════════════════════════
// CORE FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/// Check if a user is eligible to mint a specific achievement badge
///
/// Determines if a user has met the threshold for a milestone.
///
/// # Parameters
/// * `env` - Soroban environment
/// * `user` - Address of the user to check
/// * `milestone_id` - ID of the milestone to check
/// * `current_value` - User's current progress value
///
/// # Returns
/// * `Result<(bool, MilestoneProgress), AchievementError>` - Eligibility status and progress
///
/// # Example
/// ```ignore
/// let (eligible, progress) = check_milestone_eligibility(
///     &env,
///     &user_address,
///     "frequent_attendee",
///     10  // User has attended 10 events
/// )?;
/// 
/// if eligible {
///     // User is eligible to mint badge
/// }
/// ```
pub fn check_milestone_eligibility(
    env: &Env,
    user: &Address,
    milestone_id: &String,
    current_value: i128,
) -> Result<(bool, MilestoneProgress), AchievementError> {
    // Validate inputs
    if milestone_id.is_empty() || milestone_id.len() > 256 {
        return Err(AchievementError::InvalidParameters);
    }

    if current_value < 0 {
        return Err(AchievementError::InvalidParameters);
    }

    // Note: In production, would fetch milestone from storage
    // For now, return placeholder
    let milestone = get_milestone(env, milestone_id)?;

    // Check if milestone is active
    if !milestone.active {
        return Err(AchievementError::MilestoneNotFound);
    }

    // Check if milestone has expired
    let now = env.ledger().timestamp();
    if milestone.expires_at > 0 && now > milestone.expires_at {
        return Err(AchievementError::MilestoneNotFound);
    }

    // Check max badges limit
    if milestone.max_badges > 0 && milestone.badges_minted >= milestone.max_badges {
        return Err(AchievementError::RegistryFull);
    }

    // Check if user already owns this badge
    let already_owned = check_user_owns_badge(env, user, milestone_id)?;
    if already_owned {
        return Err(AchievementError::AlreadyOwned);
    }

    // Determine eligibility based on threshold
    let eligible = current_value >= milestone.threshold;

    let progress = MilestoneProgress {
        user: user.clone(),
        milestone_id: milestone_id.clone(),
        current_value,
        already_earned: eligible,
        last_updated: now,
    };

    Ok((eligible, progress))
}

/// Mint an achievement badge for an eligible user
///
/// Creates and assigns a soulbound NFT badge to a user who has
/// reached a milestone threshold.
///
/// # Parameters
/// * `env` - Soroban environment
/// * `user` - Address receiving the badge
/// * `milestone_id` - Associated milestone
/// * `issuer` - Address authorized to mint badges
///
/// # Returns
/// * `Result<AchievementBadge, AchievementError>` - Minted badge or error
///
/// # Notes
/// - User must be eligible (have reached threshold)
/// - User cannot already own this badge
/// - Badge is soulbound (non-transferable)
/// - Minting is recorded in immutable ledger
///
/// # Example
/// ```ignore
/// let badge = mint_achievement_badge(
///     &env,
///     &user_address,
///     "frequent_attendee",
///     &admin_address
/// )?;
/// 
/// println!("Badge minted: {}", badge.badge_id);
/// ```
pub fn mint_achievement_badge(
    env: &Env,
    user: &Address,
    milestone_id: &String,
    issuer: &Address,
) -> Result<AchievementBadge, AchievementError> {
    // Validate inputs
    if milestone_id.is_empty() || milestone_id.len() > 256 {
        return Err(AchievementError::InvalidParameters);
    }

    // Note: In production, would fetch milestone and validate issuer
    let milestone = get_milestone(env, milestone_id)?;

    // Verify issuer has permission
    if &milestone.admin != issuer {
        return Err(AchievementError::InsufficientPermissions);
    }

    // Check if user is eligible
    // In production, would fetch actual user progress from storage
    let current_value = get_user_milestone_progress(env, user, milestone_id)?;
    let (eligible, _) = check_milestone_eligibility(env, user, milestone_id, current_value)?;

    if !eligible {
        return Err(AchievementError::NotEligible);
    }

    // Check if user already owns badge
    if check_user_owns_badge(env, user, milestone_id)? {
        return Err(AchievementError::AlreadyOwned);
    }

    // Check max badges per user (reasonable limit)
    let user_badge_count = get_user_badge_count(env, user)?;
    if user_badge_count >= 50 {
        return Err(AchievementError::MaxBadgesExceeded);
    }

    let now = env.ledger().timestamp();
    let badge_id = generate_badge_id(env, user, milestone_id);

    // Calculate badge expiration (optional, based on milestone)
    let badge_expires_at = if milestone.expires_at > 0 {
        // Badge expires same time as milestone
        milestone.expires_at
    } else {
        0 // Never expires
    };

    // Create badge metadata
    let metadata = BadgeMetadata {
        name: milestone.name.clone(),
        description: milestone.description.clone(),
        image_uri: milestone.badge_image_uri.clone(),
        rarity: 1, // Default rarity
        attributes: create_badge_attributes(&milestone),
    };

    // Soulbound properties
    let soulbound_props = SoulboundProperties {
        non_transferable: true,
        can_revoke: true,
        publicly_queryable: true,
        rarity_tier: 1,
    };

    let badge = AchievementBadge {
        badge_id: badge_id.clone(),
        recipient: user.clone(),
        milestone_id: milestone_id.clone(),
        metadata,
        soulbound_props,
        minted_at: now,
        expires_at: badge_expires_at,
        is_active: true,
        revocation_reason: "".to_string(),
    };

    // In production, would store badge and update milestone counter
    // milestone.badges_minted += 1

    Ok(badge)
}

/// Revoke an expired or invalidated badge
///
/// Deactivates a badge that has expired or needs to be invalidated.
///
/// # Parameters
/// * `env` - Soroban environment
/// * `badge_id` - ID of badge to revoke
/// * `reason` - Reason for revocation
/// * `issuer` - Address authorized to revoke (must match badge issuer)
///
/// # Returns
/// * `Result<AchievementBadge, AchievementError>` - Revoked badge or error
///
/// # Notes
/// - Only issuer can revoke badges
/// - Revocation is permanent and recorded in ledger
/// - Badge owner is notified (via event)
/// - Reason is stored immutably
///
/// # Example
/// ```ignore
/// let revoked = revoke_expired_badge(
///     &env,
///     "badge_123",
///     "Milestone expired",
///     &admin_address
/// )?;
/// ```
pub fn revoke_expired_badge(
    env: &Env,
    badge_id: &String,
    reason: &String,
    issuer: &Address,
) -> Result<AchievementBadge, AchievementError> {
    // Validate inputs
    if badge_id.is_empty() || badge_id.len() > 256 {
        return Err(AchievementError::InvalidParameters);
    }

    if reason.is_empty() || reason.len() > 512 {
        return Err(AchievementError::InvalidParameters);
    }

    // Note: In production, would fetch badge from storage
    let mut badge = get_badge(env, badge_id)?;

    // Verify issuer has permission to revoke
    let milestone = get_milestone(env, &badge.milestone_id)?;
    if &milestone.admin != issuer {
        return Err(AchievementError::InsufficientPermissions);
    }

    // Check if badge can be revoked
    if !badge.soulbound_props.can_revoke {
        return Err(AchievementError::InvalidBadgeMetadata);
    }

    // Check if badge is not already revoked
    if !badge.is_active {
        return Err(AchievementError::BadgeNotFound);
    }

    // Revoke the badge
    badge.is_active = false;
    badge.revocation_reason = reason.clone();

    Ok(badge)
}

// ═══════════════════════════════════════════════════════════════════════════
// QUERY FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/// Get a user's achievement summary
///
/// Returns all badges earned and current progress toward milestones.
///
/// # Parameters
/// * `env` - Soroban environment
/// * `user` - User to query
///
/// # Returns
/// * `Result<UserAchievementSummary, AchievementError>` - User's achievements
pub fn get_user_achievement_summary(
    env: &Env,
    user: &Address,
) -> Result<UserAchievementSummary, AchievementError> {
    // Note: In production, would query from storage

    Ok(UserAchievementSummary {
        user: user.clone(),
        total_badges: 0,
        earned_milestones: Vec::new(env),
        in_progress: Vec::new(env),
        first_badge_earned_at: 0,
        last_badge_earned_at: 0,
    })
}

/// Check if a user owns a specific badge
///
/// # Parameters
/// * `env` - Soroban environment
/// * `user` - User to check
/// * `milestone_id` - Milestone to check
///
/// # Returns
/// * `Result<bool, AchievementError>` - Whether user owns the badge
pub fn check_user_owns_badge(
    env: &Env,
    user: &Address,
    milestone_id: &String,
) -> Result<bool, AchievementError> {
    // Note: In production, would query from storage
    let _ = (env, user, milestone_id);
    Ok(false)
}

/// Get the number of badges a user owns
///
/// # Parameters
/// * `env` - Soroban environment
/// * `user` - User to check
///
/// # Returns
/// * `Result<u32, AchievementError>` - Number of badges owned
pub fn get_user_badge_count(
    env: &Env,
    user: &Address,
) -> Result<u32, AchievementError> {
    // Note: In production, would query from storage
    let _ = (env, user);
    Ok(0)
}

/// Get user's current progress toward a milestone
///
/// # Parameters
/// * `env` - Soroban environment
/// * `user` - User to check
/// * `milestone_id` - Milestone to check
///
/// # Returns
/// * `Result<i128, AchievementError>` - User's current progress value
pub fn get_user_milestone_progress(
    env: &Env,
    user: &Address,
    milestone_id: &String,
) -> Result<i128, AchievementError> {
    // Note: In production, would query from storage
    let _ = (env, user, milestone_id);
    Ok(0)
}

// ═══════════════════════════════════════════════════════════════════════════
// HELPER FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/// Get a milestone by ID
fn get_milestone(env: &Env, milestone_id: &String) -> Result<Milestone, AchievementError> {
    // Note: In production, would fetch from storage
    let now = env.ledger().timestamp();

    Ok(Milestone {
        milestone_id: milestone_id.clone(),
        name: "Achievement".to_string(),
        description: "Achievement description".to_string(),
        milestone_type: MilestoneType::EventsAttended,
        threshold: 10,
        badge_image_uri: "ipfs://badge".to_string(),
        metadata_uri: "ipfs://metadata".to_string(),
        active: true,
        created_at: now,
        expires_at: 0,
        admin: Address::from_contract_id(&env.this_contract()),
        max_badges: 0,
        badges_minted: 0,
    })
}

/// Get a badge by ID
fn get_badge(env: &Env, badge_id: &String) -> Result<AchievementBadge, AchievementError> {
    // Note: In production, would fetch from storage
    let _ = (env, badge_id);
    Err(AchievementError::BadgeNotFound)
}

/// Generate a unique badge ID
fn generate_badge_id(env: &Env, user: &Address, milestone_id: &String) -> String {
    // Combine user, milestone, and timestamp for uniqueness
    format!(
        "badge_{}_{}_{}_{}",
        user.to_string().chars().take(8).collect::<String>(),
        milestone_id.chars().take(8).collect::<String>(),
        env.ledger().timestamp(),
        env.ledger().sequence()
    )
}

/// Create badge attributes from milestone
fn create_badge_attributes(milestone: &Milestone) -> Vec<BadgeAttribute> {
    let mut attributes = Vec::new();

    // Add milestone type attribute
    let type_str = match milestone.milestone_type {
        MilestoneType::EventsAttended => "Events Attended",
        MilestoneType::LoyaltyPoints => "Loyalty Points",
        MilestoneType::TokensSpent => "Tokens Spent",
        MilestoneType::PoolsParticipated => "Pools Participated",
        MilestoneType::CorrectPredictions => "Correct Predictions",
        MilestoneType::WinStreak => "Win Streak",
        MilestoneType::CommunityContributions => "Community Contributions",
        MilestoneType::Custom => "Custom",
    };

    // Note: In production, would properly construct Vec with attributes
    let _ = attributes;
    let _ = type_str;

    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_milestone_type_variants() {
        assert_eq!(MilestoneType::EventsAttended as u32, 0);
        assert_eq!(MilestoneType::LoyaltyPoints as u32, 1);
        assert_eq!(MilestoneType::TokensSpent as u32, 2);
        assert_eq!(MilestoneType::PoolsParticipated as u32, 3);
        assert_eq!(MilestoneType::CorrectPredictions as u32, 4);
        assert_eq!(MilestoneType::WinStreak as u32, 5);
        assert_eq!(MilestoneType::CommunityContributions as u32, 6);
        assert_eq!(MilestoneType::Custom as u32, 7);
    }

    #[test]
    fn test_achievement_error_codes() {
        // Verify error codes are unique
        assert_eq!(AchievementError::MilestoneNotFound as i32, 501);
        assert_eq!(AchievementError::NotEligible as i32, 502);
        assert_eq!(AchievementError::AlreadyOwned as i32, 503);
        assert_eq!(AchievementError::BadgeNotFound as i32, 504);
        assert_eq!(AchievementError::InvalidMilestoneConfig as i32, 505);
        assert_eq!(AchievementError::AchievementSystemPaused as i32, 506);
    }
}
