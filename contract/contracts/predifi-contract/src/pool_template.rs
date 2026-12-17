//! # Pool Templates for Recurring Markets (Issue #2202)
//!
//! Allows pool creators to save a reusable pool configuration as a named
//! template and later instantiate new pools from it. This eliminates
//! redundant input for recurring markets (e.g., weekly BTC price predictions)
//! and makes the creation flow faster and less error-prone.
//!
//! ## Mechanics
//!
//! 1. **Save** — a creator calls `save_pool_template` with a `PoolConfig`-like
//!    struct plus a human-readable name. A unique `template_id` is returned.
//!    The template is stored under `DataKey::PoolTemplate(creator, template_id)`.
//! 2. **List** — `get_creator_templates` returns all template IDs owned by a
//!    creator. `get_pool_template` fetches a single template.
//! 3. **Instantiate** — `create_pool_from_template` calls through to the
//!    standard `create_pool` machinery, overriding only `end_time` (which must
//!    always be a fresh future timestamp). All other fields are inherited from
//!    the saved template.
//! 4. **Delete** — `delete_pool_template` removes a template. Only the owner
//!    (the saving creator) may delete it.
//!
//! ## Storage Layout
//!
//! | Key | Value |
//! |-----|-------|
//! | `PoolTemplateCtr(creator)` | `u32` — monotonic template ID counter per creator |
//! | `PoolTemplate(creator, id)` | `PoolTemplateData` |

use soroban_sdk::{contractimpl, contracttype, Address, Env, String, Symbol, Vec};

use crate::{
    pool::PoolConfig,
    DataKey,
    PredifiContract,
    PredifiContractArgs,
    PredifiContractClient,
    PredifiError,
};

// ── Storage keys (appended to DataKey enum via pattern matching) ──────────

/// A saved pool template owned by a creator.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolTemplateData {
    /// Human-readable name for this template (max 64 bytes).
    pub name: String,
    /// The creator who owns and may instantiate this template.
    pub creator: Address,
    /// Monotonic template ID scoped to the creator (returned by `save_pool_template`).
    pub template_id: u32,
    /// Betting token — must still be whitelisted at instantiation time.
    pub token: Address,
    /// Number of outcomes (2..=MAX_OPTIONS_COUNT).
    pub options_count: u32,
    /// Market category symbol.
    pub category: Symbol,
    /// Reusable pool configuration fields (description, stake limits, etc.).
    pub config: PoolConfig,
}

/// Event emitted when a template is saved.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolTemplateSavedEvent {
    pub creator: Address,
    pub template_id: u32,
    pub name: String,
}

/// Event emitted when a pool is created from a template.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolCreatedFromTemplateEvent {
    pub creator: Address,
    pub template_id: u32,
    pub pool_id: u64,
    pub end_time: u64,
}

/// Event emitted when a template is deleted.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolTemplateDeletedEvent {
    pub creator: Address,
    pub template_id: u32,
}

impl PoolTemplateSavedEvent {
    pub fn publish(&self, env: &Env) {
        env.events().publish(
            (Symbol::new(env, "pool_template_saved"),),
            self.clone(),
        );
    }
}

impl PoolCreatedFromTemplateEvent {
    pub fn publish(&self, env: &Env) {
        env.events().publish(
            (Symbol::new(env, "pool_from_template"),),
            self.clone(),
        );
    }
}

impl PoolTemplateDeletedEvent {
    pub fn publish(&self, env: &Env) {
        env.events().publish(
            (Symbol::new(env, "pool_tpl_deleted"),),
            self.clone(),
        );
    }
}

#[contractimpl]
impl PredifiContract {
    /// Save a pool configuration as a reusable template.
    ///
    /// # Arguments
    /// * `creator`       — The address saving the template (must authenticate).
    /// * `name`          — Display name for the template (max 64 bytes, non-empty).
    /// * `token`         — Betting token address (must be whitelisted when pools are created).
    /// * `options_count` — Number of outcomes (2..=MAX_OPTIONS_COUNT).
    /// * `category`      — Market category symbol.
    /// * `config`        — Reusable `PoolConfig` (description, stake limits, etc.).
    ///
    /// # Returns
    /// `Ok(template_id)` — a creator-scoped monotonic ID for this template.
    ///
    /// # Errors
    /// * `ContractPaused`   — contract is paused.
    /// * `InvalidData`      — `name` is empty, exceeds 64 bytes, or `options_count < 2`.
    pub fn save_pool_template(
        env: Env,
        creator: Address,
        name: String,
        token: Address,
        options_count: u32,
        category: Symbol,
        config: PoolConfig,
    ) -> Result<u32, PredifiError> {
        Self::require_not_paused(&env)?;
        creator.require_auth();

        if name.is_empty() || name.len() > 64 {
            return Err(PredifiError::InvalidData);
        }
        if options_count < 2 {
            return Err(PredifiError::InvalidData);
        }

        let ctr_key = DataKey::PoolTemplateCtr(creator.clone());
        let template_id: u32 = env
            .storage()
            .persistent()
            .get(&ctr_key)
            .unwrap_or(0u32);

        let tpl = PoolTemplateData {
            name: name.clone(),
            creator: creator.clone(),
            template_id,
            token,
            options_count,
            category,
            config,
        };

        let tpl_key = DataKey::PoolTemplate(creator.clone(), template_id);
        env.storage().persistent().set(&tpl_key, &tpl);
        Self::extend_persistent(&env, &tpl_key);

        env.storage()
            .persistent()
            .set(&ctr_key, &(template_id + 1));
        Self::extend_persistent(&env, &ctr_key);

        PoolTemplateSavedEvent {
            creator,
            template_id,
            name,
        }
        .publish(&env);

        Ok(template_id)
    }

    /// Fetch a single template by creator and template ID.
    ///
    /// # Errors
    /// * `PoolNotFound` — no template exists for `(creator, template_id)`.
    pub fn get_pool_template(
        env: Env,
        creator: Address,
        template_id: u32,
    ) -> Result<PoolTemplateData, PredifiError> {
        let tpl_key = DataKey::PoolTemplate(creator, template_id);
        let tpl: PoolTemplateData = env
            .storage()
            .persistent()
            .get(&tpl_key)
            .ok_or(PredifiError::PoolNotFound)?;
        Self::extend_persistent(&env, &tpl_key);
        Ok(tpl)
    }

    /// Return all template IDs owned by `creator` (up to `limit`, starting at `offset`).
    ///
    /// # Errors
    /// * `InvalidPagination` — `offset + limit` overflows `u32`.
    pub fn get_creator_templates(
        env: Env,
        creator: Address,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<PoolTemplateData>, PredifiError> {
        offset
            .checked_add(limit)
            .ok_or(PredifiError::InvalidPagination)?;

        let ctr_key = DataKey::PoolTemplateCtr(creator.clone());
        let total: u32 = env
            .storage()
            .persistent()
            .get(&ctr_key)
            .unwrap_or(0u32);

        let mut results = Vec::new(&env);

        if offset >= total || limit == 0 {
            return Ok(results);
        }

        let end = core::cmp::min(offset.saturating_add(limit), total);

        for id in offset..end {
            let tpl_key = DataKey::PoolTemplate(creator.clone(), id);
            if let Some(tpl) = env
                .storage()
                .persistent()
                .get::<_, PoolTemplateData>(&tpl_key)
            {
                Self::extend_persistent(&env, &tpl_key);
                results.push_back(tpl);
            }
        }

        Ok(results)
    }

    /// Create a new pool from a saved template.
    ///
    /// All fields are inherited from the template. Only `end_time` must be
    /// supplied fresh (it must be a valid future timestamp as usual). The
    /// caller must be the template's owner.
    ///
    /// # Arguments
    /// * `creator`     — Must match `template.creator`; must authenticate.
    /// * `template_id` — ID of the saved template to instantiate.
    /// * `end_time`    — New future end timestamp for this pool instance.
    ///
    /// # Returns
    /// `Ok(pool_id)` on success.
    ///
    /// # Errors
    /// All errors from `create_pool`, plus:
    /// * `PoolNotFound`  — template does not exist.
    /// * `Unauthorized`  — `creator` does not own the template.
    pub fn create_pool_from_template(
        env: Env,
        creator: Address,
        template_id: u32,
        end_time: u64,
    ) -> Result<u64, PredifiError> {
        Self::require_not_paused(&env)?;
        creator.require_auth();

        let tpl_key = DataKey::PoolTemplate(creator.clone(), template_id);
        let tpl: PoolTemplateData = env
            .storage()
            .persistent()
            .get(&tpl_key)
            .ok_or(PredifiError::PoolNotFound)?;
        Self::extend_persistent(&env, &tpl_key);

        if tpl.creator != creator {
            return Err(PredifiError::Unauthorized);
        }

        let pool_id = Self::create_pool(
            env.clone(),
            creator.clone(),
            end_time,
            tpl.token,
            tpl.options_count,
            tpl.category,
            tpl.config,
        )?;

        PoolCreatedFromTemplateEvent {
            creator,
            template_id,
            pool_id,
            end_time,
        }
        .publish(&env);

        Ok(pool_id)
    }

    /// Delete a saved template. Only the owning creator may delete it.
    ///
    /// # Errors
    /// * `PoolNotFound`  — template does not exist.
    /// * `Unauthorized`  — `creator` does not own this template.
    pub fn delete_pool_template(
        env: Env,
        creator: Address,
        template_id: u32,
    ) -> Result<(), PredifiError> {
        Self::require_not_paused(&env)?;
        creator.require_auth();

        let tpl_key = DataKey::PoolTemplate(creator.clone(), template_id);
        let tpl: PoolTemplateData = env
            .storage()
            .persistent()
            .get(&tpl_key)
            .ok_or(PredifiError::PoolNotFound)?;

        if tpl.creator != creator {
            return Err(PredifiError::Unauthorized);
        }

        env.storage().persistent().remove(&tpl_key);

        PoolTemplateDeletedEvent {
            creator,
            template_id,
        }
        .publish(&env);

        Ok(())
    }
}
