//! Geo-fenced ticket sales restrictions (#2307).

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoFenceRule {
    pub event_id: String,
    pub allowed_countries: HashSet<String>,
    pub blocked_countries: HashSet<String>,
    pub allowed_regions: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuyerLocation {
    pub country_code: String,
    pub region_code: Option<String>,
}

#[derive(Debug, Default)]
pub struct GeoFenceEnforcer {
    rules: HashMap<String, GeoFenceRule>,
}

impl GeoFenceEnforcer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures allowed/blocked countries and regions for an event.
    pub fn set_geo_fence_rules(
        &mut self,
        event_id: &str,
        allowed_countries: Vec<&str>,
        blocked_countries: Vec<&str>,
        allowed_regions: Vec<&str>,
    ) -> GeoFenceRule {
        let rule = GeoFenceRule {
            event_id: event_id.to_string(),
            allowed_countries: allowed_countries
                .into_iter()
                .map(|c| c.to_ascii_uppercase())
                .collect(),
            blocked_countries: blocked_countries
                .into_iter()
                .map(|c| c.to_ascii_uppercase())
                .collect(),
            allowed_regions: allowed_regions
                .into_iter()
                .map(|r| r.to_ascii_uppercase())
                .collect(),
        };
        self.rules.insert(event_id.to_string(), rule.clone());
        rule
    }

    /// Validates that a buyer location payload is well-formed.
    pub fn validate_buyer_location(location: &BuyerLocation) -> Result<BuyerLocation, String> {
        let country = location.country_code.trim().to_ascii_uppercase();
        if country.len() != 2 || !country.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err("buyer country_code must be a 2-letter ISO code".to_string());
        }
        Ok(BuyerLocation {
            country_code: country,
            region_code: location
                .region_code
                .as_ref()
                .map(|r| r.trim().to_ascii_uppercase())
                .filter(|r| !r.is_empty()),
        })
    }

    /// Enforces geo-fence rules for `event_id` against the buyer's location.
    pub fn enforce_geo_restriction(
        &self,
        event_id: &str,
        location: &BuyerLocation,
    ) -> Result<(), String> {
        let normalized = Self::validate_buyer_location(location)?;
        let Some(rule) = self.rules.get(event_id) else {
            return Ok(());
        };

        if rule.blocked_countries.contains(&normalized.country_code) {
            return Err(format!(
                "ticket sales blocked in country {}",
                normalized.country_code
            ));
        }

        if !rule.allowed_countries.is_empty()
            && !rule.allowed_countries.contains(&normalized.country_code)
        {
            return Err(format!(
                "ticket sales restricted to allowed countries (got {})",
                normalized.country_code
            ));
        }

        if !rule.allowed_regions.is_empty() {
            match &normalized.region_code {
                Some(region) if rule.allowed_regions.contains(region) => {}
                _ => return Err("buyer region is outside the allowed geo-fence".to_string()),
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_geo_fence_rules_allow_and_block() {
        let mut enforcer = GeoFenceEnforcer::new();
        enforcer.set_geo_fence_rules("evt-ny", vec!["US"], vec!["KP"], vec!["NY", "NJ"]);

        let ny_buyer = BuyerLocation {
            country_code: "us".to_string(),
            region_code: Some("ny".to_string()),
        };
        assert!(enforcer.enforce_geo_restriction("evt-ny", &ny_buyer).is_ok());

        let ca_buyer = BuyerLocation {
            country_code: "US".to_string(),
            region_code: Some("CA".to_string()),
        };
        assert!(enforcer.enforce_geo_restriction("evt-ny", &ca_buyer).is_err());

        let uk_buyer = BuyerLocation {
            country_code: "GB".to_string(),
            region_code: None,
        };
        assert!(enforcer.enforce_geo_restriction("evt-ny", &uk_buyer).is_err());
    }
}
