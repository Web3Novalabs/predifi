//! # Sponsor banner rotation and impression tracking (Issue #2296)
//!
//! Operators register sponsor banners against a pool (an "event page"). The
//! displayed banner rotates by weighted random draw, and impressions / clicks
//! are tracked per banner so a click-through-rate report can be produced.
//!
//! * Weights are relative: a banner of weight 3 is shown ~3x as often as one of weight 1.
//! * Rotation is rate-limited to once per `SPONSOR_ROTATION_INTERVAL_SECS` so it
//!   cannot be spammed; calls inside the window return the current banner.
//! * Randomness is Soroban's PRNG – fine for ad display, **not** for anything
//!   value-bearing.

use soroban_sdk::{contractimpl, contracttype, Address, Env, String, Symbol, Vec};

use crate::{
    DataKey, ExtKey, PredifiContract, PredifiContractArgs, PredifiContractClient, PredifiError,
};

/// Minimum seconds between two rotations of the same pool's banner.
pub const SPONSOR_ROTATION_INTERVAL_SECS: u64 = 60;
/// Maximum banners per pool.
pub const MAX_SPONSOR_BANNERS: u32 = 20;
/// Maximum weight of a single banner.
pub const MAX_SPONSOR_WEIGHT: u32 = 1_000;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SponsorBanner {
    pub id: u32,
    pub sponsor: Address,
    pub banner_uri: String,
    pub weight: u32,
    pub impressions: u64,
    pub clicks: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SponsorReportEntry {
    pub banner_id: u32,
    pub sponsor: Address,
    pub impressions: u64,
    pub clicks: u64,
    /// Click-through rate in basis points (`clicks * 10_000 / impressions`).
    pub ctr_bps: u32,
}

impl PredifiContract {
    fn load_banners(env: &Env, pool_id: u64) -> Vec<SponsorBanner> {
        env.storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::SponsorBanners(pool_id)))
            .unwrap_or_else(|| Vec::new(env))
    }

    fn store_banners(env: &Env, pool_id: u64, banners: &Vec<SponsorBanner>) {
        let key = DataKey::Ext(ExtKey::SponsorBanners(pool_id));
        env.storage().persistent().set(&key, banners);
        Self::extend_persistent(env, &key);
    }
}

#[contractimpl]
impl PredifiContract {
    /// Register a sponsor banner for a pool (admin only). Returns the banner ID.
    pub fn add_sponsor_banner(
        env: Env,
        admin: Address,
        pool_id: u64,
        sponsor: Address,
        banner_uri: String,
        weight: u32,
    ) -> Result<u32, PredifiError> {
        Self::require_not_paused(&env)?;
        admin.require_auth();
        Self::require_admin_role(&env, &admin, "add_sponsor_banner")?;
        if weight == 0
            || weight > MAX_SPONSOR_WEIGHT
            || banner_uri.is_empty()
            || banner_uri.len() > 256
        {
            return Err(PredifiError::InvalidData);
        }
        if !env.storage().persistent().has(&DataKey::Pool(pool_id)) {
            return Err(PredifiError::PoolNotFound);
        }

        let mut banners = Self::load_banners(&env, pool_id);
        if banners.len() >= MAX_SPONSOR_BANNERS {
            return Err(PredifiError::InvalidData);
        }
        let id = banners.len();
        banners.push_back(SponsorBanner {
            id,
            sponsor,
            banner_uri,
            weight,
            impressions: 0,
            clicks: 0,
        });
        Self::store_banners(&env, pool_id, &banners);
        env.events()
            .publish((Symbol::new(&env, "sponsor_added"), pool_id), id);
        Ok(id)
    }

    /// Pick the banner to display via a weighted random draw and return its ID.
    ///
    /// Callable by anyone; inside the rotation window it returns the current
    /// banner without changing state.
    pub fn rotate_sponsor_banners(env: Env, pool_id: u64) -> Result<u32, PredifiError> {
        let banners = Self::load_banners(&env, pool_id);
        if banners.is_empty() {
            return Err(PredifiError::InvalidData);
        }
        let now = env.ledger().timestamp();
        if let Some((id, at)) = env
            .storage()
            .persistent()
            .get::<_, (u32, u64)>(&DataKey::Ext(ExtKey::SponsorCurrent(pool_id)))
        {
            if now < at + SPONSOR_ROTATION_INTERVAL_SECS {
                return Ok(id);
            }
        }

        let total: u64 = banners.iter().map(|b| b.weight as u64).sum();
        let mut draw = env.prng().gen_range::<u64>(0..total);
        let mut chosen = banners.get_unchecked(0).id;
        for b in banners.iter() {
            if draw < b.weight as u64 {
                chosen = b.id;
                break;
            }
            draw -= b.weight as u64;
        }

        let key = DataKey::Ext(ExtKey::SponsorCurrent(pool_id));
        env.storage().persistent().set(&key, &(chosen, now));
        Self::extend_persistent(&env, &key);
        env.events()
            .publish((Symbol::new(&env, "sponsor_rotated"), pool_id), chosen);
        Ok(chosen)
    }

    /// Currently displayed banner ID, if one has been drawn.
    pub fn get_current_sponsor_banner(env: Env, pool_id: u64) -> Option<u32> {
        env.storage()
            .persistent()
            .get::<_, (u32, u64)>(&DataKey::Ext(ExtKey::SponsorCurrent(pool_id)))
            .map(|(id, _)| id)
    }

    /// Record an impression (and optionally a click) for a banner.
    ///
    /// Restricted to the Operator role (the indexer / backend), so impression
    /// counts cannot be inflated by arbitrary callers.
    pub fn record_sponsor_impression(
        env: Env,
        operator: Address,
        pool_id: u64,
        banner_id: u32,
        clicked: bool,
    ) -> Result<(), PredifiError> {
        Self::require_not_paused(&env)?;
        operator.require_auth();
        Self::require_role(&env, &operator, 1)?;

        let mut banners = Self::load_banners(&env, pool_id);
        let mut b = banners.get(banner_id).ok_or(PredifiError::InvalidData)?;
        b.impressions = b.impressions.saturating_add(1);
        if clicked {
            b.clicks = b.clicks.saturating_add(1);
        }
        banners.set(banner_id, b);
        Self::store_banners(&env, pool_id, &banners);
        Ok(())
    }

    /// Per-sponsor impressions, clicks and click-through rate for a pool.
    pub fn generate_sponsor_report(env: Env, pool_id: u64) -> Vec<SponsorReportEntry> {
        let mut out = Vec::new(&env);
        for b in Self::load_banners(&env, pool_id).iter() {
            let ctr_bps = if b.impressions == 0 {
                0
            } else {
                ((b.clicks as u128 * 10_000) / b.impressions as u128) as u32
            };
            out.push_back(SponsorReportEntry {
                banner_id: b.id,
                sponsor: b.sponsor,
                impressions: b.impressions,
                clicks: b.clicks,
                ctr_bps,
            });
        }
        out
    }
}
