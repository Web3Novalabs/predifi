# Royalty Distribution - Implementation Guide

## Quick Start (5 minutes)

### Three Functions You Need

```rust
// 1. Configure royalty splits
set_royalty_splits(&env, "pool_123", "pool", recipients, &admin)?;

// 2. Distribute revenue
distribute_royalties(&env, &config, 1_000_000, &token, &payer)?;

// 3. Query distribution history
query_royalty_ledger(&env, "pool_123", 0, 50)?;
```

### TypeScript Equivalent

```typescript
// 1. Set up splits
await setRoyaltySplits(contract, "pool_123", "pool", recipients, admin);

// 2. Distribute
await distributeRoyalties(contract, "pool_123", 1_000_000n, token, payer);

// 3. Query
await queryRoyaltyLedger(contract, "pool_123", 0, 50);
```

---

## Backend Integration (Rust)

### Step 1: Include Module

```rust
// In src/lib.rs
mod royalty_distribution;
#[cfg(test)]
mod royalty_distribution_test;

pub use royalty_distribution::{
    set_royalty_splits,
    distribute_royalties,
    query_royalty_ledger,
    // ... other exports
};
```

### Step 2: Configure Royalties on Pool Creation

```rust
pub fn create_pool_with_royalties(
    env: &Env,
    params: CreatePoolParams,
    royalty_recipients: Vec<RoyaltySplitRecipient>,
) -> Result<u64, PredifiError> {
    // Create the pool
    let pool_id = create_pool(env, params)?;
    
    // Set up royalty splits
    let config = set_royalty_splits(
        env,
        &format!("pool_{}", pool_id),
        "pool",
        royalty_recipients,
        &pool_creator_address,
    )?;
    
    Ok(pool_id)
}
```

### Step 3: Distribute on Revenue Event

```rust
pub fn process_pool_revenue(
    env: &Env,
    pool_id: u64,
    revenue_amount: i128,
    token: &Address,
) -> Result<Vec<RoyaltyDistributionRecord>, RoyaltyError> {
    // Get the royalty configuration
    let config = get_royalty_config(env, &format!("pool_{}", pool_id))?;
    
    // Distribute to all recipients
    let distribution = distribute_royalties(
        env,
        &config,
        revenue_amount,
        token,
        &admin_address,
    )?;
    
    Ok(distribution)
}
```

### Step 4: Query Distribution History

```rust
pub fn get_pool_distribution_history(
    env: &Env,
    pool_id: u64,
    offset: u32,
    limit: u32,
) -> Result<Vec<RoyaltyDistributionRecord>, RoyaltyError> {
    let records = query_royalty_ledger(
        env,
        &format!("pool_{}", pool_id),
        offset,
        limit,
    )?;
    
    Ok(records)
}
```

### Run Tests

```bash
cd contract/contracts/predifi-contract
cargo test royalty_distribution_test
```

---

## Frontend Integration (TypeScript/React)

### Step 1: Import Service

```typescript
import {
    setRoyaltySplits,
    distributeRoyalties,
    queryRoyaltyLedger,
    queryRecipientRoyalties,
    RoyaltySplitRecipient,
} from "@/services/royaltyDistribution";
```

### Step 2: Use Presets (Optional)

```typescript
import { ROYALTY_PRESETS } from "@/services/royaltyDistribution";

// Producer/Artist split (20/80)
const recipients = ROYALTY_PRESETS.PRODUCER_ARTIST(
    producerAddress,
    artistAddress
);

// Or manual configuration
const recipients: RoyaltySplitRecipient[] = [
    { address: artist1, percentageBps: 6000 }, // 60%
    { address: artist2, percentageBps: 4000 }, // 40%
];
```

### Step 3: Configure Royalties

```typescript
async function setupRoyalties() {
    const config = await setRoyaltySplits(
        contract,
        "pool_123",
        "pool",
        recipients,
        adminAddress
    );
    
    console.log("Royalty configuration created");
}
```

### Step 4: Distribute Revenue

```typescript
async function distributePoolRevenue() {
    const records = await distributeRoyalties(
        contract,
        "pool_123",
        1_000_000n, // 1,000,000 tokens
        usdcAddress,
        poolCreatorAddress
    );
    
    for (const record of records) {
        console.log(
            `Sent ${record.recipientAmount} to ${record.recipient}`
        );
    }
}
```

### Step 5: Query History

```typescript
async function viewDistributionHistory() {
    const records = await queryRoyaltyLedger(
        contract,
        "pool_123",
        0,  // offset
        50  // limit
    );
    
    console.log(`Found ${records.length} distributions`);
}
```

### Step 6: Use React Component

```typescript
import RoyaltyManager from "@/components/RoyaltyManager";

<RoyaltyManager
    contract={contract}
    entityId="pool_123"
    entityType="pool"
    adminAddress={adminAddress}
    tokenAddress={usdcAddress}
    onConfigured={(recipients) => {
        console.log("Royalties configured");
    }}
    onDistributed={(records) => {
        console.log(`Distributed to ${records.length} recipients`);
    }}
/>
```

---

## Validation Examples

### Validate Configuration

```typescript
import { validateRoyaltySplits } from "@/services/royaltyDistribution";

const recipients = [
    { address: artist1, percentageBps: 6000 },
    { address: artist2, percentageBps: 4000 },
];

const error = validateRoyaltySplits(recipients);
if (error) {
    console.error("Invalid configuration:", error);
} else {
    console.log("Configuration is valid");
}
```

### Calculate Shares

```typescript
import { calculateRecipientShare } from "@/services/royaltyDistribution";

const totalAmount = 1_000_000n;
const artistPercentage = 6000; // 60%

const artistShare = calculateRecipientShare(totalAmount, artistPercentage);
// Returns: 600_000n
```

### Predict Rounding Loss

```typescript
import { calculateRoundingLoss } from "@/services/royaltyDistribution";

const totalAmount = 1000n;
const splits = [3333, 3333, 3334]; // 3 artists

const loss = calculateRoundingLoss(totalAmount, splits);
// Returns: 1n (1 token lost to rounding)
```

---

## Common Scenarios

### Scenario 1: Music Festival

**Setup:**
```typescript
const recipients = [
    { address: mainArtist, percentageBps: 5000 },   // 50%
    { address: featuredArtist, percentageBps: 3000 }, // 30%
    { address: performer, percentageBps: 2000 },    // 20%
];

await setRoyaltySplits(contract, "festival_2024", "event", recipients, admin);
```

**Distribution:**
```typescript
await distributeRoyalties(
    contract,
    "festival_2024",
    100_000_000n,  // 100 million tokens
    usdcAddress,
    admin
);
```

### Scenario 2: Producer & Artist

**Setup:**
```typescript
const recipients = ROYALTY_PRESETS.PRODUCER_ARTIST(
    producerAddress,
    artistAddress
);

await setRoyaltySplits(contract, "track_001", "track", recipients, admin);
```

### Scenario 3: Label, Producer, Artist

**Setup:**
```typescript
const recipients = ROYALTY_PRESETS.LABEL_PRODUCER_ARTIST(
    labelAddress,
    producerAddress,
    artistAddress
);

await setRoyaltySplits(contract, "album_2024", "album", recipients, admin);
```

### Scenario 4: Batch Distribution

**Distribute to Multiple Events:**
```typescript
const distributions = [
    { entityId: "event1", amount: 50_000_000n, token: usdc },
    { entityId: "event2", amount: 75_000_000n, token: usdc },
    { entityId: "event3", amount: 100_000_000n, token: usdc },
];

await batchDistributeRoyalties(contract, distributions, admin);
```

---

## Testing

### Unit Tests (Rust)

```bash
# Run all royalty tests
cargo test royalty_distribution_test

# Run specific test
cargo test royalty_distribution_test::test_scenario_music_festival_split
```

### Key Tests Included

✅ Percentage validation
✅ Distribution calculations
✅ Rounding behavior
✅ Multi-recipient splits
✅ Large amounts
✅ Edge cases
✅ Realistic scenarios

### Manual Testing (TypeScript)

```typescript
// Test configuration
async function testConfiguration() {
    const recipients = [
        { address: "GADDRESS1...", percentageBps: 6000 },
        { address: "GADDRESS2...", percentageBps: 4000 },
    ];
    
    const config = await setRoyaltySplits(
        contract,
        "test_pool",
        "pool",
        recipients,
        adminAddress
    );
    
    console.log("✓ Configuration created");
}

// Test distribution
async function testDistribution() {
    const records = await distributeRoyalties(
        contract,
        "test_pool",
        1000n,
        tokenAddress,
        adminAddress
    );
    
    console.log("✓ Distributed to", records.length, "recipients");
    for (const record of records) {
        console.log(`  - ${record.recipientAmount} to ${record.recipient}`);
    }
}

// Run tests
await testConfiguration();
await testDistribution();
```

---

## Precision Reference

### Basis Points (BPS)

| Percentage | BPS | Formula |
|------------|-----|---------|
| 1% | 100 | 10,000 ÷ 100 |
| 5% | 500 | 10,000 ÷ 20 |
| 10% | 1,000 | 10,000 ÷ 10 |
| 25% | 2,500 | 10,000 ÷ 4 |
| 33.33% | 3,333 | 10,000 ÷ 3 |
| 50% | 5,000 | 10,000 ÷ 2 |
| 75% | 7,500 | 10,000 × 3 ÷ 4 |
| 100% | 10,000 | 10,000 |

### Distribution Math

**Formula:**
```
recipient_amount = floor((total_amount * percentage_bps) / 10000)
```

**Example:**
```
Total: 1,000 tokens
Artist A (60%): (1000 * 6000) / 10000 = 600 tokens
Artist B (40%): (1000 * 4000) / 10000 = 400 tokens
Total distributed: 600 + 400 = 1000 ✓
```

**Rounding Loss:**
```
Total: 1,000 tokens
Artist A (33.33%): (1000 * 3333) / 10000 = 333 tokens
Artist B (33.33%): (1000 * 3333) / 10000 = 333 tokens
Artist C (33.34%): (1000 * 3334) / 10000 = 333 tokens
Total distributed: 333 + 333 + 333 = 999 tokens
Loss: 1 token (kept by organizer)
```

---

## Error Handling

### Common Errors & Solutions

| Error | Cause | Solution |
|-------|-------|----------|
| InvalidRoyaltyPercentage | Percentages don't sum to 100% | Adjust percentages to equal 10000 BPS |
| TooManyRecipients | More than 100 recipients | Reduce number of recipients |
| InvalidRecipientPercentage | Percentage is 0 or >100% | Use 1-10000 BPS |
| InvalidDistributionAmount | Amount ≤ 0 | Use positive amount |
| NoRecipients | No recipients configured | Add at least one recipient |
| RoyaltyConfigNotFound | No config for entity | Create configuration first |

### Error Recovery

```typescript
try {
    await setRoyaltySplits(contract, id, type, recipients, admin);
} catch (error) {
    if (error.message.includes("InvalidRoyaltyPercentage")) {
        console.error("Percentages must sum to 100%");
        // Recalculate percentages
    } else if (error.message.includes("TooManyRecipients")) {
        console.error("Maximum 100 recipients allowed");
        // Reduce recipients
    }
}
```

---

## Troubleshooting

### Rounding Loss

**Q: Why are artists receiving less than expected?**

A: Use integer division (rounding down). For 3 equal artists splitting 1000:
- Each gets 333 (3 × 333 = 999)
- Organizer keeps 1 token remainder

Solution: Use percentages that divide evenly, or accept small rounding losses.

### Configuration Not Found

**Q: "RoyaltyConfigNotFound" error**

A: Configuration hasn't been created yet.

Solution: Call `setRoyaltySplits()` before `distributeRoyalties()`.

### Invalid Percentages

**Q: "InvalidRoyaltyPercentage" error**

A: Percentages don't sum to exactly 10000 BPS.

Solution: Use `validateRoyaltySplits()` before submitting:
```typescript
const error = validateRoyaltySplits(recipients);
if (error) console.error(error);
```

---

## Deployment Checklist

Backend:
- [ ] Add `royalty_distribution.rs` module
- [ ] Add module declaration to `lib.rs`
- [ ] Run tests: `cargo test royalty_distribution_test`
- [ ] All tests passing ✓

Frontend:
- [ ] Copy `royaltyDistribution.ts` to `src/services/`
- [ ] Copy `RoyaltyManager.tsx` to `src/components/`
- [ ] Configure presets for your use case
- [ ] Test with mock contract

Integration:
- [ ] Integrate into pool creation flow
- [ ] Wire up distribution on revenue events
- [ ] Set up UI for artist management
- [ ] Test end-to-end

Testnet:
- [ ] Deploy contract
- [ ] Test full flow
- [ ] Verify calculations
- [ ] Check ledger queries

Production:
- [ ] Security review
- [ ] Load testing
- [ ] Deploy to mainnet

---

## Performance Considerations

**Typical Operations:**
- Configure splits: ~100-500ms (contract write)
- Distribute royalties: ~200-1000ms (depends on recipient count)
- Query ledger: ~50-200ms (from storage)

**Optimization:**
- Limit recipients to <50 for best performance
- Batch distributions when possible
- Cache configuration locally
- Use pagination for large ledgers

---

## Next Steps

1. Review the specification: `ROYALTY_DISTRIBUTION_SPEC.md`
2. Examine the implementation: `royalty_distribution.rs`
3. Run tests: `cargo test royalty_distribution_test`
4. Integrate into your pool creation flow
5. Deploy to testnet
6. User acceptance testing
7. Deploy to mainnet

---

**Ready to distribute royalties!** 🎵💰
