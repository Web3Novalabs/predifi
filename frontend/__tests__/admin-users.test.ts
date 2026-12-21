import {
  search_users,
  suspend_user_account,
  update_user_role,
  type ManagedUser,
  type UserManagementState,
} from "@/lib/adminUsers";

const sampleUsers: ManagedUser[] = [
  {
    user_address: "GALICE11111111111111111111111111111111111111111111111111",
    email: "alice@example.com",
    role: "user",
    status: "active",
    prediction_count: 14,
    created_at: "2026-01-01T00:00:00Z",
    updated_at: "2026-01-10T00:00:00Z",
  },
  {
    user_address: "GBOB2222222222222222222222222222222222222222222222222222",
    email: "bob@example.com",
    role: "operator",
    status: "suspended",
    suspended_reason: "Rate limit abuse",
    suspended_at: "2026-01-12T00:00:00Z",
    prediction_count: 3,
    created_at: "2026-01-02T00:00:00Z",
    updated_at: "2026-01-12T00:00:00Z",
  },
  {
    user_address: "GCHARLIE333333333333333333333333333333333333333333333333",
    email: null,
    role: "user",
    status: "deleted",
    prediction_count: 0,
    created_at: "2026-01-03T00:00:00Z",
    updated_at: "2026-01-05T00:00:00Z",
  },
];

describe("adminUsers helpers", () => {
  it("searches and filters users by query, role, and status", () => {
    const byQuery = search_users(sampleUsers, { query: "alice@example" });
    expect(byQuery.total).toBe(1);
    expect(byQuery.users[0].user_address).toBe(sampleUsers[0].user_address);

    const byRole = search_users(sampleUsers, { role: "operator" });
    expect(byRole.total).toBe(1);
    expect(byRole.users[0].role).toBe("operator");

    const byStatus = search_users(sampleUsers, { status: "active" });
    expect(byStatus.total).toBe(1);
    expect(byStatus.users[0].status).toBe("active");
  });

  it("updates user role and records an audit log", () => {
    const initial: UserManagementState = { users: sampleUsers, auditLogs: [] };
    const next = update_user_role(
      initial,
      sampleUsers[0].user_address,
      "moderator",
      "admin-1",
      "Promoted to community mod",
      "2026-02-01T12:00:00Z",
    );

    const updated = next.users.find((u) => u.user_address === sampleUsers[0].user_address);
    expect(updated?.role).toBe("moderator");
    expect(next.auditLogs).toHaveLength(1);
    expect(next.auditLogs[0]).toMatchObject({
      action: "role_updated",
      actor: "admin-1",
      user_address: sampleUsers[0].user_address,
      details: {
        previous_role: "user",
        new_role: "moderator",
        reason: "Promoted to community mod",
      },
    });
  });

  it("suspends and reinstates accounts with audit entries and rejects empty reasons", () => {
    const initial: UserManagementState = { users: sampleUsers, auditLogs: [] };

    expect(() =>
      suspend_user_account(initial, sampleUsers[0].user_address, {
        suspend: true,
        reason: "   ",
        actor: "admin-1",
      }),
    ).toThrow("A suspension reason is required");

    const suspended = suspend_user_account(initial, sampleUsers[0].user_address, {
      suspend: true,
      reason: "Wash trading",
      actor: "admin-1",
      now: "2026-02-02T00:00:00Z",
    });
    const aliceSuspended = suspended.users.find(
      (u) => u.user_address === sampleUsers[0].user_address,
    );
    expect(aliceSuspended?.status).toBe("suspended");
    expect(aliceSuspended?.suspended_reason).toBe("Wash trading");
    expect(suspended.auditLogs[0].action).toBe("account_suspended");

    const reinstated = suspend_user_account(suspended, sampleUsers[0].user_address, {
      suspend: false,
      reason: "Appeal accepted",
      actor: "admin-2",
      now: "2026-02-03T00:00:00Z",
    });
    const aliceActive = reinstated.users.find(
      (u) => u.user_address === sampleUsers[0].user_address,
    );
    expect(aliceActive?.status).toBe("active");
    expect(aliceActive?.suspended_reason).toBeNull();
    expect(reinstated.auditLogs[0].action).toBe("account_reinstated");
  });

  it("prevents modifying deleted accounts", () => {
    const initial: UserManagementState = { users: sampleUsers, auditLogs: [] };
    expect(() =>
      update_user_role(initial, sampleUsers[2].user_address, "admin", "admin-1"),
    ).toThrow("deleted");
    expect(() =>
      suspend_user_account(initial, sampleUsers[2].user_address, {
        suspend: true,
        reason: "test",
        actor: "admin-1",
      }),
    ).toThrow("deleted");
  });
});
