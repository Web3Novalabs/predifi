import { fireEvent, render, screen } from "@testing-library/react";
import { AdminUserManagement } from "@/components/dashboard/AdminUserManagement";
import type { ManagedUser } from "@/lib/adminUsers";

const users: ManagedUser[] = [
  {
    user_address: "GALICE11111111111111111111111111111111111111111111111111",
    email: "alice@example.com",
    role: "user",
    status: "active",
    prediction_count: 8,
    created_at: "2026-01-01T00:00:00Z",
    updated_at: "2026-01-10T00:00:00Z",
  },
  {
    user_address: "GBOB2222222222222222222222222222222222222222222222222222",
    email: "bob@example.com",
    role: "admin",
    status: "active",
    prediction_count: 2,
    created_at: "2026-01-02T00:00:00Z",
    updated_at: "2026-01-11T00:00:00Z",
  },
];

describe("AdminUserManagement", () => {
  it("filters accounts by search query and role", () => {
    render(<AdminUserManagement initialUsers={users} adminActor="ops-admin" />);
    expect(screen.getByText(/Showing 2 of 2 matching accounts/)).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Search users"), {
      target: { value: "alice@example" },
    });
    expect(screen.getByText(/Showing 1 of 1 matching accounts/)).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Search users"), { target: { value: "" } });
    fireEvent.change(screen.getByLabelText("Filter by role"), { target: { value: "admin" } });
    expect(screen.getByText(/Showing 1 of 1 matching accounts/)).toBeInTheDocument();
  });

  it("assigns a role and records the change in the audit log", () => {
    render(<AdminUserManagement initialUsers={users} adminActor="ops-admin" />);
    fireEvent.change(screen.getByLabelText(`Role for ${users[0].user_address}`), {
      target: { value: "operator" },
    });
    expect(screen.getByRole("status")).toHaveTextContent("Operator");
    expect(screen.getByText("role_updated")).toBeInTheDocument();
  });

  it("suspends and reinstates an account", () => {
    render(<AdminUserManagement initialUsers={users} adminActor="ops-admin" />);
    const suspendButtons = screen.getAllByRole("button", { name: "Suspend" });
    fireEvent.click(suspendButtons[0]);
    expect(screen.getByText("account_suspended")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Reinstate" }));
    expect(screen.getByText("account_reinstated")).toBeInTheDocument();
  });
});
