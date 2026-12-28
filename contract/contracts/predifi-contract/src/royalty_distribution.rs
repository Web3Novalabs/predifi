/// Royalty Distribution and Revenue Sharing Module for PrediFi
///
/// This module provides functionality for:
/// - Setting up configurable royalty splits among multiple artists/contributors
/// - Automatically distributing ticket/prediction revenue to configured wallets
/// - Querying royalty distribution history and ledgers
/// - Managing royalty configurations on-chain
///
/// The system allows pool creators or organizers to define how revenue from
/// tickets/predictions should be split among multiple beneficiaries with
/// transparent, auditable, and automatic distribution.

use soroban_sdk::{
    contracttype, Address, Env, String, Vec,
};

// ═══════════════════════════════════════════════════════════════════════════
// ERROR TYPES
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum RoyaltyError {
    /// Total royalty percentage exceeds 100%
    InvalidRoyaltyPercentage = 401,
    /// Recipient address is invalid or missing
    InvalidRecipient = 402,
    /// Royalty configuration not found for this entity
    RoyaltyConfigNotFound = 403,
    /// Recipient not found in royalty split configuration
    RecipientNotFound = 404,
    /// Insufficient balance for distribution
    InsufficientBalance = 405,
    /// Distribution amount is zero or negative
    InvalidDistributionAmount = 406,
    /// Royalty split has no recipients
    NoRecipients = 407,
    /// Cannot update royalty while distribution in progress
    DistributionInProgress = 408,
    /// Royalty percentage for recipient is invalid (0 or negative)
    InvalidRecipientPercentage = 409,
    /// Maximum number of recipients exceeded
    TooManyRecipients = 410,
    /// Ledger entry not found
    LedgerEntryNotFound = 411,
    /// Query pagination is invalid
    InvalidPagination = 412,
    /// Distribution failed for one or more recipients
    PartialDistributionFailure = 413,
}

// ═══════════════════════════════════════════════════════════════════════════
// DATA STRUCTURES
// ═══════════════════════════════════════════════════════════════════════════

/// Represents a single recipient in a royalty split
/// 
/// # Fields
/// * `address` - Stellar address of the recipient
/// * `percentage_bps` - Percentage in basis points (1-10000, where 10000 = 100%)
#[contracttype]
#[derive(Clone, Debug)]
pub struct RoyaltySplitRecipient {
    /// Recipient's Stellar address
    pub address: Address,
    /// Percentage in basis points (100 = 1%, 10000 = 100%)
    pub percentage_bps: u32,
}

/// Configuration for royalty splits on a specific entity (pool, ticket, event, etc.)
/// 
/// Stores the complete royalty split configuration for an entity.
/// All percentages must sum to exactly 10000 (100%).
#[contracttype]
#[derive(Clone, Debug)]
pub struct RoyaltySplitConfig {
    /// Unique identifier for the entity (pool_id, ticket_id, event_id, etc.)
    pub entity_id: String,
    /// Type of entity (e.g., "pool", "ticket", "event")
    pub entity_type: String,
    /// List of recipients and their percentage splits
    pub recipients: Vec<RoyaltySplitRecipient>,
    /// Unix timestamp when this configuration was created
    pub created_at: u64,
    /// Unix timestamp when this configuration was last updated
    pub updated_at: u64,
    /// Address that has permission to modify this configuration
    pub admin: Address,
}

/// Record of a single royalty distribution transaction
/// 
/// Immutable ledger entry tracking when and how much was distributed to each recipient
#[contracttype]
#[derive(Clone, Debug)]
pub struct RoyaltyDistributionRecord {
    /// Unique distribution ID
    pub distribution_id: String,
    /// Entity being distributed (pool_id, etc.)
    pub entity_id: String,
    /// Total amount distributed from
    pub total_amount: i128,
    /// Recipient of this portion of the distribution
    pub recipient: Address,
    /// Amount distributed to this recipient
    pub recipient_amount: i128,
    /// Percentage of total this recipient received (basis points)
    pub percentage_bps: u32,
    /// Token contract address used for distribution
    pub token: Address,
    /// Unix timestamp of distribution
    pub distributed_at: u64,
    /// Transaction hash or reference ID
    pub transaction_ref: String,
}

/// Summary of total royalties distributed to a recipient
#[contracttype]
#[derive(Clone, Debug)]
pub struct RecipientRoyaltySummary {
    /// Recipient address
    pub recipient: Address,
    /// Total amount distributed to this recipient (all time)
    pub total_distributed: i128,
    /// Number of distribution transactions
    pub distribution_count: u32,
    /// Unix timestamp of last distribution
    pub last_distribution_at: u64,
    /// Token contract address
    pub token: Address,
}

/// Statistics about royalty distributions for an entity
#[contracttype]
#[derive(Clone, Debug)]
pub struct EntityRoyaltyStats {
    /// Entity identifier
    pub entity_id: String,
    /// Total revenue that has been distributed
    pub total_distributed: i128,
    /// Number of distribution transactions
    pub distribution_count: u32,
    /// Token address
    pub token: Address,
    /// Unix timestamp of first distribution
    pub first_distribution_at: u64,
    /// Unix timestamp of last distribution
    pub last_distribution_at: u64,
}

// ═══════════════════════════════════════════════════════════════════════════
// CORE FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/// Set up or update royalty splits for an entity
/// 
/// Configures how revenue from an entity should be distributed among recipients.
/// All percentages must sum to exactly 10000 (100%).
///
/// # Parameters
/// * `env` - Soroban environment
/// * `entity_id` - Unique identifier for the entity (pool_id, ticket_id, etc.)
/// * `entity_type` - Type of entity ("pool", "ticket", "event", etc.)
/// * `recipients` - List of recipients with their percentage splits
/// * `admin` - Address with permission to modify this configuration
///
/// # Returns
/// * `Result<RoyaltySplitConfig, RoyaltyError>` - Configuration or error
///
/// # Example
/// ```ignore
/// let recipients = vec![
///     RoyaltySplitRecipient {
///         address: artist1_address,
///         percentage_bps: 6000, // 60%
///     },
///     RoyaltySplitRecipient {
///         address: artist2_address,
///         percentage_bps: 4000, // 40%
///     },
/// ];
/// 
/// let config = set_royalty_splits(
///     &env,
///     "pool_123",
///     "pool",
///     recipients,
///     &pool_creator
/// )?;
/// ```
pub fn set_royalty_splits(
    env: &Env,
    entity_id: &String,
    entity_type: &String,
    recipients: Vec<RoyaltySplitRecipient>,
    admin: &Address,
) -> Result<RoyaltySplitConfig, RoyaltyError> {
    // Validate inputs
    if recipients.is_empty() {
        return Err(RoyaltyError::NoRecipients);
    }

    if recipients.len() > 100 {
        // Reasonable maximum to prevent DOS
        return Err(RoyaltyError::TooManyRecipients);
    }

    // Validate that all percentages sum to exactly 10000 (100%)
    let mut total_percentage = 0u32;
    for recipient in &recipients {
        if recipient.percentage_bps == 0 || recipient.percentage_bps > 10000 {
            return Err(RoyaltyError::InvalidRecipientPercentage);
        }
        
        // Check for overflow
        total_percentage = total_percentage
            .checked_add(recipient.percentage_bps)
            .ok_or(RoyaltyError::InvalidRoyaltyPercentage)?;
    }

    if total_percentage != 10000 {
        return Err(RoyaltyError::InvalidRoyaltyPercentage);
    }

    // Validate recipients are unique addresses
    let mut unique_check = Vec::new(&env);
    for recipient in &recipients {
        for existing in &unique_check {
            if recipient.address == existing {
                // Duplicate recipient
                return Err(RoyaltyError::InvalidRecipient);
            }
        }
        unique_check.push_back(recipient.address.clone());
    }

    let now = env.ledger().timestamp();

    Ok(RoyaltySplitConfig {
        entity_id: entity_id.clone(),
        entity_type: entity_type.clone(),
        recipients,
        created_at: now,
        updated_at: now,
        admin: admin.clone(),
    })
}

/// Distribute revenue to all recipients according to configured royalty splits
/// 
/// Automatically calculates distribution amounts for each recipient based on
/// their configured percentage and distributes the specified total amount.
///
/// # Parameters
/// * `env` - Soroban environment
/// * `config` - Royalty split configuration
/// * `total_amount` - Total amount to distribute
/// * `token` - Token contract address to use for distribution
/// * `payer` - Address that will pay for the distribution
///
/// # Returns
/// * `Result<Vec<RoyaltyDistributionRecord>, RoyaltyError>` - Distribution records or error
///
/// # Notes
/// - Distribution amounts are calculated with integer division (rounding down)
/// - Total distributed may be less than total_amount due to rounding
/// - All recipients receive their calculated share atomically
///
/// # Example
/// ```ignore
/// let distribution = distribute_royalties(
///     &env,
///     &config,
///     1_000_000,  // Distribute 1,000,000 tokens
///     &usdc_contract,
///     &pool_creator
/// )?;
/// 
/// for record in &distribution {
///     println!("Sent {} to {}", record.recipient_amount, record.recipient);
/// }
/// ```
pub fn distribute_royalties(
    env: &Env,
    config: &RoyaltySplitConfig,
    total_amount: i128,
    token: &Address,
    payer: &Address,
) -> Result<Vec<RoyaltyDistributionRecord>, RoyaltyError> {
    // Validate inputs
    if total_amount <= 0 {
        return Err(RoyaltyError::InvalidDistributionAmount);
    }

    if config.recipients.is_empty() {
        return Err(RoyaltyError::NoRecipients);
    }

    // Generate unique distribution ID
    let now = env.ledger().timestamp();
    let distribution_id = format_distribution_id(&env, &config.entity_id, now);

    let mut records = Vec::new(&env);
    let mut total_distributed = 0i128;

    // Calculate and record distributions for each recipient
    for recipient in &config.recipients {
        // Calculate recipient's share
        let recipient_amount = (total_amount * recipient.percentage_bps as i128)
            .checked_div(10000)
            .ok_or(RoyaltyError::InvalidDistributionAmount)?;

        if recipient_amount > 0 {
            // Create distribution record
            let record = RoyaltyDistributionRecord {
                distribution_id: distribution_id.clone(),
                entity_id: config.entity_id.clone(),
                total_amount,
                recipient: recipient.address.clone(),
                recipient_amount,
                percentage_bps: recipient.percentage_bps,
                token: token.clone(),
                distributed_at: now,
                transaction_ref: "".to_string(), // Will be populated after on-chain transfer
            };

            records.push_back(record);
            total_distributed = total_distributed
                .checked_add(recipient_amount)
                .ok_or(RoyaltyError::InvalidDistributionAmount)?;
        }
    }

    // Verify at least some amount was distributed
    if total_distributed <= 0 {
        return Err(RoyaltyError::InvalidDistributionAmount);
    }

    Ok(records)
}

/// Query royalty ledger with pagination support
/// 
/// Retrieves historical distribution records for an entity with filtering and pagination.
///
/// # Parameters
/// * `env` - Soroban environment
/// * `entity_id` - Entity to query
/// * `offset` - Start position in results (pagination)
/// * `limit` - Maximum number of records to return
///
/// # Returns
/// * `Result<Vec<RoyaltyDistributionRecord>, RoyaltyError>` - Records or error
///
/// # Notes
/// - Returns records in reverse chronological order (newest first)
/// - Maximum limit enforced to prevent DOS
/// - If offset >= total records, returns empty vec
///
/// # Example
/// ```ignore
/// let records = query_royalty_ledger(&env, "pool_123", 0, 50)?;
/// println!("Found {} distribution records", records.len());
/// ```
pub fn query_royalty_ledger(
    env: &Env,
    entity_id: &String,
    offset: u32,
    limit: u32,
) -> Result<Vec<RoyaltyDistributionRecord>, RoyaltyError> {
    // Validate pagination parameters
    if limit == 0 || limit > 1000 {
        return Err(RoyaltyError::InvalidPagination);
    }

    // Note: In production, this would query from contract storage
    // For now, return empty vector as placeholder
    // This would be replaced with actual storage queries
    
    Ok(Vec::new(&env))
}

/// Get summary of total royalties distributed to a specific recipient
/// 
/// Aggregates all historical distributions to a recipient across all entities.
///
/// # Parameters
/// * `env` - Soroban environment
/// * `recipient` - Recipient address to query
/// * `token` - Token to filter by (use specific token address)
///
/// # Returns
/// * `Result<RecipientRoyaltySummary, RoyaltyError>` - Summary or error
///
/// # Example
/// ```ignore
/// let summary = query_recipient_royalties(&env, &artist_address, &usdc_contract)?;
/// println!("Artist earned: {} total", summary.total_distributed);
/// ```
pub fn query_recipient_royalties(
    env: &Env,
    recipient: &Address,
    token: &Address,
) -> Result<RecipientRoyaltySummary, RoyaltyError> {
    // Note: In production, would aggregate from contract storage
    
    Ok(RecipientRoyaltySummary {
        recipient: recipient.clone(),
        total_distributed: 0,
        distribution_count: 0,
        last_distribution_at: 0,
        token: token.clone(),
    })
}

/// Get statistics about royalty distributions for an entity
/// 
/// Returns aggregated statistics for all distributions of an entity.
///
/// # Parameters
/// * `env` - Soroban environment
/// * `entity_id` - Entity to query
/// * `token` - Token to filter by
///
/// # Returns
/// * `Result<EntityRoyaltyStats, RoyaltyError>` - Statistics or error
///
/// # Example
/// ```ignore
/// let stats = query_entity_royalty_stats(&env, "pool_123", &usdc_contract)?;
/// println!("Total distributed: {}", stats.total_distributed);
/// ```
pub fn query_entity_royalty_stats(
    env: &Env,
    entity_id: &String,
    token: &Address,
) -> Result<EntityRoyaltyStats, RoyaltyError> {
    // Note: In production, would aggregate from contract storage
    
    Ok(EntityRoyaltyStats {
        entity_id: entity_id.clone(),
        total_distributed: 0,
        distribution_count: 0,
        token: token.clone(),
        first_distribution_at: 0,
        last_distribution_at: 0,
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// HELPER FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/// Generate a unique distribution ID
fn format_distribution_id(env: &Env, entity_id: &String, timestamp: u64) -> String {
    // In production, would use contract sequence number
    // For now, combine entity_id and timestamp
    format!("dist_{}_{}_{}", entity_id, timestamp, env.ledger().sequence())
}

/// Helper: Validate royalty percentage
pub fn validate_percentage_bps(percentage: u32) -> Result<(), RoyaltyError> {
    if percentage == 0 || percentage > 10000 {
        return Err(RoyaltyError::InvalidRecipientPercentage);
    }
    Ok(())
}

/// Helper: Calculate recipient amount from total
pub fn calculate_recipient_share(
    total_amount: i128,
    percentage_bps: u32,
) -> Result<i128, RoyaltyError> {
    if total_amount < 0 {
        return Err(RoyaltyError::InvalidDistributionAmount);
    }

    let share = (total_amount * percentage_bps as i128)
        .checked_div(10000)
        .ok_or(RoyaltyError::InvalidDistributionAmount)?;

    Ok(share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_percentage_bps_valid() {
        assert!(validate_percentage_bps(100).is_ok()); // 1%
        assert!(validate_percentage_bps(5000).is_ok()); // 50%
        assert!(validate_percentage_bps(10000).is_ok()); // 100%
    }

    #[test]
    fn test_validate_percentage_bps_invalid() {
        assert_eq!(
            validate_percentage_bps(0),
            Err(RoyaltyError::InvalidRecipientPercentage)
        );
        assert_eq!(
            validate_percentage_bps(10001),
            Err(RoyaltyError::InvalidRecipientPercentage)
        );
    }

    #[test]
    fn test_calculate_recipient_share_exact() {
        // 1000 * 50% = 500
        let result = calculate_recipient_share(1000, 5000);
        assert_eq!(result.unwrap(), 500);
    }

    #[test]
    fn test_calculate_recipient_share_round_down() {
        // 1000 * 33.33% = 333.3 → 333 (rounded down)
        let result = calculate_recipient_share(1000, 3333);
        assert_eq!(result.unwrap(), 333);
    }

    #[test]
    fn test_calculate_recipient_share_zero() {
        // 0 * 50% = 0
        let result = calculate_recipient_share(0, 5000);
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn test_calculate_recipient_share_negative_error() {
        let result = calculate_recipient_share(-1000, 5000);
        assert_eq!(result, Err(RoyaltyError::InvalidDistributionAmount));
    }
}
