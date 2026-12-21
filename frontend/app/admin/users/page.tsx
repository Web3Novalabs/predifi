import { AdminUserManagement } from "@/components/dashboard/AdminUserManagement";
import type { ManagedUser } from "@/lib/adminUsers";

const INITIAL_USERS: ManagedUser[] = [];

export default function AdminUsersPage() {
  return (
    <main className="mx-auto max-w-6xl px-4 py-8">
      <AdminUserManagement initialUsers={INITIAL_USERS} />
    </main>
  );
}
