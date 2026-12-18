//! # Collaborative event-planning workspace (Issue #2297)
//!
//! A shared space where several organizers edit details, assign tasks and
//! comment on a market they are preparing.
//!
//! ## Sync and conflicts
//!
//! Every workspace has a monotonically increasing `revision`. Members call
//! `sync_workspace_changes` with the revision their edit was based on:
//!
//! * Tasks and comments are append-only, so they always apply.
//! * A `SetDetails` edit based on a stale revision would silently overwrite a
//!   teammate's work, so it is parked as an [`EditConflict`] instead.
//!   The owner settles it with `resolve_edit_conflict`.

use soroban_sdk::{contractimpl, contracttype, Address, Env, String, Symbol, Vec};

use crate::{
    DataKey, ExtKey, PredifiContract, PredifiContractArgs, PredifiContractClient, PredifiError,
};

/// Maximum members per workspace (including the owner).
pub const MAX_WORKSPACE_MEMBERS: u32 = 20;
/// Maximum byte length of details / titles / comments.
pub const MAX_WORKSPACE_TEXT: u32 = 1024;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceTask {
    pub title: String,
    pub assignee: Address,
    pub created_by: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceComment {
    pub author: Address,
    pub text: String,
}

/// An edit that could not be applied because its base revision was stale.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EditConflict {
    pub id: u32,
    pub author: Address,
    pub base_revision: u32,
    pub proposed_details: String,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Workspace {
    pub id: u64,
    pub owner: Address,
    pub name: String,
    pub members: Vec<Address>,
    pub details: String,
    pub revision: u32,
    pub tasks: Vec<WorkspaceTask>,
    pub comments: Vec<WorkspaceComment>,
    pub conflicts: Vec<EditConflict>,
    pub next_conflict_id: u32,
}

/// A change submitted through `sync_workspace_changes`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkspaceChange {
    SetDetails(String),
    AssignTask(String, Address),
    AddComment(String),
}

/// Result of a sync.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SyncOutcome {
    /// Applied; carries the new revision.
    Applied(u32),
    /// Parked as a conflict; carries the conflict ID.
    Conflict(u32),
}

impl PredifiContract {
    fn load_workspace(env: &Env, id: u64) -> Result<Workspace, PredifiError> {
        env.storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::Workspace(id)))
            .ok_or(PredifiError::InvalidData)
    }

    fn store_workspace(env: &Env, ws: &Workspace) {
        let key = DataKey::Ext(ExtKey::Workspace(ws.id));
        env.storage().persistent().set(&key, ws);
        Self::extend_persistent(env, &key);
    }

    fn check_text(s: &String) -> Result<(), PredifiError> {
        if s.is_empty() || s.len() > MAX_WORKSPACE_TEXT {
            return Err(PredifiError::InvalidData);
        }
        Ok(())
    }
}

#[contractimpl]
impl PredifiContract {
    /// Create a workspace. The owner is always a member; duplicates are ignored.
    pub fn create_workspace(
        env: Env,
        owner: Address,
        name: String,
        members: Vec<Address>,
    ) -> Result<u64, PredifiError> {
        Self::require_not_paused(&env)?;
        owner.require_auth();
        if name.is_empty() || name.len() > 64 {
            return Err(PredifiError::InvalidData);
        }

        let mut all: Vec<Address> = Vec::new(&env);
        all.push_back(owner.clone());
        for m in members.iter() {
            if !all.contains(&m) {
                all.push_back(m);
            }
        }
        if all.len() > MAX_WORKSPACE_MEMBERS {
            return Err(PredifiError::InvalidData);
        }

        let id: u64 = env
            .storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::WorkspaceCtr))
            .unwrap_or(0);
        env.storage()
            .persistent()
            .set(&DataKey::Ext(ExtKey::WorkspaceCtr), &(id + 1));
        Self::extend_persistent(&env, &DataKey::Ext(ExtKey::WorkspaceCtr));

        let ws = Workspace {
            id,
            owner: owner.clone(),
            name,
            members: all,
            details: String::from_str(&env, ""),
            revision: 0,
            tasks: Vec::new(&env),
            comments: Vec::new(&env),
            conflicts: Vec::new(&env),
            next_conflict_id: 0,
        };
        Self::store_workspace(&env, &ws);
        env.events()
            .publish((Symbol::new(&env, "workspace_created"), id), owner);
        Ok(id)
    }

    /// Fetch a workspace.
    pub fn get_workspace(env: Env, workspace_id: u64) -> Result<Workspace, PredifiError> {
        Self::load_workspace(&env, workspace_id)
    }

    /// Apply a member's change, or park it as a conflict if it is a stale
    /// `SetDetails` edit. `base_revision` is the revision the member last saw.
    pub fn sync_workspace_changes(
        env: Env,
        member: Address,
        workspace_id: u64,
        base_revision: u32,
        change: WorkspaceChange,
    ) -> Result<SyncOutcome, PredifiError> {
        Self::require_not_paused(&env)?;
        member.require_auth();
        let mut ws = Self::load_workspace(&env, workspace_id)?;
        if !ws.members.contains(&member) {
            return Err(PredifiError::Unauthorized);
        }

        let outcome = match change {
            WorkspaceChange::SetDetails(text) => {
                Self::check_text(&text)?;
                if base_revision != ws.revision {
                    let id = ws.next_conflict_id;
                    ws.next_conflict_id += 1;
                    ws.conflicts.push_back(EditConflict {
                        id,
                        author: member.clone(),
                        base_revision,
                        proposed_details: text,
                    });
                    Self::store_workspace(&env, &ws);
                    env.events().publish(
                        (Symbol::new(&env, "workspace_conflict"), workspace_id),
                        (member, id),
                    );
                    return Ok(SyncOutcome::Conflict(id));
                }
                ws.details = text;
                ws.revision += 1;
                SyncOutcome::Applied(ws.revision)
            }
            WorkspaceChange::AssignTask(title, assignee) => {
                Self::check_text(&title)?;
                if !ws.members.contains(&assignee) {
                    return Err(PredifiError::Unauthorized);
                }
                ws.tasks.push_back(WorkspaceTask {
                    title,
                    assignee,
                    created_by: member.clone(),
                });
                ws.revision += 1;
                SyncOutcome::Applied(ws.revision)
            }
            WorkspaceChange::AddComment(text) => {
                Self::check_text(&text)?;
                ws.comments.push_back(WorkspaceComment {
                    author: member.clone(),
                    text,
                });
                ws.revision += 1;
                SyncOutcome::Applied(ws.revision)
            }
        };

        Self::store_workspace(&env, &ws);
        env.events().publish(
            (Symbol::new(&env, "workspace_synced"), workspace_id),
            (member, ws.revision),
        );
        Ok(outcome)
    }

    /// Settle a parked edit (owner only). `accept == true` overwrites the
    /// details with the proposed text; either way the conflict is removed.
    pub fn resolve_edit_conflict(
        env: Env,
        owner: Address,
        workspace_id: u64,
        conflict_id: u32,
        accept: bool,
    ) -> Result<u32, PredifiError> {
        Self::require_not_paused(&env)?;
        owner.require_auth();
        let mut ws = Self::load_workspace(&env, workspace_id)?;
        if ws.owner != owner {
            return Err(PredifiError::Unauthorized);
        }

        let idx = ws
            .conflicts
            .iter()
            .position(|c| c.id == conflict_id)
            .ok_or(PredifiError::InvalidData)? as u32;
        let conflict = ws.conflicts.get(idx).ok_or(PredifiError::InvalidData)?;
        ws.conflicts.remove(idx);

        if accept {
            ws.details = conflict.proposed_details;
            ws.revision += 1;
        }
        Self::store_workspace(&env, &ws);
        env.events().publish(
            (Symbol::new(&env, "conflict_resolved"), workspace_id),
            (conflict_id, accept),
        );
        Ok(ws.revision)
    }
}
