//! Dynamic pricing algorithm based on demand velocity, inventory, and time-to-event (#2310).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PricingCurveConfig {
    pub base_price_cents: u64,
    pub min_price_cents: u64,
    pub max_price_cents: u64,
    pub total_inventory: u64,
    pub remaining_inventory: u64,
    pub demand_velocity_per_hour: f64,
    pub hours_to_event: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PricingDecisionLog {
    pub event_id: String,
    pub previous_price_cents: u64,
    pub new_price_cents: u64,
    pub scarcity_ratio: f64,
    pub demand_velocity_per_hour: f64,
    pub hours_to_event: f64,
    pub recorded_at_unix: u64,
}

/// Calculates a bounded dynamic ticket price from inventory scarcity, demand velocity, and time-to-event.
pub fn calculate_dynamic_price(cfg: &PricingCurveConfig) -> u64 {
    if cfg.total_inventory == 0 {
        return cfg.base_price_cents.clamp(cfg.min_price_cents, cfg.max_price_cents);
    }

    let sold = cfg.total_inventory.saturating_sub(cfg.remaining_inventory) as f64;
    let scarcity_ratio = (sold / cfg.total_inventory as f64).clamp(0.0, 1.0);
    let demand_factor = (cfg.demand_velocity_per_hour.max(0.0) / 50.0).min(0.6);
    let urgency_factor = if cfg.hours_to_event <= 24.0 {
        0.25
    } else if cfg.hours_to_event <= 72.0 {
        0.10
    } else {
        0.0
    };

    let multiplier = 1.0 + (scarcity_ratio * 0.5) + demand_factor + urgency_factor;
    let raw = (cfg.base_price_cents as f64 * multiplier).round() as u64;
    raw.clamp(cfg.min_price_cents, cfg.max_price_cents)
}

/// Applies the calculated price adjustment and returns the updated price.
pub fn apply_price_adjustment(current_price_cents: &mut u64, cfg: &PricingCurveConfig) -> u64 {
    let next_price = calculate_dynamic_price(cfg);
    *current_price_cents = next_price;
    next_price
}

/// Produces an auditable pricing decision log entry.
pub fn log_pricing_decision(
    event_id: &str,
    previous_price_cents: u64,
    new_price_cents: u64,
    cfg: &PricingCurveConfig,
    recorded_at_unix: u64,
) -> PricingDecisionLog {
    let sold = cfg.total_inventory.saturating_sub(cfg.remaining_inventory) as f64;
    let scarcity_ratio = if cfg.total_inventory == 0 {
        0.0
    } else {
        (sold / cfg.total_inventory as f64).clamp(0.0, 1.0)
    };

    PricingDecisionLog {
        event_id: event_id.to_string(),
        previous_price_cents,
        new_price_cents,
        scarcity_ratio,
        demand_velocity_per_hour: cfg.demand_velocity_per_hour,
        hours_to_event: cfg.hours_to_event,
        recorded_at_unix,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dynamic_pricing_scales_with_demand_and_respects_bounds() {
        let cfg = PricingCurveConfig {
            base_price_cents: 5_000,
            min_price_cents: 4_000,
            max_price_cents: 12_000,
            total_inventory: 100,
            remaining_inventory: 10,
            demand_velocity_per_hour: 25.0,
            hours_to_event: 12.0,
        };

        let mut price = 5_000;
        let updated = apply_price_adjustment(&mut price, &cfg);
        assert!(updated > 5_000);
        assert!(updated <= 12_000);

        let log = log_pricing_decision("evt-1", 5_000, updated, &cfg, 1_700_000_000);
        assert_eq!(log.new_price_cents, updated);
        assert!((log.scarcity_ratio - 0.9).abs() < 1e-9);
    }
}
