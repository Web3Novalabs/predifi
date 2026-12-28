# Currency Conversion & Exchange Rate Lock System

## Overview

The PrediFi currency conversion system enables buyers to pay in their preferred fiat currency while organizers receive settlement in their chosen currency. This feature provides:

- **Buyer flexibility**: Pay in USD, EUR, GBP, or other fiat currencies
- **Organizer choice**: Receive settlement in USDC, XLM, or other Stellar assets
- **Price certainty**: Locked exchange rates protect against slippage during checkout
- **Transparent conversion**: Clear FX rates displayed to both parties

## Architecture

### Three Core Functions

#### 1. `fetch_live_exchange_rate(source_currency, target_currency)`

Retrieves the current exchange rate between two currencies from an oracle service.

**Parameters:**
- `source_currency: String` - ISO 4217 code (USD, EUR) or asset symbol (USDC, BTC)
- `target_currency: String` - ISO 4217 code or asset symbol

**Returns:**
- `Result<ExchangeRate, CurrencyError>` - Current rate with freshness metadata

**Rate Format:**
- Stored as fixed-point integer multiplied by 1e8 (100,000,000)
- Example: 1 USD = 1 USDC → rate = 100_000_000
- Example: 1 USD = 0.92 EUR → rate = 92_000_000

**Oracle Integration:**
- Currently a placeholder (returns mock 1:1 rate)
- Production implementation should integrate with:
  - **Pyth Oracle** for crypto/fiat rates
  - **Chainlink-style oracles** for commodity/stock indices
  - **Fallback mechanism** if primary oracle unavailable

**Validity:**
- Each rate includes `validity_duration_seconds` (default: 900 = 15 minutes)
- Rates expire after this window and must be refetched
- `is_valid_at(timestamp)` checks if rate is still fresh

```rust
// Example usage
let rate = fetch_live_exchange_rate(&env, "USD", "USDC")?;
if !rate.is_valid_at(env.ledger().timestamp()) {
    // Rate expired, fetch fresh one
}
```

---

#### 2. `convert_checkout_currency(source_amount, source_currency, target_currency)`

Converts an amount from one currency to another using live rates.

**Parameters:**
- `source_amount: i128` - Amount in source currency (in base units)
- `source_currency: String` - Source currency code
- `target_currency: String` - Target currency code

**Returns:**
- `Result<ConversionResult, CurrencyError>` - Converted amount with metadata

**Arithmetic:**
- Uses fixed-point math to avoid floating-point precision loss
- Formula: `target_amount = (source_amount * rate) / 1e8`
- All intermediate calculations check for overflow/underflow

**Example:**
```rust
// Convert 100 USD to USDC at 1:1 rate
let result = convert_checkout_currency(
    &env,
    100_000_000,  // 100 USD in base units (8 decimals)
    "USD",
    "USDC"
)?;
// result.target_amount = 100_000_000 (100 USDC)

println!("Buyer pays: {} USD", result.source_amount);
println!("Organizer receives: {} USDC", result.target_amount);
println!("Rate: {} (1e8 precision)", result.rate);
```

**Error Handling:**
- `InvalidAmount`: source_amount ≤ 0
- `ExchangeRateExpired`: Rate is stale
- `ConversionArithmeticError`: Overflow/underflow in multiplication or division

---

#### 3. `lock_exchange_rate(lock_id, source_currency, target_currency, owner, lock_duration)`

Locks an exchange rate for a specific transaction, protecting both buyer and organizer.

**Parameters:**
- `lock_id: String` - Unique identifier (e.g., checkout session ID, max 256 chars)
- `source_currency: String` - Source currency code
- `target_currency: String` - Target currency code
- `owner: Address` - Address that owns this lock (typically the buyer)
- `lock_duration_seconds: u64` - How long to lock the rate (1 to 3600 seconds)

**Returns:**
- `Result<LockedExchangeRate, CurrencyError>` - Locked rate record

**Purpose:**
- During checkout, buyer sees: "Pay 100 USD → Organizer gets 100 USDC" (locked for 30 min)
- If organizer hasn't claimed within lock window, lock expires and new rate fetched
- Prevents exploitative price movements during transaction confirmation

**Lock Duration Guidance:**
- **10-15 minutes** (600-900s): Fast payment systems (credit cards)
- **20-30 minutes** (1200-1800s): Standard web checkout
- **1 hour** (3600s): Complex multi-party settlements

**Example:**
```rust
// Buyer initiates checkout
let locked = lock_exchange_rate(
    &env,
    "checkout_sess_abc123",
    "USD",
    "USDC",
    &buyer_address,
    1800  // 30 minutes
)?;

println!("Rate locked until: {}", locked.expiration_time());
println!("Current rate: {} USD/USDC", locked.exchange_rate.rate / 1e8);

// If called again with same lock_id, returns stored rate (idempotent)
let verified = lock_exchange_rate(
    &env,
    "checkout_sess_abc123",  // Same ID
    "USD",
    "USDC",
    &buyer_address,
    1800
)?;
// Returns same rate if still valid
```

**Storage Considerations:**
- Locks must persist for their duration (stored in contract state)
- Recommend cleanup after expiration to prevent unbounded growth
- Use lock_id as storage key: `LockedRates::{lock_id}`

---

## Data Structures

### ExchangeRate

```rust
#[contracttype]
pub struct ExchangeRate {
    pub source_currency: String,           // "USD", "EUR"
    pub target_currency: String,           // "USDC", "BTC"
    pub rate: i128,                        // 1e8 precision
    pub timestamp: u64,                    // When fetched
    pub validity_duration_seconds: u64,    // How long valid (default 900)
}
```

Methods:
- `is_valid_at(current_time)` - Check if rate hasn't expired
- `expiration_time()` - Calculate expiration timestamp

### LockedExchangeRate

```rust
#[contracttype]
pub struct LockedExchangeRate {
    pub lock_id: String,                   // Unique ID for this lock
    pub exchange_rate: ExchangeRate,       // The locked rate
    pub locked_at: u64,                    // Lock creation timestamp
    pub lock_duration_seconds: u64,        // Lock validity duration
    pub owner: Address,                    // Who owns this lock
}
```

Methods:
- `is_still_valid(current_time)` - Check if lock hasn't expired
- `expiration_time()` - Calculate when lock expires

### ConversionResult

```rust
#[contracttype]
pub struct ConversionResult {
    pub source_amount: i128,               // Original amount
    pub source_currency: String,           // Source currency code
    pub target_amount: i128,               // Converted amount
    pub target_currency: String,           // Target currency code
    pub rate: i128,                        // Rate used (1e8 precision)
    pub conversion_timestamp: u64,         // When conversion occurred
}
```

---

## Error Codes

| Error | Code | Description |
|-------|------|-------------|
| `ExchangeRateUnavailable` | 301 | Oracle service unreachable |
| `UnsupportedCurrencyPair` | 302 | Currency pair not supported |
| `ExchangeRateExpired` | 303 | Rate too old to use |
| `InvalidAmount` | 304 | Amount is zero or negative |
| `InvalidCurrency` | 305 | Currency code invalid or unknown |
| `ExchangeRateLockNotFound` | 306 | Requested lock doesn't exist |
| `RateLockExpired` | 307 | Lock has timed out |
| `ConversionArithmeticError` | 308 | Math overflow/underflow |

---

## Integration Patterns

### Pattern 1: Simple Conversion Display

Show buyer the exchange rate before checkout:

```rust
// Frontend calls: get_exchange_rate("USD", "USDC")
let rate = fetch_live_exchange_rate(&env, "USD", "USDC")?;
// Display: "1 USD = 1.0 USDC" (rate / 1e8)
```

### Pattern 2: Locked Rate During Checkout

Protect both parties with rate lock:

```rust
// User initiates checkout
let locked = lock_exchange_rate(
    &env,
    &checkout_id,
    "USD",
    "USDC",
    &buyer_address,
    1800
)?;

// Show buyer: "Pay 100 USD → Organizer gets 100 USDC (locked for 30 min)"
// Store locked rate for transaction

// When organizer claims payout, use the locked rate
let final_amount = locked.exchange_rate.rate * buyer_paid_amount / 100_000_000;
```

### Pattern 3: Conversion with Rounding

Handle decimal currencies correctly:

```rust
// Buyer pays 99.99 USD (8 decimals: 9_999_000_000)
let result = convert_checkout_currency(
    &env,
    9_999_000_000,
    "USD",
    "USDC"
)?;
// Organizer receives: 9_999_000_000 / 1e8 = 99.99 USDC
```

### Pattern 4: Multi-Step Settlement

Buyer → Bridge Asset → Organizer Settlement:

```rust
// Step 1: USD → USDC (checkout)
let step1 = convert_checkout_currency(&env, 100_000_000, "USD", "USDC")?;
// 100 USDC

// Step 2: Lock for settlement
let locked = lock_exchange_rate(&env, "settle_123", "USDC", "BTC", &org_addr, 1800)?;

// Step 3: Final settlement amount
let final = locked.exchange_rate.rate * step1.target_amount / 100_000_000;
// 100 USDC → ~0.0022 BTC (at hypothetical rates)
```

---

## Security Considerations

### 1. Oracle Manipulation

**Risk**: Malicious oracle returns inflated/deflated rates
**Mitigations:**
- Multi-oracle consensus (minimum 3 sources)
- Price deviation checks (reject >5% from median)
- Cooldown periods between rate updates (minimum 10 seconds)
- Rate freshness validation (reject >15 min old)

### 2. Lock Expiration Attacks

**Risk**: Attacker holds lock indefinitely, locking in favorable rate
**Mitigations:**
- Maximum lock duration: 1 hour
- Automatic expiration cleanup process
- Storage constraints to prevent unbounded growth

### 3. Arithmetic Errors

**Risk**: Overflow/underflow in fixed-point calculations
**Mitigations:**
- All operations use `checked_mul()` and `checked_div()`
- Return `ConversionArithmeticError` on overflow
- Input validation (reject zero or negative amounts)

### 4. Precision Loss

**Risk**: Rounding errors accumulate in multi-currency conversions
**Mitigations:**
- Use 1e8 precision (8 decimals = standard for Stellar assets)
- Round toward organizer (never round up for buyer payment)
- Log conversion results for audit

---

## Oracle Integration (TODO)

Current implementation uses mock rates. Production should integrate:

### Recommended: Pyth Oracle

```rust
// Pseudocode
fn fetch_live_exchange_rate(source: String, target: String) -> Result<ExchangeRate> {
    let price_feed = PythOracle::get_price_feed(&env, "USD/USDC")?;
    
    // Validate freshness
    if price_feed.timestamp < env.ledger().timestamp() - 300 {
        return Err(ExchangeRateExpired);
    }
    
    Ok(ExchangeRate {
        rate: price_feed.price,
        timestamp: price_feed.timestamp,
        validity_duration_seconds: 900,
        ..
    })
}
```

### Fallback Strategy

```rust
1. Try primary oracle (Pyth)
2. If unavailable, try backup (Chainlink-style)
3. If both fail, return cached rate if <1hr old
4. Otherwise reject with ExchangeRateUnavailable
```

---

## Testing

### Unit Tests

```rust
#[test]
fn test_exchange_rate_validity() {
    let rate = ExchangeRate { timestamp: 1000, validity_duration_seconds: 900, .. };
    assert!(rate.is_valid_at(1500));
    assert!(!rate.is_valid_at(2000));
}

#[test]
fn test_locked_rate_protection() {
    let locked = LockedExchangeRate { locked_at: 1000, lock_duration_seconds: 1800, .. };
    assert!(locked.is_still_valid(2000));
    assert!(!locked.is_still_valid(3000));
}

#[test]
fn test_conversion_arithmetic() {
    // 100 USD at 1:1 rate
    let result = convert_checkout_currency(&env, 100_000_000, "USD", "USDC")?;
    assert_eq!(result.target_amount, 100_000_000);
}

#[test]
fn test_inverse_rate() {
    let rate = 100_000_000; // 1:1
    let inverse = calculate_inverse_rate(rate)?;
    assert_eq!(inverse, 100_000_000);
}
```

---

## Deployment Checklist

- [ ] Deploy `currency_conversion` module to contract
- [ ] Configure supported currency pairs (whitelist)
- [ ] Integrate with oracle service (Pyth/Chainlink)
- [ ] Set up rate freshness monitoring
- [ ] Implement lock expiration cleanup task
- [ ] Test multi-currency checkout flow end-to-end
- [ ] Document supported currencies for frontend
- [ ] Set up monitoring/alerting for oracle failures
- [ ] Create user documentation for FX rates

---

## Future Enhancements

1. **Dynamic Fee Tiers**: Different FX margins for different currencies
2. **Volume-Based Discounts**: Better rates for high-volume organizers
3. **Stablecoin Optimization**: Special handling for stablecoin pairs (zero slippage)
4. **User Preferences**: Buyer can lock rates proactively before full checkout
5. **Settlement Contracts**: Atomic multi-leg settlements with rate locks
6. **Historical Rate Tracking**: Archive rates for audit and analytics
