/**
 * Platform-wide admin user management helpers (Issue #2318).
 *
 * Pure, dependency-free state operations for searching, filtering, assigning
 * roles, suspending/reinstating accounts, and recording immutable activity
 * audit logs in the admin dashboard.
 */

export type UserRole = "user" | "moderator" | "operator" | "admin";

export const USER_ROLES: readonly UserRole[] = ["user", "moderator", "operator", "admin"];

export const USER_ROLE_LABELS: Record<UserRole, string> = {
  user: "User",
  moderator: "Moderator",
  operator: "Operator",
  admin: "Admin",
};

export type AccountStatus = "active" | "suspended" | "deleted";

export const ACCOUNT_STATUSES: readonly AccountStatus[] = ["active", "suspended", "deleted"];

export const ACCOUNT_STATUS_LABELS: Record<AccountStatus, string> = {
  active: "Active",
  suspended: "Suspended",
  deleted: "Deleted",
};

export interface ManagedUser {
  user_address: string;
  email?: string | null;
  role: UserRole;
  status: AccountStatus;
  suspended_reason?: string | null;
  suspended_at?: string | null;
  suspended_until?: string | null;
  prediction_count: number;
  created_at: string;
  updated_at: string;
}

export type AuditAction = "role_updated" | "account_suspended" | "account_reinstated";

export interface UserAuditLog {
  id: string;
  user_address: string;
  actor: string;
  action: AuditAction;
  details: Record<string, unknown>;
  created_at: string;
}

export interface UserSearchFilter {
  query?: string;
  role?: UserRole | "all";
  status?: AccountStatus | "all";
  limit?: number;
  offset?: number;
}

export interface UserSearchResult {
  users: ManagedUser[];
  total: number;
  limit: number;
  offset: number;
}

export interface UserManagementState {
  users: readonly ManagedUser[];
  auditLogs: readonly UserAuditLog[];
}

export interface SuspendAccountOptions {
  suspend: boolean;
  reason: string;
  actor: string;
  suspendedUntil?: string | null;
  now?: string;
}

const DEFAULT_LIMIT = 25;
const MAX_LIMIT = 100;

/**
 * Search and filter platform users by address/email substring, role, and
 * account status, returning a deterministically ordered paginated slice.
 */
export function search_users(
  users: readonly ManagedUser[],
  filter: UserSearchFilter = {},
): UserSearchResult {
  const q = (filter.query ?? "").trim().toLowerCase();
  const limit = Math.min(Math.max(Math.trunc(filter.limit ?? DEFAULT_LIMIT), 1), MAX_LIMIT);
  const offset = Math.max(Math.trunc(filter.offset ?? 0), 0);

  const filtered = users.filter((u) => {
    if (filter.role && filter.role !== "all" && u.role !== filter.role) {
      return false;
    }
    if (filter.status && filter.status !== "all" && u.status !== filter.status) {
      return false;
    }
    if (q.length > 0) {
      const addrMatch = u.user_address.toLowerCase().includes(q);
      const emailMatch = (u.email ?? "").toLowerCase().includes(q);
      if (!addrMatch && !emailMatch) {
        return false;
      }
    }
    return true;
  });

  const sorted = [...filtered].sort(
    (a, b) =>
      b.updated_at.localeCompare(a.updated_at) || a.user_address.localeCompare(b.user_address),
  );

  return {
    users: sorted.slice(offset, offset + limit),
    total: sorted.length,
    limit,
    offset,
  };
}

/**
 * Immutably update a user's role and append an activity audit log record.
 */
export function update_user_role(
  state: UserManagementState,
  userAddress: string,
  newRole: UserRole,
  actor: string,
  reason = "",
  now = new Date().toISOString(),
): UserManagementState {
  if (!USER_ROLES.includes(newRole)) {
    throw new Error(`Invalid user role: ${String(newRole)}`);
  }
  const cleanActor = actor.trim();
  if (!cleanActor) {
    throw new Error("Admin actor is required");
  }

  const target = state.users.find((u) => u.user_address === userAddress);
  if (!target) {
    throw new Error(`User not found: ${userAddress}`);
  }
  if (target.status === "deleted") {
    throw new Error("Cannot update role of a deleted user account");
  }

  const previousRole = target.role;
  const updatedUsers = state.users.map((u) =>
    u.user_address === userAddress
      ? {
          ...u,
          role: newRole,
          updated_at: now,
        }
      : u,
  );

  const logEntry: UserAuditLog = {
    id: `audit-${state.auditLogs.length + 1}`,
    user_address: userAddress,
    actor: cleanActor,
    action: "role_updated",
    details: {
      previous_role: previousRole,
      new_role: newRole,
      reason: reason.trim() || null,
    },
    created_at: now,
  };

  return {
    users: updatedUsers,
    auditLogs: [logEntry, ...state.auditLogs],
  };
}

/**
 * Immutably suspend or reinstate a user account and record an audit log entry.
 */
export function suspend_user_account(
  state: UserManagementState,
  userAddress: string,
  options: SuspendAccountOptions,
): UserManagementState {
  const cleanActor = options.actor.trim();
  if (!cleanActor) {
    throw new Error("Admin actor is required");
  }
  const cleanReason = options.reason.trim();
  if (options.suspend && !cleanReason) {
    throw new Error("A suspension reason is required");
  }

  const target = state.users.find((u) => u.user_address === userAddress);
  if (!target) {
    throw new Error(`User not found: ${userAddress}`);
  }
  if (target.status === "deleted") {
    throw new Error("Cannot modify suspension state of a deleted user account");
  }

  const now = options.now ?? new Date().toISOString();
  const updatedUsers = state.users.map((u) => {
    if (u.user_address !== userAddress) {
      return u;
    }
    if (options.suspend) {
      return {
        ...u,
        status: "suspended" as AccountStatus,
        suspended_reason: cleanReason,
        suspended_at: now,
        suspended_until: options.suspendedUntil ?? null,
        updated_at: now,
      };
    }
    return {
      ...u,
      status: "active" as AccountStatus,
      suspended_reason: null,
      suspended_at: null,
      suspended_until: null,
      updated_at: now,
    };
  });

  const logEntry: UserAuditLog = {
    id: `audit-${state.auditLogs.length + 1}`,
    user_address: userAddress,
    actor: cleanActor,
    action: options.suspend ? "account_suspended" : "account_reinstated",
    details: {
      suspended: options.suspend,
      reason: cleanReason || null,
      suspended_until: options.suspendedUntil ?? null,
    },
    created_at: now,
  };

  return {
    users: updatedUsers,
    auditLogs: [logEntry, ...state.auditLogs],
  };
}
