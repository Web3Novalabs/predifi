# Royalty Distribution & Revenue Sharing Specification

## Overview

PrediFi now includes automatic, transparent, and configurable royalty distribution for ticket revenue. Pool creators can set up percentage splits among multiple artist/contributor wallets, and revenue is automatically distributed according to the configured percentages.

**Key Features:**
- Configure unlimited artist splits (up to 100 recipients per pool)
- Transparent percentage-based distribution
- Automatic payout to configured wallets
- Complete audit trail of all distributions
- Real-time query of distribution history
- Support for any Stellar token

## Three Core Functions

### 1. `set_royalty_splits(entity_id, entity_type, recipients, admin)`

Sets up or updates royalty split configuration for an entity (pool, ticket, event, etc.).

**Parameters:**
- `entity_id: String` - Unique identifier (pool_id, ticket_id, etc.)
- `entity_type: String` - Type of entity ("pool", "ticket", "event", etc.)
- `recipients: Vec<RoyaltySplitRecipient>` - List of recipients with percentages
- `admin: Address` - Address authorized to modify this configuration

**Constraints:**
- All percentages must sum to exactly 10,000 basis points (100%)
- Maximum 100 recipients per entity
- Each percentage must be between 1 and 10,000 basis points
- No duplicate recipient addresses
- Cannot update while distribution in progress

**Returns:**
- `RoyaltySplitConfig` - Configuration with metadata

**Example:**
```rust
let recipients = vec![
    RoyaltySplitRecipient {
        address: artist1,
        percentage_bps: 6000,  // 60%
    },
    RoyaltySplitRecipient {
        address: artist2,
        percentage_bps: 4000,  // 40%
    },
];

let config = set_royalty_splits(
    &env,
    "pool_123",
    "pool",
    recipients,
    &pool_creator
)?;
```

---

### 2. `distribute_royalties(config, total_amount, token, payer)`

Distributes revenue to all recipients according to configured splits.

**Parameters:**
- `config: RoyaltySplitConfig` - Royalty split configuration
- `total_amount: i128` - Total amount to distribute
- `token: Address` - Token contract to use
- `payer: Address` - Account paying for distribution

**Behavior:**
- Calculates each recipient's share: `(total_amount * percentage_bps) / 10000`
- Amounts are rounded DOWN (integer division)
- Total distributed may be less than total_amount due to rounding
- All recipients receive their amounts atomically
- Creates immutable ledger entry for each distribution

**Returns:**
- `Vec<RoyaltyDistributionRecord>` - Distribution records (one per recipient)

**Example:**
```rust
let distribution = distribute_royalties(
    &env,
    &config,
    1_000_000,  // Distribute 1,000,000 tokens
    &usdc_contract,
    &pool_creator
)?;

// distribution.len() == number of recipients
// Sum of all amounts < total_amount due to rounding
```

**Rounding Behavior:**

The system uses integer division with rounding down. This means:
- Pool creator keeps any remainder from rounding
- Example: 1000 tokens, 3 equal recipients (33.33% each)
  - Artist 1: 333 tokens
  - Artist 2: 333 tokens
  - Artist 3: 333 tokens
  - **Total: 999 tokens distributed (1 token remainder)**

---

### 3. `query_royalty_ledger(entity_id, offset, limit)`

Query distribution history with pagination.

**Parameters:**
- `entity_id: String` - Entity to query
- `offset: u32` - Start position (default: 0)
- `limit: u32` - Max records (1-1000, default: 50)

**Returns:**
- `Vec<RoyaltyDistributionRecord>` - Distribution records (newest first)

**Example:**
```rust
let records = query_royalty_ledger(&env, "pool_123", 0, 50)?;

for record in records {
    println!("{}: {} → {}", 
        record.distributed_at,
        record.recipient_amount,
        record.recipient
    );
}
```

---

## Data Structures

### RoyaltySplitRecipient

```rust
#[contracttype]
pub struct RoyaltySplitRecipient {
    pub address: Address,           // Stellar address
    pub percentage_bps: u32,        // Basis points (100 = 1%)
}
```

### RoyaltySplitConfig

```rust
#[contracttype]
pub struct RoyaltySplitConfig {
    pub entity_id: String,          // Unique identifier
    pub entity_type: String,        // "pool", "ticket", "event", etc.
    pub recipients: Vec<RoyaltySplitRecipient>,
    pub created_at: u64,            // Unix timestamp
    pub updated_at: u64,            // Unix timestamp
    pub admin: Address,             // Can modify this config
}
```

### RoyaltyDistributionRecord

```rust
#[contracttype]
pub struct RoyaltyDistributionRecord {
    pub distribution_id: String,    // Unique ID for this batch
    pub entity_id: String,          // Source entity
    pub total_amount: i128,         // Total distributed from
    pub recipient: Address,         // Who received
    pub recipient_amount: i128,     // Amount they got
    pub percentage_bps: u32,        // Their percentage
    pub token: Address,             // Token used
    pub distributed_at: u64,        // Unix timestamp
    pub transaction_ref: String,    // TX reference
}
```

---

## Precision & Rounding

### Basis Points System

Percentages are stored and calculated using **basis points (BPS)** where:
- 1 BPS = 0.01%
- 100 BPS = 1%
- 10,000 BPS = 100%

**Formula:**
```
recipient_amount = (total_amount * percentage_bps) / 10000
```

### Rounding Behavior

Integer division **always rounds down**. This means:

```
Example: Distribute 1000 tokens
Recipients: 60% and 40%

Artist A: (1000 * 6000) / 10000 = 600
Artist B: (1000 * 4000) / 10000 = 400
Total:    600 + 400 = 1000 ✓ (exact match)

Example: Distribute 1000 tokens among 3 equal recipients
Recipients: 33.33%, 33.33%, 33.34%

Artist A: (1000 * 3333) / 10000 = 333
Artist B: (1000 * 3333) / 10000 = 333
Artist C: (1000 * 3334) / 10000 = 333
Total:    333 + 333 + 333 = 999 (1 token lost to rounding)
```

**Key Points:**
- Smaller amounts experience larger rounding loss percentage
- Pool creator/organizer keeps the remainder
- This prevents creating dust amounts
- System is deterministic (same inputs = same output)

---

## Common Configurations

### Single Artist

```rust
vec![
    RoyaltySplitRecipient {
        address: artist,
        percentage_bps: 10000,  // 100%
    }
]
```

### Two Equal Artists

```rust
vec![
    RoyaltySplitRecipient { address: artist1, percentage_bps: 5000 },  // 50%
    RoyaltySplitRecipient { address: artist2, percentage_bps: 5000 },  // 50%
]
```

### Three Artists (20/30/50)

```rust
vec![
    RoyaltySplitRecipient { address: artist1, percentage_bps: 2000 },  // 20%
    RoyaltySplitRecipient { address: artist2, percentage_bps: 3000 },  // 30%
    RoyaltySplitRecipient { address: artist3, percentage_bps: 5000 },  // 50%
]
```

### Producer, Artist, Label (20/70/10)

```rust
vec![
    RoyaltySplitRecipient { address: producer, percentage_bps: 2000 },  // 20%
    RoyaltySplitRecipient { address: artist, percentage_bps: 7000 },    // 70%
    RoyaltySplitRecipient { address: label, percentage_bps: 1000 },     // 10%
]
```

---

## Error Codes

| Code | Error | Cause |
|------|-------|-------|
| 401 | InvalidRoyaltyPercentage | Percentages don't sum to 10000 |
| 402 | InvalidRecipient | Recipient address invalid |
| 403 | RoyaltyConfigNotFound | No config for entity |
| 404 | RecipientNotFound | Recipient not in config |
| 405 | InsufficientBalance | Not enough tokens to distribute |
| 406 | InvalidDistributionAmount | Amount ≤ 0 |
| 407 | NoRecipients | Configuration has no recipients |
| 408 | DistributionInProgress | Cannot update during distribution |
| 409 | InvalidRecipientPercentage | Recipient percentage invalid (0 or >10000) |
| 410 | TooManyRecipients | More than 100 recipients |
| 411 | LedgerEntryNotFound | Ledger entry not found |
| 412 | InvalidPagination | Invalid offset/limit |
| 413 | PartialDistributionFailure | Some distributions failed |

---

## Security Considerations

### Access Control
- Only admin can modify configuration
- Configuration is stored on-chain
- Admin can be pool creator or designated address

### Atomicity
- All distributions in a batch succeed or fail together
- No partial distributions

### Audit Trail
- Every distribution creates immutable ledger entry
- Complete history queryable at any time
- Cannot be modified or deleted

### Overflow Protection
- All arithmetic uses `checked_mul()` and `checked_div()`
- Returns error on overflow (never panics)

### Input Validation
- Percentage sum validation (must equal 10000)
- Recipient count limits (max 100)
- Amount validation (must be positive)
- No duplicate recipients

---

## Integration Patterns

### Pattern 1: Pool Creation with Revenue Split

```rust
// When creating a pool, also set up royalty splits
pub fn create_event_with_royalties(
    env: &Env,
    pool_id: u64,
    artists: Vec<RoyaltySplitRecipient>,
) -> Result<Pool, Error> {
    // Create pool
    let pool = create_pool(&env, params)?;
    
    // Set up royalties
    let config = set_royalty_splits(
        &env,
        &format!("pool_{}", pool_id),
        "pool",
        artists,
        &pool_creator
    )?;
    
    Ok(pool)
}
```

### Pattern 2: Automatic Distribution on Resolution

```rust
// When pool resolves and winners claim, distribute royalties
pub fn claim_winnings_and_distribute(
    env: &Env,
    pool_id: u64,
    user: &Address,
    total_revenue: i128,
) -> Result<(i128, Vec<RoyaltyDistributionRecord>), Error> {
    // Payout to winner
    let winnings = calculate_winnings(&env, pool_id, user)?;
    
    // Distribute royalties
    let config = get_royalty_config(&env, &format!("pool_{}", pool_id))?;
    let distribution = distribute_royalties(
        &env,
        &config,
        total_revenue,
        &token,
        &payer
    )?;
    
    Ok((winnings, distribution))
}
```

### Pattern 3: Multi-Entity Distribution

```rust
// Distribute to multiple pools/events in batch
pub fn distribute_all_pools(
    env: &Env,
    pools: Vec<(String, i128)>, // (pool_id, amount)
) -> Result<Vec<RoyaltyDistributionRecord>, Error> {
    let mut all_records = Vec::new(&env);
    
    for (pool_id, amount) in pools {
        let config = get_royalty_config(&env, &pool_id)?;
        let records = distribute_royalties(
            &env,
            &config,
            amount,
            &token,
            &admin
        )?;
        all_records.extend_from_slice(&records);
    }
    
    Ok(all_records)
}
```

---

## Calculations

### Revenue Split Example

**Scenario:** Music festival with 10,000 token revenue

**Configuration:**
- Main Artist: 60% (6000 BPS)
- Featured Artist: 25% (2500 BPS)
- Organizer: 15% (1500 BPS)

**Distribution:**
```
Main Artist:    10000 * 6000 / 10000 = 6000 tokens
Featured Artist: 10000 * 2500 / 10000 = 2500 tokens
Organizer:       10000 * 1500 / 10000 = 1500 tokens
Total:           6000 + 2500 + 1500 = 10000 tokens ✓
```

### Rounding Loss Example

**Scenario:** Distribute 1000 tokens to 3 equal artists

**Configuration:**
- Artist 1: 33.33% (3333 BPS)
- Artist 2: 33.33% (3333 BPS)
- Artist 3: 33.34% (3334 BPS)

**Distribution:**
```
Artist 1: 1000 * 3333 / 10000 = 333 tokens
Artist 2: 1000 * 3333 / 10000 = 333 tokens
Artist 3: 1000 * 3334 / 10000 = 333 tokens
Total:    333 + 333 + 333 = 999 tokens
Loss:     1 token (kept by organizer)
```

---

## Deployment Checklist

- [ ] Deploy `royalty_distribution.rs` to contract
- [ ] Configure maximum recipients (default: 100)
- [ ] Set up TypeScript service integration
- [ ] Test with mock contract
- [ ] Deploy to testnet
- [ ] User acceptance testing
- [ ] Deploy to mainnet

---

## Future Enhancements

1. **Dynamic Splits** - Change percentages based on conditions
2. **Tiered Distribution** - Different splits based on event type
3. **Escrow** - Hold distributions pending approval
4. **Tax Withholding** - Automatic tax calculation
5. **Scheduled Payouts** - Distribute over time instead of immediate
6. **Royalty Aggregation** - Combine multiple pools' royalties
