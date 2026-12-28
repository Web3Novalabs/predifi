# Currency Conversion - Quick Start Guide

Get multi-currency checkout up and running in 5 minutes.

## What You'll Get

Buyers can pay in USD, EUR, GBP, etc. while organizers receive USDC, XLM, BTC, etc.

```
Buyer in USD ──→ [Conversion] ──→ Organizer in USDC
100 USD          (1:1 rate)       100 USDC
```

## Three Functions to Remember

| Function | Does What | Returns |
|----------|-----------|---------|
| `fetch_live_exchange_rate("USD", "USDC")` | Get current rate | Rate with freshness info |
| `convert_checkout_currency(100_000_000, "USD", "USDC")` | Convert amount | Converted amount |
| `lock_exchange_rate("checkout_123", "USD", "USDC", buyer, 1800)` | Lock rate | Locked rate record |

## For Backend Developers (Rust)

### 1. Include the Module
```rust
// In src/lib.rs
mod currency_conversion;
pub use currency_conversion::{
    fetch_live_exchange_rate,
    convert_checkout_currency,
    lock_exchange_rate,
};
```

### 2. Use During Checkout
```rust
// Get current rate
let rate = fetch_live_exchange_rate(&env, "USD", "USDC")?;
println!("1 USD = {} USDC", rate.rate / 1e8 as i128);

// Convert buyer amount (100 USD = 10_000_000_000 base units)
let result = convert_checkout_currency(
    &env,
    10_000_000_000,
    "USD",
    "USDC"
)?;
println!("Organizer gets: {} USDC", result.target_amount / 1e8 as i128);

// Lock rate for 30 minutes
let locked = lock_exchange_rate(
    &env,
    "checkout_session_123",
    "USD",
    "USDC",
    &buyer_address,
    1800
)?;
```

### 3. Run Tests
```bash
cd contract
cargo test currency_conversion_test
```

## For Frontend Developers (TypeScript/React)

### 1. Import Services
```typescript
import {
    fetchLiveExchangeRate,
    convertCheckoutCurrency,
    initiateCheckoutSession,
} from "@/services/currencyConversion";
```

### 2. Show Exchange Rate
```typescript
async function showRate() {
    const rate = await fetchLiveExchangeRate(contract, "USD", "USDC");
    console.log("1 USD =", (rate.rate / 1e8).toFixed(2), "USDC");
}
```

### 3. Convert & Lock in One Step
```typescript
async function handleCheckout(buyerAmount: bigint) {
    const session = await initiateCheckoutSession(
        contract,
        buyerAddress,
        "USD",
        buyerAmount,
        organizerAddress,
        "USDC"
    );
    
    console.log(`Buyer pays: ${buyerAmount / 1e8} USD`);
    console.log(`Org receives: ${session.lockedRate.exchangeRate.rate * buyerAmount / 100_000_000n} USDC`);
    console.log(`Rate locked for: ${session.lockedRate.lock_duration_seconds} seconds`);
}
```

### 4. Use Pre-built Component
```typescript
import CurrencyCheckout from "@/components/CurrencyCheckout";

<CurrencyCheckout
    contract={contract}
    buyerAddress={buyerAddress}
    organizerAddress={organizerAddress}
    poolId={poolId}
    onCheckoutComplete={(session) => console.log("Locked!", session)}
/>
```

## Understanding the Numbers

**Precision: 1e8 (8 decimals)**

```
Visible        Base Units          Explanation
─────────────────────────────────────────────────
1 USD          100_000_000         1 × 10^8
100 USD        10_000_000_000      100 × 10^8
100.50 USD     10_050_000_000      100.5 × 10^8
0.01 USD       1_000_000           0.01 × 10^8
```

**Exchange Rates: Same Precision**

```
Visible Rate   Stored As           Meaning
─────────────────────────────────────────────
1 USD = 1 USDC     100_000_000     1:1
1 USD = 2 USDC     200_000_000     Double
1 USD = 0.5 USDC   50_000_000      Half
```

**Conversion Math**

```
organizer_amount = (buyer_amount × rate) ÷ 100_000_000

Example:
buyer pays 100 USD at 1:1 rate
= (10_000_000_000 × 100_000_000) ÷ 100_000_000
= 10_000_000_000
= 100 USDC
```

## Common Errors & Fixes

| Error | Cause | Fix |
|-------|-------|-----|
| `ExchangeRateExpired` | Rate is stale (>15 min) | Call `fetchLiveExchangeRate()` again |
| `InvalidAmount` | Amount is 0 or negative | Validate user input (must be > 0) |
| `RateLockExpired` | 30-min lock window passed | Create new lock with `lockExchangeRate()` |
| `ConversionArithmeticError` | Amount too large | Use smaller amount |

## Workflow Diagram

```
┌─ Buyer Selects Currencies ─┐
│   USD → USDC               │
└─────────────┬──────────────┘
              ↓
┌─ Show Current Rate ────────┐
│ fetch_live_exchange_rate() │
└─────────────┬──────────────┘
              ↓
┌─ Buyer Enters Amount ──────┐
│   100 USD                  │
└─────────────┬──────────────┘
              ↓
┌─ Convert & Show Preview ───┐
│ convert_checkout_currency()│
│ → 100 USDC                 │
└─────────────┬──────────────┘
              ↓
┌─ Buyer Confirms ───────────┐
│ lock_exchange_rate()       │
│ Rate locked for 30 min     │
└─────────────┬──────────────┘
              ↓
┌─ Proceed to Payment ───────┐
│ Execute transaction        │
└────────────────────────────┘
```

## Files to Know

| File | What It Contains |
|------|------------------|
| `contract/contracts/predifi-contract/src/currency_conversion.rs` | Rust implementation |
| `contract/contracts/predifi-contract/src/currency_conversion_test.rs` | Rust tests (25+) |
| `frontend/src/services/currencyConversion.ts` | TypeScript service layer |
| `frontend/src/components/CurrencyCheckout.tsx` | React component |
| `CURRENCY_CONVERSION_SPEC.md` | Complete specification |
| `IMPLEMENTATION_GUIDE_CURRENCY_CONVERSION.md` | Detailed guide |

## Supported Currencies

**Buyer Pays (Fiat):**
- USD, EUR, GBP, JPY, CHF, CAD, AUD, SGD

**Organizer Receives (Crypto):**
- USDC, XLM, BTC, ETH

Add more in:
- Rust: `currency_conversion.rs` validate_currency_code()
- TypeScript: `currencyConversion.ts` SUPPORTED_* constants

## Testing Your Integration

### Manual Test (Rust)
```rust
#[test]
fn test_my_checkout_flow() {
    let buyer_amount = 100_000_000; // 100 USD
    let rate = 100_000_000; // 1:1
    let org_amount = (buyer_amount * rate) / 100_000_000;
    assert_eq!(org_amount, 100_000_000); // 100 USDC
}
```

### Manual Test (TypeScript)
```typescript
// In your test file
const rate = await fetchLiveExchangeRate(contract, "USD", "USDC");
expect(rate.rate).toBe(100_000_000n); // 1:1

const result = await convertCheckoutCurrency(contract, 100_000_000n, "USD", "USDC");
expect(result.targetAmount).toBe(100_000_000n);
```

### Run All Tests
```bash
cd contract/contracts/predifi-contract
cargo test currency_conversion
```

## Next: Deeper Integration

1. **Oracle Setup**: Integrate with Pyth for real rates (not 1:1)
2. **Pool Creation**: Accept buyer/organizer currency params
3. **Settlement**: Use locked rate for final payout
4. **Analytics**: Track conversion volume and rates

See `IMPLEMENTATION_GUIDE_CURRENCY_CONVERSION.md` for details.

## Still Questions?

- 📖 Read `CURRENCY_CONVERSION_SPEC.md` for complete details
- 🔧 Check `IMPLEMENTATION_GUIDE_CURRENCY_CONVERSION.md` for step-by-step
- 🧪 Look at tests in `currency_conversion_test.rs` for examples
- ❓ Check common errors section above

---

**You're ready!** Pick a file above and start integrating. ✨
