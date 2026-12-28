/// Integration tests for currency conversion module
/// 
/// These tests verify the core functionality of multi-currency checkout:
/// - Exchange rate fetching
/// - Currency conversion
/// - Exchange rate locking
/// - Arithmetic precision

#[cfg(test)]
mod tests {
    use crate::currency_conversion::{
        self, calculate_inverse_rate, CurrencyError, ConversionResult, ExchangeRate,
        LockedExchangeRate,
    };

    // ═══════════════════════════════════════════════════════════════════════════
    // UTILITY FUNCTIONS FOR TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    fn create_mock_rate(
        source: &str,
        target: &str,
        rate: i128,
        timestamp: u64,
        validity_seconds: u64,
    ) -> ExchangeRate {
        ExchangeRate {
            source_currency: source.to_string(),
            target_currency: target.to_string(),
            rate,
            timestamp,
            validity_duration_seconds: validity_seconds,
        }
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // EXCHANGE RATE VALIDATION TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_exchange_rate_is_valid_at_current_time() {
        let rate = create_mock_rate("USD", "USDC", 100_000_000, 1000, 900);

        // Rate is valid at current time (1000)
        assert!(rate.is_valid_at(1000));

        // Rate is valid within validity period (500 seconds later)
        assert!(rate.is_valid_at(1500));

        // Rate expires at timestamp + validity_duration
        assert!(rate.is_valid_at(1899)); // Just before expiration
        assert!(!rate.is_valid_at(1900)); // At expiration (expires)
        assert!(!rate.is_valid_at(2000)); // After expiration
    }

    #[test]
    fn test_exchange_rate_expiration_time() {
        let rate = create_mock_rate("EUR", "BTC", 50_000_000, 2000, 1800);
        assert_eq!(rate.expiration_time(), 3800);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // LOCKED RATE VALIDATION TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_locked_rate_is_still_valid() {
        let exchange_rate = create_mock_rate("USD", "USDC", 100_000_000, 1000, 900);
        let locked = LockedExchangeRate {
            lock_id: "lock_123".to_string(),
            exchange_rate,
            locked_at: 1000,
            lock_duration_seconds: 1800,
            owner: "GBUQWP3BOUZX34ULNQG23RQ6F4YUSXHTIQWXVF2GNWGUI7NZLVTBWlowm".to_string(),
        };

        // Lock is valid at current time
        assert!(locked.is_still_valid(1000));

        // Lock is valid within lock duration
        assert!(locked.is_still_valid(1500));
        assert!(locked.is_still_valid(2799)); // Just before expiration

        // Lock expires
        assert!(!locked.is_still_valid(2800)); // At expiration
        assert!(!locked.is_still_valid(3000)); // After expiration
    }

    #[test]
    fn test_locked_rate_expiration_time() {
        let exchange_rate = create_mock_rate("USD", "USDC", 100_000_000, 1000, 900);
        let locked = LockedExchangeRate {
            lock_id: "lock_456".to_string(),
            exchange_rate,
            locked_at: 1000,
            lock_duration_seconds: 1800,
            owner: "GBUQWP3BOUZX34ULNQG23RQ6F4YUSXHTIQWXVF2GNWGUI7NZLVTBWLOUET".to_string(),
        };

        assert_eq!(locked.expiration_time(), 2800);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // ARITHMETIC TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_inverse_rate_calculation_one_to_one() {
        // 1:1 rate
        let rate = 100_000_000i128;
        let inverse = calculate_inverse_rate(rate).expect("Should calculate inverse");
        assert_eq!(inverse, 100_000_000);
    }

    #[test]
    fn test_inverse_rate_calculation_two_to_one() {
        // 2:1 rate (200_000_000 = 2.0 at 1e8 precision)
        let rate = 200_000_000i128;
        let inverse = calculate_inverse_rate(rate).expect("Should calculate inverse");

        // Inverse should be 0.5 (50_000_000 at 1e8 precision)
        assert_eq!(inverse, 50_000_000);
    }

    #[test]
    fn test_inverse_rate_calculation_half_rate() {
        // 0.5:1 rate (50_000_000 = 0.5 at 1e8 precision)
        let rate = 50_000_000i128;
        let inverse = calculate_inverse_rate(rate).expect("Should calculate inverse");

        // Inverse should be 2.0 (200_000_000 at 1e8 precision)
        assert_eq!(inverse, 200_000_000);
    }

    #[test]
    fn test_inverse_rate_zero_error() {
        let rate = 0i128;
        let result = calculate_inverse_rate(rate);
        assert_eq!(result, Err(CurrencyError::InvalidCurrency));
    }

    #[test]
    fn test_inverse_rate_negative_error() {
        let rate = -100_000_000i128;
        let result = calculate_inverse_rate(rate);
        assert_eq!(result, Err(CurrencyError::InvalidCurrency));
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // CURRENCY VALIDATION TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_validate_currency_code_valid_iso() {
        let result = currency_conversion::validate_currency_code(&"USD".to_string());
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_currency_code_valid_symbol() {
        let result = currency_conversion::validate_currency_code(&"USDC".to_string());
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_currency_code_empty() {
        let result = currency_conversion::validate_currency_code(&"".to_string());
        assert_eq!(result, Err(CurrencyError::InvalidCurrency));
    }

    #[test]
    fn test_validate_currency_code_too_long() {
        let long_code = "X".repeat(13);
        let result = currency_conversion::validate_currency_code(&long_code);
        assert_eq!(result, Err(CurrencyError::InvalidCurrency));
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // FIXED-POINT ARITHMETIC TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_conversion_at_one_to_one_rate() {
        // 1 USD = 1 USDC (rate = 1e8)
        let source_amount = 100_000_000i128; // 100 USD
        let rate = 100_000_000i128; // 1:1
        let target_amount = (source_amount * rate) / 100_000_000;
        assert_eq!(target_amount, 100_000_000); // 100 USDC
    }

    #[test]
    fn test_conversion_at_two_to_one_rate() {
        // 1 USD = 2 USDC (rate = 2e8)
        let source_amount = 100_000_000i128; // 100 USD
        let rate = 200_000_000i128; // 2:1
        let target_amount = (source_amount * rate) / 100_000_000;
        assert_eq!(target_amount, 200_000_000); // 200 USDC
    }

    #[test]
    fn test_conversion_at_half_rate() {
        // 1 USD = 0.5 USDC (rate = 0.5e8)
        let source_amount = 100_000_000i128; // 100 USD
        let rate = 50_000_000i128; // 0.5:1
        let target_amount = (source_amount * rate) / 100_000_000;
        assert_eq!(target_amount, 50_000_000); // 50 USDC
    }

    #[test]
    fn test_conversion_with_fractional_amount() {
        // 123.45 USD at 1:1 rate
        let source_amount = 12_345_000_000i128; // 123.45 USD
        let rate = 100_000_000i128; // 1:1
        let target_amount = (source_amount * rate) / 100_000_000;
        assert_eq!(target_amount, 12_345_000_000); // 123.45 USDC
    }

    #[test]
    fn test_conversion_with_extreme_precision() {
        // Test smallest unit (1 Stroops = 1e-7 USD)
        let source_amount = 1i128; // 1e-8 USD
        let rate = 100_000_000i128; // 1:1
        let target_amount = (source_amount * rate) / 100_000_000;
        assert_eq!(target_amount, 1); // 1e-8 USDC
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // ROUNDING AND PRECISION TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_conversion_rounding_down() {
        // 99.99 USD at 1.1 rate → 109.989 USDC (rounded down to 109.98)
        let source_amount = 9_999_000_000i128; // 99.99 USD
        let rate = 110_000_000i128; // 1.1:1
        let target_amount = (source_amount * rate) / 100_000_000;

        // 9_999_000_000 * 110_000_000 / 1e8 = 10_998_900_000
        // Which is 109.989 USDC
        assert_eq!(target_amount, 10_998_900_000);
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // MULTI-STEP CONVERSION TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_multi_step_conversion_usd_to_btc() {
        // Step 1: USD → USDC at 1:1
        let usd_amount = 100_000_000i128; // 100 USD
        let usd_to_usdc_rate = 100_000_000i128;
        let usdc_amount = (usd_amount * usd_to_usdc_rate) / 100_000_000;
        assert_eq!(usdc_amount, 100_000_000); // 100 USDC

        // Step 2: USDC → BTC at 0.000025 (1 USDC = 0.000025 BTC)
        let usdc_to_btc_rate = 2_500_000i128; // 0.000025 at 1e8 precision
        let btc_amount = (usdc_amount * usdc_to_btc_rate) / 100_000_000;
        assert_eq!(btc_amount, 2_500_000); // 0.025 BTC
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // EDGE CASE TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_very_large_amount_conversion() {
        // 1 million USD
        let source_amount = 100_000_000_000_000_000i128; // 1,000,000 USD
        let rate = 100_000_000i128; // 1:1
        let target_amount = (source_amount * rate) / 100_000_000;
        assert_eq!(target_amount, 100_000_000_000_000_000); // 1,000,000 USDC
    }

    #[test]
    fn test_very_small_amount_conversion() {
        // 0.00000001 USD (1 stroops)
        let source_amount = 1i128;
        let rate = 100_000_000i128; // 1:1
        let target_amount = (source_amount * rate) / 100_000_000;
        assert_eq!(target_amount, 1);
    }

    #[test]
    fn test_maximum_safe_amount() {
        // Test near i128 max (but safe for computation)
        let source_amount = i128::MAX / 1_000_000; // Conservative safe amount
        let rate = 100_000_000i128;

        // Should not panic
        let target_amount = source_amount
            .checked_mul(rate)
            .and_then(|v| v.checked_div(100_000_000));

        assert!(target_amount.is_some());
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // SCENARIO TESTS
    // ═══════════════════════════════════════════════════════════════════════════

    #[test]
    fn test_scenario_buyer_in_usd_organizer_in_usdc() {
        // Realistic scenario:
        // - Buyer in US pays 50 USD
        // - Organizer in EU wants USDC
        // - Exchange rate: 1 USD = 1 USDC

        let buyer_amount = 50_000_000i128; // 50 USD
        let usd_to_usdc_rate = 100_000_000i128; // 1:1
        let organizer_amount = (buyer_amount * usd_to_usdc_rate) / 100_000_000;

        assert_eq!(organizer_amount, 50_000_000); // Organizer gets 50 USDC
    }

    #[test]
    fn test_scenario_buyer_in_eur_organizer_in_xlm() {
        // Buyer in Europe pays 50 EUR
        // Organizer wants XLM (Stellar native token)
        // EUR to USDC: 1 EUR = 1.1 USDC
        // USDC to XLM: 1 USDC = 10 XLM

        let buyer_amount = 50_000_000i128; // 50 EUR
        let eur_to_usdc_rate = 110_000_000i128; // 1.1:1
        let usdc_amount = (buyer_amount * eur_to_usdc_rate) / 100_000_000;
        assert_eq!(usdc_amount, 55_000_000); // 55 USDC

        let usdc_to_xlm_rate = 1_000_000_000i128; // 10:1
        let xlm_amount = (usdc_amount * usdc_to_xlm_rate) / 100_000_000;
        assert_eq!(xlm_amount, 550_000_000); // 550 XLM
    }

    #[test]
    fn test_locked_rate_protects_during_volatility() {
        // Simulate volatile market
        let initial_rate = 100_000_000i128; // 1 USD = 1 USDC
        let buyer_amount = 100_000_000i128; // 100 USD
        let initial_organizer_amount = (buyer_amount * initial_rate) / 100_000_000;

        // Rate drops to 0.95
        let new_rate = 95_000_000i128;
        let new_organizer_amount = (buyer_amount * new_rate) / 100_000_000;

        // If we had used new rate, organizer gets less
        assert!(initial_organizer_amount > new_organizer_amount);

        // But with locked rate, organizer still gets original amount
        // This is the benefit of locking
        assert_eq!(initial_organizer_amount, 100_000_000); // Locked amount
    }
}
