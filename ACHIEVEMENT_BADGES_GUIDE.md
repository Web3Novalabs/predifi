# Achievement Badges - Implementation Guide

## Quick Start (5 minutes)

### Three Functions You Need

```rust
// 1. Check eligibility
let (eligible, progress) = check_milestone_eligibility(&env, &user, "frequent_attendee", 10)?;

// 2. Mint badge
let badge = mint_achievement_badge(&env, &user, "frequent_attendee", &admin)?;

// 3. Revoke if needed
let revoked = revoke_expired_badge(&env, badge_id, "expired", &admin)?;
```

### TypeScript Equivalent

```typescript
// 1. Check eligibility
const [eligible, progress] = await checkMilestoneEligibility(
    contract,
    userAddress,
    "frequent_attendee",
    10n
);

// 2. Mint badge
const badge = await mintAchievementBadge(
    contract,
    userAddress,
    "frequent_attendee",
    adminAddress
);

// 3. Revoke if needed
const revoked = await revokeExpiredBadge(
    contract,
    badgeId,
    "expired",
    adminAddress
);
```

---

## Backend Integration (Rust)

### Step 1: Include Module

```rust
// In src/lib.rs
mod achievement_badges;
#[cfg(test)]
mod achievement_badges_test;

pub use achievement_badges::{
    mint_achievement_badge,
    check_milestone_eligibility,
    revoke_expired_badge,
    // ... other exports
};
```

### Step 2: Track Milestones

```rust
/// Track when a user attends an event
pub fn track_event_attendance(
    env: &Env,
    user: &Address,
    event_id: u64,
) -> Result<Option<AchievementBadge>, Error> {
    // Record attendance
    increment_user_event_count(env, user)?;
    
    // Get updated count
    let event_count = get_user_event_count(env, user)?;
    
    // Check if eligible for milestone
    let (eligible, _) = check_milestone_eligibility(
        env,
        user,
        "frequent_attendee",
        event_count
    )?;
    
    if eligible {
        // Auto-mint badge
        let badge = mint_achievement_badge(
            env,
            user,
            "frequent_attendee",
            &admin_address
        )?;
        return Ok(Some(badge));
    }
    
    Ok(None)
}
```

### Step 3: Set Up Milestones

```rust
/// Initialize standard milestones
pub fn initialize_gamification(env: &Env, admin: &Address) -> Result<(), Error> {
    // Events Attended
    setup_milestone(env, Milestone {
        milestone_id: "frequent_attendee".into(),
        name: "Frequent Attendee".into(),
        description: "Attended 10 events".into(),
        milestone_type: MilestoneType::EventsAttended,
        threshold: 10,
        // ... other fields
    })?;
    
    // Loyalty Points
    setup_milestone(env, Milestone {
        milestone_id: "loyalty_master".into(),
        name: "Loyalty Master".into(),
        description: "Earned 1000 loyalty points".into(),
        milestone_type: MilestoneType::LoyaltyPoints,
        threshold: 1000,
        // ... other fields
    })?;
    
    Ok(())
}
```

### Step 4: Run Tests

```bash
cd contract/contracts/predifi-contract
cargo test achievement_badges_test
```

---

## Frontend Integration (TypeScript/React)

### Step 1: Import Service

```typescript
import {
    checkMilestoneEligibility,
    mintAchievementBadge,
    revokeExpiredBadge,
    getUserAchievementSummary,
    MILESTONE_PRESETS,
    getRarityLabel,
    isBadgeActive,
} from "@/services/achievementBadges";
```

### Step 2: Check Eligibility

```typescript
async function checkBadgeEligibility(
    userAddress: string,
    milestoneId: string,
    currentValue: bigint
) {
    try {
        const [eligible, progress] = await checkMilestoneEligibility(
            contract,
            userAddress,
            milestoneId,
            currentValue
        );
        
        if (eligible) {
            console.log("User can mint badge!");
            console.log(`Progress: ${progress.currentValue} / threshold`);
        }
    } catch (error) {
        console.error("Check failed:", error);
    }
}
```

### Step 3: Mint Badge

```typescript
async function claimBadge(
    userAddress: string,
    milestoneId: string
) {
    try {
        const badge = await mintAchievementBadge(
            contract,
            userAddress,
            milestoneId,
            adminAddress
        );
        
        console.log(`Badge minted: ${badge.badgeId}`);
        console.log(`Rarity: ${getRarityLabel(badge.soulboundProps.rarityTier)}`);
        
        return badge;
    } catch (error) {
        console.error("Minting failed:", error);
    }
}
```

### Step 4: Display Achievements

```typescript
async function displayUserAchievements(userAddress: string) {
    try {
        const summary = await getUserAchievementSummary(
            contract,
            userAddress
        );
        
        console.log(`Total badges: ${summary.totalBadges}`);
        console.log(`Earned milestones: ${summary.earnedMilestones.length}`);
        
        for (const milestone of summary.earnedMilestones) {
            console.log(`  ✓ ${milestone}`);
        }
    } catch (error) {
        console.error("Failed to get achievements:", error);
    }
}
```

---

## Common Scenarios

### Scenario 1: Track Event Attendance

```typescript
// When user attends an event
async function attendEvent(eventId: string, userAddress: string) {
    // Record attendance
    recordAttendance(eventId, userAddress);
    
    // Get updated count
    const attendanceCount = await getUserEventCount(userAddress);
    
    // Check if eligible
    const [eligible] = await checkMilestoneEligibility(
        contract,
        userAddress,
        "frequent_attendee",
        BigInt(attendanceCount)
    );
    
    if (eligible) {
        // Show notification
        showNotification("🎉 You earned 'Frequent Attendee' badge!");
        
        // Mint badge
        const badge = await mintAchievementBadge(
            contract,
            userAddress,
            "frequent_attendee",
            adminAddress
        );
    }
}
```

### Scenario 2: Leaderboard with Badges

```typescript
interface LeaderboardEntry {
    user: string;
    eventCount: number;
    badges: AchievementBadge[];
    rarityTotal: number;
}

async function getLeaderboard(): Promise<LeaderboardEntry[]> {
    const topUsers = await queryTopAttendees(100);
    
    const leaderboard = await Promise.all(
        topUsers.map(async (user) => {
            const summary = await getUserAchievementSummary(user.address);
            
            const rarityTotal = summary.earnedMilestones.length * 2;
            
            return {
                user: user.address,
                eventCount: user.eventCount,
                badges: user.badges,
                rarityTotal,
            };
        })
    );
    
    return leaderboard.sort((a, b) => b.rarityTotal - a.rarityTotal);
}
```

### Scenario 3: Badge Evolution

```typescript
// User can earn progressively better badges
const badges = [
    { milestoneId: "attendee_10", threshold: 10, name: "Event Attendee" },
    { milestoneId: "attendee_25", threshold: 25, name: "Event Enthusiast" },
    { milestoneId: "attendee_50", threshold: 50, name: "Event Master" },
];

async function handleEventMilestone(userAddress: string, eventCount: number) {
    for (const badge of badges) {
        if (eventCount >= badge.threshold) {
            const [eligible] = await checkMilestoneEligibility(
                contract,
                userAddress,
                badge.milestoneId,
                BigInt(eventCount)
            );
            
            if (eligible) {
                await mintAchievementBadge(
                    contract,
                    userAddress,
                    badge.milestoneId,
                    adminAddress
                );
            }
        }
    }
}
```

---

## Milestone Presets

Pre-configured common milestones:

```typescript
import { MILESTONE_PRESETS } from "@/services/achievementBadges";

// Events
MILESTONE_PRESETS.EVENTS_10;  // 10 events
MILESTONE_PRESETS.EVENTS_25;  // 25 events
MILESTONE_PRESETS.EVENTS_50;  // 50 events

// Loyalty Points
MILESTONE_PRESETS.LOYALTY_1000;    // 1000 points
MILESTONE_PRESETS.LOYALTY_5000;    // 5000 points
MILESTONE_PRESETS.LOYALTY_10000;   // 10000 points

// Tokens Spent
MILESTONE_PRESETS.SPENT_1000;      // 1000 tokens
MILESTONE_PRESETS.SPENT_10000;     // 10000 tokens

// Predictions
MILESTONE_PRESETS.PREDICTIONS_100; // 100 correct
MILESTONE_PRESETS.PREDICTIONS_500; // 500 correct
```

---

## Testing

### Rust Tests

```bash
cd contract/contracts/predifi-contract
cargo test achievement_badges_test

# Expected: 60+ tests passing
```

### TypeScript Testing

```typescript
describe("Achievement Badges", () => {
    it("should determine eligibility correctly", async () => {
        const [eligible, progress] = await checkMilestoneEligibility(
            contract,
            userAddress,
            "frequent_attendee",
            10n
        );
        
        expect(eligible).toBe(true);
    });
    
    it("should mint badge for eligible user", async () => {
        const badge = await mintAchievementBadge(
            contract,
            userAddress,
            "frequent_attendee",
            adminAddress
        );
        
        expect(badge.badgeId).toBeDefined();
        expect(badge.recipient).toBe(userAddress);
    });
});
```

---

## Validation Helpers

### Check Badge Status

```typescript
import { isBadgeActive, getTimeUntilExpiration } from "@/services/achievementBadges";

const badge = await getBadge(badgeId);

if (isBadgeActive(badge)) {
    console.log("Badge is active");
    
    const secondsLeft = getTimeUntilExpiration(badge);
    console.log(`Expires in ${secondsLeft} seconds`);
}
```

### Validate Milestone Threshold

```typescript
import { validateMilestoneThreshold } from "@/services/achievementBadges";

const error = validateMilestoneThreshold(10000n, "TokensSpent");
if (error) {
    console.error("Invalid threshold:", error);
}
```

---

## Error Handling

### Common Errors

```typescript
const ERROR_MESSAGES = {
    [ACHIEVEMENT_ERROR_CODES.NotEligible]: "You haven't reached the milestone yet",
    [ACHIEVEMENT_ERROR_CODES.AlreadyOwned]: "You already earned this badge",
    [ACHIEVEMENT_ERROR_CODES.MilestoneNotFound]: "Milestone doesn't exist",
    [ACHIEVEMENT_ERROR_CODES.BadgeNotFound]: "Badge not found",
    [ACHIEVEMENT_ERROR_CODES.InsufficientPermissions]: "Not authorized to perform this action",
};

async function handleBadgeMinting() {
    try {
        const badge = await mintAchievementBadge(
            contract,
            userAddress,
            milestoneId,
            adminAddress
        );
    } catch (error) {
        const message = ERROR_MESSAGES[error.code] || error.message;
        showError(message);
    }
}
```

---

## Performance Considerations

**Typical Operations:**
- Check eligibility: ~100-300ms (contract read)
- Mint badge: ~500-2000ms (contract write)
- Get summary: ~100-500ms (contract read)

**Optimization:**
- Cache user achievement summaries (5 minute TTL)
- Batch eligibility checks
- Lazy load badge details
- Paginate leaderboards

---

## Deployment Checklist

Backend:
- [ ] Add `achievement_badges.rs` module
- [ ] Add module declaration to `lib.rs`
- [ ] Run tests: `cargo test achievement_badges_test`
- [ ] All tests passing ✓

Frontend:
- [ ] Copy `achievementBadges.ts` to `src/services/`
- [ ] Import in components
- [ ] Configure milestone presets
- [ ] Test eligibility flow
- [ ] Test minting flow

Testnet:
- [ ] Deploy contract
- [ ] Test full flow
- [ ] Verify badge metadata
- [ ] Check leaderboard integration

Production:
- [ ] Security review
- [ ] Load testing
- [ ] Deploy to mainnet

---

## Next Steps

1. Review the specification: `ACHIEVEMENT_BADGES_SPEC.md`
2. Examine the implementation: `achievement_badges.rs`
3. Run tests: `cargo test achievement_badges_test`
4. Integrate into event tracking
5. Set up milestone presets
6. Test with users on testnet
7. Deploy to mainnet

---

**Ready to gamify!** 🎮✨
