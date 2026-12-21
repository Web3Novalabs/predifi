"use client";

/**
 * AdminUserManagement (Issue #2318)
 *
 * Platform-wide admin dashboard panel to search, filter, assign roles,
 * suspend/reinstate user accounts, and inspect activity audit logs.
 */

import { useMemo, useState } from "react";
import {
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
  Input,
} from "@/components/ui";
import {
  ACCOUNT_STATUSES,
  ACCOUNT_STATUS_LABELS,
  USER_ROLES,
  USER_ROLE_LABELS,
  search_users,
  suspend_user_account,
  update_user_role,
  type AccountStatus,
  type ManagedUser,
  type UserAuditLog,
  type UserManagementState,
  type UserRole,
} from "@/lib/adminUsers";

export interface AdminUserManagementProps {
  initialUsers: readonly ManagedUser[];
  initialAuditLogs?: readonly UserAuditLog[];
  adminActor?: string;
}

export function AdminUserManagement({
  initialUsers,
  initialAuditLogs = [],
  adminActor = "admin",
}: AdminUserManagementProps) {
  const [state, setState] = useState<UserManagementState>({
    users: initialUsers,
    auditLogs: initialAuditLogs,
  });
  const [query, setQuery] = useState("");
  const [roleFilter, setRoleFilter] = useState<UserRole | "all">("all");
  const [statusFilter, setStatusFilter] = useState<AccountStatus | "all">("all");
  const [suspensionReason, setSuspensionReason] = useState("Policy violation");
  const [feedback, setFeedback] = useState<string | null>(null);

  const searchResult = useMemo(
    () =>
      search_users(state.users, {
        query,
        role: roleFilter,
        status: statusFilter,
      }),
    [state.users, query, roleFilter, statusFilter],
  );

  const handleRoleChange = (userAddress: string, nextRole: UserRole) => {
    try {
      setState((prev) => update_user_role(prev, userAddress, nextRole, adminActor));
      setFeedback(`Updated role for ${userAddress} to ${USER_ROLE_LABELS[nextRole]}.`);
    } catch (err) {
      setFeedback(err instanceof Error ? err.message : "Failed to update role.");
    }
  };

  const handleToggleSuspend = (user: ManagedUser) => {
    const shouldSuspend = user.status !== "suspended";
    try {
      setState((prev) =>
        suspend_user_account(prev, user.user_address, {
          suspend: shouldSuspend,
          reason: shouldSuspend ? suspensionReason : "Account reinstated by admin",
          actor: adminActor,
        }),
      );
      setFeedback(
        shouldSuspend
          ? `Suspended account ${user.user_address}.`
          : `Reinstated account ${user.user_address}.`,
      );
    } catch (err) {
      setFeedback(err instanceof Error ? err.message : "Failed to update account status.");
    }
  };

  return (
    <div className="space-y-6">
      <Card className="bg-[#121212] border-none text-white">
        <CardHeader className="pb-3">
          <CardTitle className="text-base font-semibold text-white">
            Admin User Management
          </CardTitle>
          <CardDescription className="text-xs text-zinc-400">
            Showing {searchResult.users.length} of {searchResult.total} matching accounts
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="grid grid-cols-1 gap-3 md:grid-cols-4">
            <Input
              aria-label="Search users"
              placeholder="Search by address or email..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
            <label className="flex flex-col gap-1 text-xs text-zinc-400">
              <span>Role</span>
              <select
                aria-label="Filter by role"
                value={roleFilter}
                onChange={(e) => setRoleFilter(e.target.value as UserRole | "all")}
                className="h-10 rounded-md border border-zinc-700 bg-zinc-900 px-3 text-sm text-white"
              >
                <option value="all">All roles</option>
                {USER_ROLES.map((role) => (
                  <option key={role} value={role}>
                    {USER_ROLE_LABELS[role]}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-zinc-400">
              <span>Status</span>
              <select
                aria-label="Filter by status"
                value={statusFilter}
                onChange={(e) => setStatusFilter(e.target.value as AccountStatus | "all")}
                className="h-10 rounded-md border border-zinc-700 bg-zinc-900 px-3 text-sm text-white"
              >
                <option value="all">All statuses</option>
                {ACCOUNT_STATUSES.map((status) => (
                  <option key={status} value={status}>
                    {ACCOUNT_STATUS_LABELS[status]}
                  </option>
                ))}
              </select>
            </label>
            <Input
              aria-label="Suspension reason"
              placeholder="Suspension reason"
              value={suspensionReason}
              onChange={(e) => setSuspensionReason(e.target.value)}
            />
          </div>

          {feedback && (
            <p role="status" className="text-xs text-indigo-300">
              {feedback}
            </p>
          )}

          {searchResult.users.length === 0 ? (
            <p className="text-sm text-zinc-500">No user accounts match the current filters.</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-sm">
                <caption className="sr-only">Platform user accounts</caption>
                <thead>
                  <tr className="text-left text-xs text-zinc-500">
                    <th scope="col" className="py-2 font-normal">
                      Address
                    </th>
                    <th scope="col" className="py-2 font-normal">
                      Email
                    </th>
                    <th scope="col" className="py-2 font-normal">
                      Role
                    </th>
                    <th scope="col" className="py-2 font-normal">
                      Status
                    </th>
                    <th scope="col" className="py-2 text-right font-normal">
                      Predictions
                    </th>
                    <th scope="col" className="py-2 text-right font-normal">
                      Actions
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {searchResult.users.map((user) => (
                    <tr key={user.user_address} className="border-t border-zinc-800">
                      <th scope="row" className="py-2 text-left font-mono text-xs font-normal">
                        {user.user_address}
                      </th>
                      <td className="py-2 text-zinc-400">{user.email ?? "—"}</td>
                      <td className="py-2">
                        <select
                          aria-label={`Role for ${user.user_address}`}
                          value={user.role}
                          disabled={user.status === "deleted"}
                          onChange={(e) =>
                            handleRoleChange(user.user_address, e.target.value as UserRole)
                          }
                          className="rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-xs text-white"
                        >
                          {USER_ROLES.map((role) => (
                            <option key={role} value={role}>
                              {USER_ROLE_LABELS[role]}
                            </option>
                          ))}
                        </select>
                      </td>
                      <td className="py-2 text-xs">
                        <span>{ACCOUNT_STATUS_LABELS[user.status]}</span>
                        {user.suspended_reason && (
                          <span className="ml-2 text-zinc-400">({user.suspended_reason})</span>
                        )}
                      </td>
                      <td className="py-2 text-right text-zinc-300">{user.prediction_count}</td>
                      <td className="py-2 text-right">
                        <Button
                          size="small"
                          variant={user.status === "suspended" ? "secondary" : "destructive"}
                          disabled={user.status === "deleted"}
                          onClick={() => handleToggleSuspend(user)}
                        >
                          {user.status === "suspended" ? "Reinstate" : "Suspend"}
                        </Button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </CardContent>
      </Card>

      <Card className="bg-[#121212] border-none text-white">
        <CardHeader className="pb-3">
          <CardTitle className="text-base font-semibold text-white">Activity Audit Logs</CardTitle>
          <CardDescription className="text-xs text-zinc-400">
            {state.auditLogs.length} recorded administrative actions
          </CardDescription>
        </CardHeader>
        <CardContent>
          {state.auditLogs.length === 0 ? (
            <p className="text-sm text-zinc-500">No administrative actions recorded yet.</p>
          ) : (
            <table className="w-full text-sm">
              <caption className="sr-only">User management audit log</caption>
              <thead>
                <tr className="text-left text-xs text-zinc-500">
                  <th scope="col" className="py-1 font-normal">
                    Action
                  </th>
                  <th scope="col" className="py-1 font-normal">
                    Target User
                  </th>
                  <th scope="col" className="py-1 font-normal">
                    Actor
                  </th>
                  <th scope="col" className="py-1 text-right font-normal">
                    Timestamp
                  </th>
                </tr>
              </thead>
              <tbody>
                {state.auditLogs.map((log) => (
                  <tr key={log.id} className="border-t border-zinc-800">
                    <td className="py-2 text-xs">{log.action}</td>
                    <td className="py-2 font-mono text-xs text-zinc-300">{log.user_address}</td>
                    <td className="py-2 text-xs text-zinc-400">{log.actor}</td>
                    <td className="py-2 text-right text-xs text-zinc-400">{log.created_at}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
