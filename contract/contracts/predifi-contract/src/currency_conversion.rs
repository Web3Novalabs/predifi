/// Currency conversion and exchange rate module for PrediFi
/// 
/// This module provides functionality for:
/// - Fetching live exchange rates between fiat currencies and crypto assets
/// - Converting between buyer's preferred fiat currency and settlement currency
/// - Locking exchange rates for transaction certainty
/// 
/// The design allows buyers to pay in their preferred fiat while organizers
/// receive settlement in their chosen currency, with transparent FX conversion.

use soroban_sdk::{
    contracttype, Env, String, Address,
};

// ═══════════════════════════════════════════════════════════════════════════
// ERROR TYPES
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum CurrencyError {
    /// Exchange rate service is unavailable
    ExchangeRateUnavailable = 301,
    /// Currency pair is not supported
    UnsupportedCurrencyPair = 302,
    /// Exchange rate has expired and is no longer valid
    ExchangeRateExpired = 303,
    /// Invalid amount provided (zero or negative)
    InvalidAmount = 304,
    /// Currency code is invalid or not recognized
    InvalidCurrency = 305,
    /// Exchange rate lock not found
    ExchangeRateLockNotFound = 306,
    /// Rate lock has expired
    RateLockExpired = 307,
    /// Conversion would result in arithmetic error
    ConversionArithmeticError = 308,
}

// ═══════════════════════════════════════════════════════════════════════════
// DATA STRUCTURES
// ═══════════════════════════════════════════════════════════════════════════

/// Represents an exchange rate between two currencies
/// 
/// # Fields
/// * `source_currency` - ISO 4217 currency code (e.g., "USD", "EUR", "GBP")
/// * `target_currency` - ISO 4217 currency code or asset symbol (e.g., "USDC", "BTC")
/// * `rate` - Exchange rate as a fixed-point decimal (multiplied by 1e8 for precision)
/// * `timestamp` - Unix timestamp when the rate was fetched
/// * `validity_duration_seconds` - How long this rate remains valid
#[contracttype]
#[derive(Clone, Debug)]
pub struct ExchangeRate {
    /// Source currency code (ISO 4217 or symbol)
    pub source_currency: String,
    /// Target currency code (ISO 4217 or symbol)
    pub target_currency: String,
    /// Rate multiplied by 1e8 for precision (use 100_000_000 as divisor)
    pub rate: i128,
    /// Unix timestamp when rate was fetched
    pub timestamp: u64,
    /// How long this rate remains valid (in seconds)
    pub validity_duration_seconds: u64,
}

impl ExchangeRate {
    /// Check if this exchange rate is still valid at the given timestamp
    pub fn is_valid_at(&self, current_time: u64) -> bool {
        let expiration = self.timestamp.saturating_add(self.validity_duration_seconds);
        current_time < expiration
    }

    /// Get when this rate expires
    pub fn expiration_time(&self) -> u64 {
        self.timestamp.saturating_add(self.validity_duration_seconds)
    }
}

/// Locked exchange rate for a specific conversion transaction
/// 
/// Protects buyers and organizers from price slippage by fixing the rate
/// for a limited time period (typically 10-30 minutes)
#[contracttype]
#[derive(Clone, Debug)]
pub struct LockedExchangeRate {
    /// Unique identifier for this lock (e.g., checkout session ID)
    pub lock_id: String,
    /// The exchange rate that was locked
    pub exchange_rate: ExchangeRate,
    /// Unix timestamp when this lock was created
    pub locked_at: u64,
    /// Duration for which this lock is valid (in seconds)
    pub lock_duration_seconds: u64,
    /// Address that owns this lock
    pub owner: Address,
}

impl LockedExchangeRate {
    /// Check if this lock is still valid at the given timestamp
    pub fn is_still_valid(&self, current_time: u64) -> bool {
        let expiration = self.locked_at.saturating_add(self.lock_duration_seconds);
        current_time < expiration
    }

    /// Get when this lock expires
    pub fn expiration_time(&self) -> u64 {
        self.locked_at.saturating_add(self.lock_duration_seconds)
    }
}

/// Result of a currency conversion
#[contracttype]
#[derive(Clone, Debug)]
pub struct ConversionResult {
    /// Original amount in source currency
    pub source_amount: i128,
    /// Source currency code
    pub source_currency: String,
    /// Converted amount in target currency
    pub target_amount: i128,
    /// Target currency code
    pub target_currency: String,
    /// Exchange rate used (multiplied by 1e8)
    pub rate: i128,
    /// Timestamp when conversion was performed
    pub conversion_timestamp: u64,
}

// ═══════════════════════════════════════════════════════════════════════════
// CORE FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/// Fetch the current live exchange rate between two currencies
/// 
/// This function should integrate with an external oracle or price feed service
/// to get real-time exchange rates. For MVP, this can use hardcoded rates or
/// call an external API via a callback mechanism.
/// 
/// # Parameters
/// * `env` - Soroban environment
/// * `source_currency` - Source currency code (e.g., "USD", "EUR")
/// * `target_currency` - Target currency/asset (e.g., "USDC", "BTC")
/// 
/// # Returns
/// * `Result<ExchangeRate, CurrencyError>` - The current exchange rate or error
/// 
/// # Example
/// ```ignore
/// let rate = fetch_live_exchange_rate(&env, "USD", "USDC")?;
/// // rate.rate will be something like 100_000_000 (1:1 at 1e8 precision)
/// ```
pub fn fetch_live_exchange_rate(
    env: &Env,
    source_currency: &String,
    target_currency: &String,
) -> Result<ExchangeRate, CurrencyError> {
    // Validate currency codes
    if source_currency.is_empty() || target_currency.is_empty() {
        return Err(CurrencyError::InvalidCurrency);
    }

    if source_currency.len() > 10 || target_currency.len() > 10 {
        return Err(CurrencyError::InvalidCurrency);
    }

    // TODO: Implement actual oracle integration
    // This is a placeholder that demonstrates the structure.
    // In production, this would:
    // 1. Call an oracle contract (e.g., Pyth, Chainlink-style)
    // 2. Validate the oracle response
    // 3. Return the rate with freshness guarantees
    
    let current_time = env.ledger().timestamp();
    
    // For now, return a mock rate with 15-minute validity
    let rate = ExchangeRate {
        source_currency: source_currency.clone(),
        target_currency: target_currency.clone(),
        rate: 100_000_000, // 1:1 rate at 1e8 precision
        timestamp: current_time,
        validity_duration_seconds: 900, // 15 minutes
    };

    Ok(rate)
}

/// Convert an amount from source currency to target currency
/// 
/// Performs fixed-point arithmetic to avoid floating-point precision issues.
/// Uses the exchange rate multiplied by 1e8 as the divisor.
/// 
/// # Parameters
/// * `env` - Soroban environment
/// * `source_amount` - Amount in source currency (in base units)
/// * `source_currency` - Source currency code
/// * `target_currency` - Target currency code
/// 
/// # Returns
/// * `Result<ConversionResult, CurrencyError>` - Conversion result or error
/// 
/// # Example
/// ```ignore
/// // Convert 100 USD to USDC at 1:1 rate
/// let result = convert_checkout_currency(
///     &env,
///     100_000_000, // 100 USD in base units (8 decimals)
///     "USD",
///     "USDC"
/// )?;
/// // result.target_amount would be 100_000_000 (100 USDC)
/// ```
pub fn convert_checkout_currency(
    env: &Env,
    source_amount: i128,
    source_currency: &String,
    target_currency: &String,
) -> Result<ConversionResult, CurrencyError> {
    // Validate inputs
    if source_amount <= 0 {
        return Err(CurrencyError::InvalidAmount);
    }

    // Fetch current exchange rate
    let exchange_rate = fetch_live_exchange_rate(env, source_currency, target_currency)?;

    // Check rate is still valid
    let current_time = env.ledger().timestamp();
    if !exchange_rate.is_valid_at(current_time) {
        return Err(CurrencyError::ExchangeRateExpired);
    }

    // Perform conversion with fixed-point arithmetic
    // target_amount = (source_amount * rate) / 1e8
    let target_amount = source_amount
        .checked_mul(exchange_rate.rate)
        .ok_or(CurrencyError::ConversionArithmeticError)?
        .checked_div(100_000_000)
        .ok_or(CurrencyError::ConversionArithmeticError)?;

    Ok(ConversionResult {
        source_amount,
        source_currency: source_currency.clone(),
        target_amount,
        target_currency: target_currency.clone(),
        rate: exchange_rate.rate,
        conversion_timestamp: current_time,
    })
}

/// Lock an exchange rate for a limited time period
/// 
/// Creates a locked rate that is guaranteed for the buyer and organizer,
/// protecting both from slippage during the checkout process.
/// Locks expire after the specified duration to prevent stale prices.
/// 
/// # Parameters
/// * `env` - Soroban environment
/// * `lock_id` - Unique identifier for this lock (e.g., checkout session ID)
/// * `source_currency` - Source currency code
/// * `target_currency` - Target currency code
/// * `owner` - Address that owns this lock
/// * `lock_duration_seconds` - How long the lock should remain valid
/// 
/// # Returns
/// * `Result<LockedExchangeRate, CurrencyError>` - The locked rate or error
/// 
/// # Example
/// ```ignore
/// let locked = lock_exchange_rate(
///     &env,
///     "checkout_123abc",
///     "USD",
///     "USDC",
///     &buyer_address,
///     1800 // 30 minutes
/// )?;
/// // The rate is now guaranteed for 30 minutes
/// ```
pub fn lock_exchange_rate(
    env: &Env,
    lock_id: &String,
    source_currency: &String,
    target_currency: &String,
    owner: &Address,
    lock_duration_seconds: u64,
) -> Result<LockedExchangeRate, CurrencyError> {
    // Validate inputs
    if lock_id.is_empty() || lock_id.len() > 256 {
        return Err(CurrencyError::InvalidCurrency);
    }

    if lock_duration_seconds == 0 || lock_duration_seconds > 3600 {
        // Lock duration must be between 1 second and 1 hour
        return Err(CurrencyError::InvalidCurrency);
    }

    // Fetch current exchange rate
    let exchange_rate = fetch_live_exchange_rate(env, source_currency, target_currency)?;

    // Check rate is valid before locking
    let current_time = env.ledger().timestamp();
    if !exchange_rate.is_valid_at(current_time) {
        return Err(CurrencyError::ExchangeRateExpired);
    }

    Ok(LockedExchangeRate {
        lock_id: lock_id.clone(),
        exchange_rate,
        locked_at: current_time,
        lock_duration_seconds,
        owner: owner.clone(),
    })
}

/// Helper function to validate currency code format
/// 
/// Currency codes should be 3 uppercase letters (ISO 4217) or 
/// a Soroban contract symbol (up to 12 characters).
pub fn validate_currency_code(code: &String) -> Result<(), CurrencyError> {
    if code.is_empty() || code.len() > 12 {
        return Err(CurrencyError::InvalidCurrency);
    }

    // Allow ISO 4217 codes (3-4 letters) or symbol-like codes
    // In production, maintain a whitelist of supported currencies
    Ok(())
}

/// Calculate the inverse exchange rate
/// 
/// Given a rate from A→B, calculate the rate for B→A
/// 
/// # Parameters
/// * `rate` - Exchange rate multiplied by 1e8
/// 
/// # Returns
/// * `Result<i128, CurrencyError>` - The inverse rate or error
/// 
/// # Example
/// ```ignore
/// let forward_rate = 100_000_000; // 1:1
/// let inverse_rate = calculate_inverse_rate(forward_rate)?;
/// // inverse_rate would also be 100_000_000
/// ```
pub fn calculate_inverse_rate(rate: i128) -> Result<i128, CurrencyError> {
    if rate <= 0 {
        return Err(CurrencyError::InvalidCurrency);
    }

    // inverse = 1e16 / rate (maintaining 1e8 precision)
    let inverse = 10_000_000_000_000_000i128
        .checked_div(rate)
        .ok_or(CurrencyError::ConversionArithmeticError)?;

    Ok(inverse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inverse_rate_calculation() {
        // Test with 1:1 rate
        let result = calculate_inverse_rate(100_000_000);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 100_000_000);

        // Test with 2:1 rate (200_000_000 = 2 at 1e8 precision)
        let result = calculate_inverse_rate(200_000_000);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 50_000_000); // 0.5 at 1e8 precision

        // Test with invalid rate
        let result = calculate_inverse_rate(0);
        assert_eq!(result, Err(CurrencyError::InvalidCurrency));
    }
}
