//! Payout calculation module.
//!
//! Extracted from `lib.rs` to keep the main contract file manageable.
//! All functions here are pure and operate on primitive types so they can be
//! unit-tested independently of the contract entrypoints.

/// Calculate the payout for a single winning bet.
///
/// * `stake` - amount staked by the user
/// * `total_winning_stake` - total stake placed on the winning outcome
/// * `total_pool` - total pool available for distribution
///
/// Returns `0` when there are no winning stakes or the pool is empty.
pub fn calculate_payout(stake: u128, total_winning_stake: u128, total_pool: u128) -> u128 {
    if total_winning_stake == 0 || total_pool == 0 || stake == 0 {
        return 0;
    }
    stake.saturating_mul(total_pool) / total_winning_stake
}

/// Calculate payouts for a list of winning stakes.
///
/// Each entry in `winning_stakes` is the stake of a single winner. The returned
/// vector has the same length and ordering as the input.
pub fn calculate_payouts(winning_stakes: &[u128], total_pool: u128) -> Vec<u128> {
    let total_winning_stake: u128 = winning_stakes.iter().copied().sum();
    winning_stakes
        .iter()
        .map(|&stake| calculate_payout(stake, total_winning_stake, total_pool))
        .collect()
}

/// Calculate the platform fee taken from a payout.
///
/// `fee_bps` is expressed in basis points (1/100 of a percent).
pub fn calculate_fee(amount: u128, fee_bps: u128) -> u128 {
    if amount == 0 || fee_bps == 0 {
        return 0;
    }
    amount.saturating_mul(fee_bps) / 10_000
}

/// Calculate the net payout after deducting the platform fee.
pub fn calculate_net_payout(amount: u128, fee_bps: u128) -> u128 {
    amount.saturating_sub(calculate_fee(amount, fee_bps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payout_proportional_to_stake() {
        // Two winners with stakes 100 and 300, pool of 800.
        assert_eq!(calculate_payout(100, 400, 800), 200);
        assert_eq!(calculate_payout(300, 400, 800), 600);
    }

    #[test]
    fn payout_zero_when_no_winning_stake() {
        assert_eq!(calculate_payout(100, 0, 800), 0);
        assert_eq!(calculate_payout(0, 400, 800), 0);
        assert_eq!(calculate_payout(100, 400, 0), 0);
    }

    #[test]
    fn payouts_for_multiple_winners() {
        let stakes = [100u128, 300u128];
        let payouts = calculate_payouts(&stakes, 800);
        assert_eq!(payouts, vec![200, 600]);
    }

    #[test]
    fn payouts_empty_input() {
        let payouts = calculate_payouts(&[], 800);
        assert!(payouts.is_empty());
    }

    #[test]
    fn fee_calculation() {
        // 2.5% fee on 1000 = 25
        assert_eq!(calculate_fee(1000, 250), 25);
        assert_eq!(calculate_fee(1000, 0), 0);
        assert_eq!(calculate_fee(0, 250), 0);
    }

    #[test]
    fn net_payout_deducts_fee() {
        assert_eq!(calculate_net_payout(1000, 250), 975);
        assert_eq!(calculate_net_payout(1000, 0), 1000);
    }
}
