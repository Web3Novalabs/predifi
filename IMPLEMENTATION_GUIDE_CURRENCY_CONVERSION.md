# Currency Conversion Implementation Guide

## Overview

This guide explains how to integrate multi-currency support into PrediFi. The system allows buyers to pay in their preferred fiat currency (USD, EUR, etc.) while organizers receive settlement in their chosen Stellar asset (USDC, XLM, BTC, etc.).

## Three New Functions Added

### 1. `fetch_live_exchange_rate(source_currency, target_currency)`

**Location:** `contract/contracts/predifi-contract/src/currency_conversion.rs`

**Purpose:** Retrieves current exchange rate between two currencies

**Parameters:**
- `source_currency: String` - ISO 4217 code (USD, EUR) or asset symbol
- `target_currency: String` - ISO 4217 code or asset symbol

**Returns:** `Result<ExchangeRate, CurrencyError>`

**Key Features:**
- Returns rate with 1e8 precision (8 decimal places)
- Includes freshness metadata (timestamp + validity duration)
- Rates expire after validity period (default: 15 minutes)
- Placeholder implementation ready for oracle integration

**Example Usage (Rust):**
```rust
let rate = fetch_live_exchange_rate(&env, "USD", "USDC")?;
// Returns: ExchangeRate {
//   source_currency: "USD",
//   target_currency: "USDC",
//   rate: 100_000_000,          // 1:1 at 1e8 precision
//   timestamp: 1702345600,
//   validity_duration_seconds: 900,
// }
```

**Integration Points:**
- Call before each conversion to get fresh rates
- Cache locally for 1 minute to reduce oracle calls
- Validate rate freshness before using

---

### 2. `convert_checkout_currency(source_amount, source_currency, target_currency)`

**Location:** `contract/contracts/predifi-contract/src/currency_conversion.rs`

**Purpose:** Convert buyer's payment amount to organizer settlement amount

**Parameters:**
- `source_amount: i128` - Amount in source currency (base units)
- `source_currency: String` - Source currency code
- `target_currency: String` - Target currency code

**Returns:** `Result<ConversionResult, CurrencyError>`

**Key Features:**
- Uses fixed-point arithmetic (no floating-point errors)
- Formula: `target_amount = (source_amount * rate) / 1e8`
- Handles overflow/underflow gracefully
- Validates rate freshness before conversion

**Example Usage (Rust):**
```rust
let result = convert_checkout_currency(
    &env,
    100_000_000,  // 100 USD in base units
    "USD",
    "USDC"
)?;
// Returns: ConversionResult {
//   source_amount: 100_000_000,
//   source_currency: "USD",
//   target_amount: 100_000_000,
//   target_currency: "USDC",
//   rate: 100_000_000,
//   conversion_timestamp: 1702345600,
// }
```

**TypeScript Example:**
```typescript
const result = await convertCheckoutCurrency(
    contract,
    100_000_000n,  // 100 USD
    "USD",
    "USDC"
);
console.log(`Buyer pays 100 USD → Organizer receives ${result.targetAmount / 1e8} USDC`);
```

**Common Errors:**
- `InvalidAmount`: source_amount ≤ 0
- `ExchangeRateExpired`: Rate is stale (>15 min old)
- `ConversionArithmeticError`: Overflow in calculation

---

### 3. `lock_exchange_rate(lock_id, source_currency, target_currency, owner, lock_duration)`

**Location:** `contract/contracts/predifi-contract/src/currency_conversion.rs`

**Purpose:** Lock an exchange rate to protect buyer and organizer from slippage

**Parameters:**
- `lock_id: String` - Unique identifier (e.g., "checkout_sess_abc123", max 256 chars)
- `source_currency: String` - Source currency code
- `target_currency: String` - Target currency code
- `owner: Address` - Address that owns this lock
- `lock_duration_seconds: u64` - Lock validity (1-3600 seconds)

**Returns:** `Result<LockedExchangeRate, CurrencyError>`

**Key Features:**
- Guarantees rate for specified duration
- Prevents price slippage during checkout
- Automatically expires after duration
- Idempotent: calling twice with same lock_id returns same rate if still valid

**Example Usage (Rust):**
```rust
let locked = lock_exchange_rate(
    &env,
    "checkout_sess_abc123",
    "USD",
    "USDC",
    &buyer_address,
    1800  // 30 minutes
)?;
// Returns: LockedExchangeRate {
//   lock_id: "checkout_sess_abc123",
//   exchange_rate: ExchangeRate { ... },
//   locked_at: 1702345600,
//   lock_duration_seconds: 1800,
//   owner: buyer_address,
// }
```

**TypeScript Example:**
```typescript
const locked = await lockExchangeRate(
    contract,
    "checkout_sess_abc123",
    "USD",
    "USDC",
    buyerAddress,
    1800
);
console.log(`Rate locked until: ${new Date(locked.lockedAt * 1000 + 1800_000)}`);
```

**Lock Duration Recommendations:**
- **10-15 minutes (600-900s):** Fast payment systems (instant checkout)
- **20-30 minutes (1200-1800s):** Standard web checkout (payment confirmation)
- **1 hour (3600s):** Complex multi-party settlements

## Data Structures

### ExchangeRate
```rust
#[contracttype]
pub struct ExchangeRate {
    pub source_currency: String,           // "USD"
    pub target_currency: String,           // "USDC"
    pub rate: i128,                        // 1e8 precision
    pub timestamp: u64,                    // When fetched
    pub validity_duration_seconds: u64,    // How long valid
}
```

### LockedExchangeRate
```rust
#[contracttype]
pub struct LockedExchangeRate {
    pub lock_id: String,                   // Unique checkout session ID
    pub exchange_rate: ExchangeRate,       // The locked rate
    pub locked_at: u64,                    // Lock creation time
    pub lock_duration_seconds: u64,        // Lock validity duration
    pub owner: Address,                    // Lock owner (buyer)
}
```

### ConversionResult
```rust
#[contracttype]
pub struct ConversionResult {
    pub source_amount: i128,               // 100_000_000 (100 USD)
    pub source_currency: String,           // "USD"
    pub target_amount: i128,               // 100_000_000 (100 USDC)
    pub target_currency: String,           // "USDC"
    pub rate: i128,                        // 100_000_000 (1:1)
    pub conversion_timestamp: u64,         // When done
}
```

## Implementation Workflow

### For Developers (Backend)

#### Step 1: Include Currency Conversion Module
```rust
// In src/lib.rs
mod currency_conversion;
pub use currency_conversion::{
    lock_exchange_rate,
    convert_checkout_currency,
    fetch_live_exchange_rate,
    // ... other exports
};
```

#### Step 2: Call During Pool Creation
```rust
// When pool is created, fetch exchange rate
pub fn create_pool(params: CreatePoolParams) -> Result<u64, PredifiError> {
    // ... existing validation ...

    // If pool creator wants multi-currency support:
    if let Some(settlement_currency) = &params.settlement_currency {
        let rate = fetch_live_exchange_rate(
            &env,
            &params.buyer_currency,
            settlement_currency
        )?;
        // Store rate info with pool for reference
    }

    // ... rest of pool creation ...
}
```

#### Step 3: Lock Rate During Checkout
```rust
pub fn initiate_checkout(
    env: &Env,
    pool_id: u64,
    buyer: Address,
    buyer_currency: String,
    buyer_amount: i128,
    organizer_currency: String,
) -> Result<CheckoutSession, PredifiError> {
    // Generate unique session ID
    let session_id = format!("checkout_{}_{}", pool_id, buyer.to_string());

    // Lock the rate for 30 minutes
    let locked = lock_exchange_rate(
        env,
        &session_id,
        &buyer_currency,
        &organizer_currency,
        &buyer,
        1800
    )?;

    // Convert amount
    let conversion = convert_checkout_currency(
        env,
        buyer_amount,
        &buyer_currency,
        &organizer_currency
    )?;

    Ok(CheckoutSession {
        session_id,
        locked_rate: locked,
        conversion_result: conversion,
    })
}
```

### For Frontend Developers (TypeScript/React)

#### Step 1: Import Services
```typescript
import {
    fetchLiveExchangeRate,
    convertCheckoutCurrency,
    lockExchangeRate,
    initiateCheckoutSession,
    formatExchangeRate,
    CheckoutSession,
} from "@/services/currencyConversion";
```

#### Step 2: Display Exchange Rate
```typescript
function ExchangeRateDisplay() {
    const [rate, setRate] = useState<ExchangeRate | null>(null);
    const [loading, setLoading] = useState(false);

    useEffect(() => {
        const fetchRate = async () => {
            setLoading(true);
            const exchangeRate = await fetchLiveExchangeRate(
                contract,
                "USD",
                "USDC"
            );
            setRate(exchangeRate);
            setLoading(false);
        };

        fetchRate();
    }, [contract]);

    return (
        <div>
            {loading ? (
                <p>Loading rate...</p>
            ) : (
                <p>1 USD = {formatExchangeRate(rate.rate)} USDC</p>
            )}
        </div>
    );
}
```

#### Step 3: Handle Checkout with Rate Lock
```typescript
async function handleCheckout(buyerAmount: bigint) {
    try {
        // Initiate checkout (fetches rate, converts, locks)
        const session = await initiateCheckoutSession(
            contract,
            buyerAddress,
            "USD",
            buyerAmount,
            organizerAddress,
            "USDC"
        );

        // Show confirmation to user
        console.log(`Your payment: ${buyerAmount / 1e8} USD`);
        console.log(`Organizer receives: ${session.lockedRate.exchangeRate.rate * buyerAmount / 1e8} USDC`);
        console.log(`Rate locked for: ${session.lockedRate.lock_duration_seconds} seconds`);

        // Proceed with payment
        await processPayment(session);
    } catch (error) {
        console.error("Checkout failed:", error);
    }
}
```

## Testing

### Run Unit Tests
```bash
cd contract/contracts/predifi-contract
cargo test currency_conversion_test
```

### Run All Tests
```bash
cargo test
```

### Key Tests Included
- Exchange rate validation and expiration
- Locked rate validity and expiration
- Fixed-point arithmetic (no floating-point errors)
- Multi-step conversions (USD → USDC → XLM)
- Large amounts and edge cases
- Realistic scenarios (buyer in USD, organizer in USDC)

**Example test:**
```rust
#[test]
fn test_scenario_buyer_in_usd_organizer_in_usdc() {
    let buyer_amount = 50_000_000i128; // 50 USD
    let rate = 100_000_000i128; // 1:1
    let organizer_amount = (buyer_amount * rate) / 100_000_000;
    assert_eq!(organizer_amount, 50_000_000); // 50 USDC
}
```

## Integration Checklist

- [ ] Add `currency_conversion.rs` module to contract
- [ ] Add module declaration to `lib.rs`
- [ ] Run tests: `cargo test currency_conversion`
- [ ] Review Rust implementation for security
- [ ] Copy `currencyConversion.ts` to frontend services
- [ ] Copy `CurrencyCheckout.tsx` component to React app
- [ ] Configure supported currencies in `SUPPORTED_FIAT_CURRENCIES` and `SUPPORTED_SETTLEMENT_CURRENCIES`
- [ ] Set up oracle integration (Pyth/Chainlink)
- [ ] Test end-to-end checkout flow
- [ ] Deploy to testnet
- [ ] User acceptance testing
- [ ] Deploy to mainnet

## Precision Handling

### Fixed-Point Arithmetic (1e8 Precision)

All amounts and rates use 8 decimal places (100,000,000 = 1 unit).

**Examples:**
- 1 USD = 100,000,000 (displayed as 1.00000000)
- 100 USD = 10,000,000,000
- 0.01 USD = 1,000,000
- Exchange rate 1 USD = 1 USDC: rate = 100,000,000
- Exchange rate 1 USD = 0.5 USDC: rate = 50,000,000

**Conversion Formula:**
```
target_amount = (source_amount * rate) / 100_000_000
```

**Rounding Behavior:**
- Integer division rounds down
- Favors organizer (always rounds down for their benefit)
- Prevents dust amounts accumulating

## Error Handling

### Common Errors

| Error | Handling |
|-------|----------|
| `ExchangeRateExpired` | Refetch rate and retry |
| `InvalidAmount` | Validate user input (> 0) |
| `ConversionArithmeticError` | Check for overflow (amounts too large) |
| `InvalidCurrency` | Validate currency codes against whitelist |

### Error Recovery Pattern
```typescript
try {
    const result = await convertCheckoutCurrency(...);
} catch (error) {
    if (error.code === CurrencyError.ExchangeRateExpired) {
        // Refetch rate automatically
        const freshRate = await fetchLiveExchangeRate(...);
        // Retry conversion
    } else if (error.code === CurrencyError.InvalidAmount) {
        // Show user validation error
        showError("Please enter an amount greater than 0");
    }
}
```

## Oracle Integration (TODO)

Current implementation uses mock rates. To enable real rates:

### Option 1: Pyth Oracle
```rust
// Pseudocode
fn fetch_live_exchange_rate(...) -> Result<ExchangeRate> {
    let pyth = PythOracle::new(&env);
    let price_feed = pyth.get_price_feed("USD/USDC")?;
    
    Ok(ExchangeRate {
        rate: price_feed.price,
        timestamp: price_feed.timestamp,
        validity_duration_seconds: 900,
        ..
    })
}
```

### Option 2: Custom Oracle
```rust
// Call external contract that provides rates
fn fetch_live_exchange_rate(...) -> Result<ExchangeRate> {
    let oracle_address = Address::from_string(&env, ORACLE_CONTRACT);
    let rate = env.invoke_contract(
        &oracle_address,
        &symbol_short!("get_rate"),
        vec![&env, &source_currency, &target_currency]
    )?;
    // Parse and return
}
```

## Performance Considerations

- **Rate caching**: Cache rates locally for 1 minute to reduce oracle calls
- **Lock storage**: Clean up expired locks regularly
- **Batch conversions**: Support converting multiple amounts in one call
- **Rate limit**: Implement cooldown between rate fetches (5-10 seconds)

## Security Best Practices

1. **Always validate rate freshness**: Don't use expired rates
2. **Lock rates during checkout**: Prevent slippage attacks
3. **Whitelist currencies**: Only allow supported currencies
4. **Overflow protection**: Use `checked_mul()` and `checked_div()`
5. **Oracle validation**: Multi-source consensus for rates

## Support & Troubleshooting

### "Exchange rate expired" error
- Rates expire after their validity period (default 15 minutes)
- **Solution**: Refetch the rate using `fetchLiveExchangeRate()`

### "Conversion arithmetic error"
- Amounts are too large for safe multiplication
- **Solution**: Check if amount exceeds i128::MAX / 1e8

### "Lock expired"
- 30-minute lock window has passed
- **Solution**: Create new lock with `lockExchangeRate()`

### Mock rates not updating
- Currently using placeholder 1:1 rates
- **Solution**: Integrate with Pyth or custom oracle

## References

- **Specification**: `CURRENCY_CONVERSION_SPEC.md`
- **Rust Implementation**: `contract/contracts/predifi-contract/src/currency_conversion.rs`
- **TypeScript Service**: `frontend/src/services/currencyConversion.ts`
- **React Component**: `frontend/src/components/CurrencyCheckout.tsx`
- **Tests**: `contract/contracts/predifi-contract/src/currency_conversion_test.rs`
