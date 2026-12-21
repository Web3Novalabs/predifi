use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferralLink {
    pub code: String,
    pub referrer_id: String,
    pub event_id: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferralConversion {
    pub code: String,
    pub referred_user_id: String,
    pub ticket_order_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferralReward {
    pub referrer_id: String,
    pub points_awarded: u32,
    pub discount_code: String,
}

#[derive(Debug, Default)]
pub struct ReferralProgramStore {
    links: HashMap<String, ReferralLink>,
    conversions: Vec<ReferralConversion>,
    points_by_user: HashMap<String, u32>,
}

impl ReferralProgramStore {
    pub fn user_points(&self, user_id: &str) -> u32 {
        self.points_by_user.get(user_id).copied().unwrap_or(0)
    }

    pub fn conversion_count(&self, code: &str) -> usize {
        self.conversions.iter().filter(|c| c.code == code).count()
    }
}

pub fn generate_referral_link(
    store: &mut ReferralProgramStore,
    referrer_id: &str,
    event_id: &str,
    base_url: &str,
) -> ReferralLink {
    let mut hasher = Sha256::new();
    hasher.update(referrer_id.as_bytes());
    hasher.update(b":");
    hasher.update(event_id.as_bytes());
    let digest = hex::encode(hasher.finalize());
    let code = digest[..10].to_string();
    let link = ReferralLink {
        code: code.clone(),
        referrer_id: referrer_id.to_string(),
        event_id: event_id.to_string(),
        url: format!("{}/events/{}?ref={}", base_url.trim_end_matches('/'), event_id, code),
    };
    store.links.insert(code, link.clone());
    link
}

pub fn track_referral_conversion(
    store: &mut ReferralProgramStore,
    code: &str,
    referred_user_id: &str,
    ticket_order_id: &str,
) -> Result<ReferralConversion, String> {
    let link = store
        .links
        .get(code)
        .ok_or_else(|| "unknown referral code".to_string())?;
    if link.referrer_id == referred_user_id {
        return Err("self-referrals are not eligible".to_string());
    }
    let duplicate = store.conversions.iter().any(|c| {
        c.code == code
            && (c.referred_user_id == referred_user_id || c.ticket_order_id == ticket_order_id)
    });
    if duplicate {
        return Err("conversion already recorded".to_string());
    }
    let conversion = ReferralConversion {
        code: code.to_string(),
        referred_user_id: referred_user_id.to_string(),
        ticket_order_id: ticket_order_id.to_string(),
    };
    store.conversions.push(conversion.clone());
    Ok(conversion)
}

pub fn issue_referral_reward(
    store: &mut ReferralProgramStore,
    conversion: &ReferralConversion,
    points: u32,
) -> Result<ReferralReward, String> {
    let link = store
        .links
        .get(&conversion.code)
        .ok_or_else(|| "unknown referral code".to_string())?;
    let entry = store
        .points_by_user
        .entry(link.referrer_id.clone())
        .or_insert(0);
    *entry += points;
    Ok(ReferralReward {
        referrer_id: link.referrer_id.clone(),
        points_awarded: points,
        discount_code: format!("REF-{}-{}", conversion.code.to_ascii_uppercase(), points),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_referral_conversion_and_issues_reward() {
        let mut store = ReferralProgramStore::default();
        let link = generate_referral_link(&mut store, "alice", "evt-77", "https://predifi.app");
        assert!(link.url.contains(&link.code));

        let conversion = track_referral_conversion(&mut store, &link.code, "bob", "ord-55")
            .expect("conversion should record");
        assert_eq!(store.conversion_count(&link.code), 1);

        let reward =
            issue_referral_reward(&mut store, &conversion, 250).expect("reward should issue");
        assert_eq!(reward.points_awarded, 250);
        assert_eq!(store.user_points("alice"), 250);
    }
}
