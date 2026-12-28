# Soulbound Achievement Badges & Gamification Specification

## Overview

PrediFi now includes a gamification system that mints soulbound NFT badges when users reach milestones such as:
- Attending 10 events
- Earning 1000 loyalty points
- Spending 5000 tokens
- Making 100 correct predictions
- Building win streaks
- And more...

**Soulbound NFTs are non-transferable achievement tokens** that prove user accomplishments on-chain.

## Three Core Functions

### 1. `check_milestone_eligibility(user, milestone_id, current_value)`

Determines if a user has met the threshold for a specific milestone.

**Parameters:**
- `user: Address` - User to check
- `milestone_id: String` - Milestone identifier
- `current_value: i128` - User's current progress

**Returns:**
- `(bool, MilestoneProgress)` - Eligibility status and progress data

**Example:**
```rust
let (eligible, progress) = check_milestone_eligibility(
    &env,
    &user_address,
    "frequent_attendee",
    10  // User attended 10 events
)?;

if eligible {
    // User can mint badge
}
```

---

### 2. `mint_achievement_badge(user, milestone_id, issuer)`

Mints a soulbound NFT badge for an eligible user.

**Parameters:**
- `user: Address` - Recipient of the badge
- `milestone_id: String` - Associated milestone
- `issuer: Address` - Admin/authorized minter

**Returns:**
- `AchievementBadge` - Minted badge details

**Notes:**
- User must be eligible (threshold met)
- User cannot already own this badge
- Badge is permanent and non-transferable
- Stored immutably in ledger

**Example:**
```rust
let badge = mint_achievement_badge(
    &env,
    &user_address,
    "frequent_attendee",
    &admin_address
)?;

println!("Badge ID: {}", badge.badge_id);
```

---

### 3. `revoke_expired_badge(badge_id, reason, issuer)`

Revokes an expired or invalid badge.

**Parameters:**
- `badge_id: String` - Badge to revoke
- `reason: String` - Revocation reason
- `issuer: Address` - Admin/authorized revoker

**Returns:**
- `AchievementBadge` - Revoked badge

**Notes:**
- Only issuer can revoke
- Revocation is permanent
- Reason is recorded immutably
- User is notified (via event)

**Example:**
```rust
let revoked = revoke_expired_badge(
    &env,
    "badge_id_123",
    "Milestone expired",
    &admin_address
)?;
```

---

## Data Structures

### MilestoneType (Enum)

```rust
pub enum MilestoneType {
    EventsAttended = 0,           // Events attended count
    LoyaltyPoints = 1,            // Loyalty points earned
    TokensSpent = 2,              // Total tokens spent
    PoolsParticipated = 3,        // Pools participated in
    CorrectPredictions = 4,       // Correct predictions made
    WinStreak = 5,                // Current win streak
    CommunityContributions = 6,   // Community contributions
    Custom = 7,                   // Custom milestone
}
```

### Milestone

```rust
pub struct Milestone {
    pub milestone_id: String,          // Unique ID
    pub name: String,                  // "Frequent Attendee"
    pub description: String,           // Detailed description
    pub milestone_type: MilestoneType, // Type of milestone
    pub threshold: i128,               // Value to reach (e.g., 10)
    pub badge_image_uri: String,       // IPFS badge image
    pub metadata_uri: String,          // JSON metadata
    pub active: bool,                  // Currently active
    pub created_at: u64,               // Creation timestamp
    pub expires_at: u64,               // Expiration (0 = never)
    pub admin: Address,                // Admin address
    pub max_badges: u32,               // Max badges (0 = unlimited)
    pub badges_minted: u32,            // Already minted count
}
```

### AchievementBadge

```rust
pub struct AchievementBadge {
    pub badge_id: String,              // Unique badge ID
    pub recipient: Address,            // Badge owner (soulbound)
    pub milestone_id: String,          // Associated milestone
    pub metadata: BadgeMetadata,       // Badge info
    pub soulbound_props: SoulboundProperties,
    pub minted_at: u64,                // Mint timestamp
    pub expires_at: u64,               // Expiration (0 = never)
    pub is_active: bool,               // Currently active
    pub revocation_reason: String,     // Reason if revoked
}
```

### SoulboundProperties

```rust
pub struct SoulboundProperties {
    pub non_transferable: bool,        // Cannot be transferred
    pub can_revoke: bool,              // Can be revoked
    pub publicly_queryable: bool,      // Queryable by anyone
    pub rarity_tier: u8,               // 0=Common, 1=Rare, 2=Epic, 3=Legendary
}
```

---

## Milestone Types Explained

### EventsAttended
Tracks number of events user has attended
- Typical thresholds: 10, 25, 50, 100 events
- Badge names: "Event Enthusiast", "Event Master", "Event Legend"

### LoyaltyPoints
Tracks cumulative loyalty points earned
- Typical thresholds: 1000, 5000, 10000 points
- Badge names: "Loyal Supporter", "Loyalty Master", "Loyalty Legend"

### TokensSpent
Tracks total tokens spent on the platform
- Typical thresholds: 1000, 5000, 10000, 100000 tokens
- Badge names: "Spender", "Big Spender", "Mega Spender"

### PoolsParticipated
Tracks number of pools user participated in
- Typical thresholds: 10, 25, 50 pools
- Badge names: "Pool Participant", "Pool Master"

### CorrectPredictions
Tracks number of correct predictions made
- Typical thresholds: 50, 100, 500, 1000
- Badge names: "Prediction Expert", "Prediction Master"

### WinStreak
Tracks current winning streak
- Typical thresholds: 5, 10, 25, 50 wins in a row
- Badge names: "On a Roll", "Hot Streak", "Unstoppable"

### CommunityContributions
Tracks community engagement
- Typical thresholds: 10, 50, 100 contributions
- Badge names: "Community Contributor", "Community Leader"

### Custom
Custom milestones defined by external systems
- Flexible thresholds and naming

---

## Gamification Benefits

✅ **User Engagement** - Badges motivate continued participation
✅ **Achievement Recognition** - Public display of accomplishments
✅ **Community Building** - Shared experiences and leaderboards
✅ **On-Chain Proof** - Verifiable accomplishments
✅ **Collectibility** - Users want to collect all badges
✅ **Social Sharing** - Users share achievements with others

---

## Security Considerations

### Soulbound Properties
- **Non-transferable**: Badges cannot be traded or sold
- **Recipient-bound**: Badge proves user is the achiever
- **Revocable**: Invalid badges can be removed
- **Queryable**: Anyone can verify achievements

### Access Control
- Only admin can mint badges
- Only issuer can revoke badges
- Users cannot lose badges except via revocation

### Data Integrity
- Badges recorded immutably
- Revocation reasons stored permanently
- Cannot be modified after minting

---

## Common Milestone Configurations

### Music Event Enthusiast
```
Milestone: EventsAttended
Threshold: 10
Name: "Concert Regular"
Description: "Attended 10 music events"
```

### Prediction Master
```
Milestone: CorrectPredictions
Threshold: 100
Name: "Master Predictor"
Description: "Made 100 correct predictions"
```

### Loyalty Rewards
```
Milestone: LoyaltyPoints
Threshold: 1000
Name: "Platinum Member"
Description: "Earned 1000 loyalty points"
```

### High Roller
```
Milestone: TokensSpent
Threshold: 10000
Name: "VIP Player"
Description: "Spent 10000 tokens"
```

---

## Error Codes

| Code | Error | Meaning |
|------|-------|---------|
| 501 | MilestoneNotFound | Milestone doesn't exist |
| 502 | NotEligible | User hasn't reached threshold |
| 503 | AlreadyOwned | User already has this badge |
| 504 | BadgeNotFound | Badge doesn't exist |
| 505 | InvalidMilestoneConfig | Invalid configuration |
| 506 | AchievementSystemPaused | System is paused |
| 507 | ProgressNotFound | Progress data missing |
| 508 | InvalidBadgeMetadata | Bad metadata |
| 509 | BadgeExpiredOrInvalid | Badge is expired |
| 510 | MaxBadgesExceeded | User has too many badges |
| 511 | InvalidParameters | Invalid input |
| 512 | AchievementAlreadyExists | Duplicate achievement |
| 513 | InsufficientPermissions | Not authorized |
| 514 | RegistryFull | Milestone registry full |

---

## Integration Patterns

### Pattern 1: Auto-Mint on Milestone Reach

```rust
pub fn track_event_attendance(user: &Address, event_id: u64) -> Result<(), Error> {
    // Track attendance
    increment_user_event_count(env, user)?;
    
    // Check if reached milestone
    let count = get_user_event_count(env, user)?;
    let (eligible, _) = check_milestone_eligibility(
        env,
        user,
        "frequent_attendee",
        count
    )?;
    
    if eligible {
        // Auto-mint badge
        mint_achievement_badge(env, user, "frequent_attendee", &admin)?;
    }
    
    Ok(())
}
```

### Pattern 2: Leaderboard with Badges

```rust
pub fn get_top_performers() -> Result<Vec<(Address, u32)>, Error> {
    let top_users = query_top_users_by_participation(100)?;
    
    let with_badges = top_users
        .iter()
        .map(|(user, count)| {
            let summary = get_user_achievement_summary(user)?;
            (user.clone(), summary.total_badges)
        })
        .collect();
    
    Ok(with_badges)
}
```

### Pattern 3: Badge Evolution

```rust
// User can progress through badge tiers
// 10 events → "Event Attendee"
// 25 events → "Event Enthusiast" (can revoke first)
// 50 events → "Event Master" (can revoke second)
```

---

## Deployment Checklist

- [ ] Deploy `achievement_badges.rs` module
- [ ] Configure milestone presets
- [ ] Set up badge metadata/images (IPFS)
- [ ] Deploy to testnet
- [ ] Test minting flow
- [ ] Test revocation flow
- [ ] User acceptance testing
- [ ] Deploy to mainnet

---

## Future Enhancements

1. **Badge Trading** - Allow trading between users (optional soulbound toggle)
2. **Dynamic Rarity** - Rarity changes based on achievement difficulty
3. **Composable Badges** - Special badges from combining other badges
4. **Leaderboards** - Display badge counts and achievements
5. **Badge Chains** - Sequential milestones with rewards
6. **Social Features** - Share badges on social media
7. **Badge Customization** - Users customize badge appearance
8. **Legacy Badges** - Special badges for early adopters
