# Dependency Audit (Issue #2242)

This document records the dependency audit for PrediFi's Rust (Cargo) and JavaScript (pnpm/npm) packages.

## Scope

- **Frontend (pnpm/Next.js):** `frontend/package.json` + `frontend/pnpm-lock.yaml`
- **Backend (Cargo workspace):** `backend/Cargo.toml` + `backend/Cargo.lock`
- **Contracts (Cargo):** `contract/Cargo.toml` (dependabot-covered)
- **CI/automation:** `.github/dependabot.yml`, frontend/backend CI workflows

For the detailed frontend package-by-package history, see [`frontend/DEPENDENCY_AUDIT.md`](../frontend/DEPENDENCY_AUDIT.md).

## Audit Commands

### JavaScript (frontend)

```bash
cd frontend
pnpm audit --audit-level=high
```

**Result (2026-03):** `pnpm audit` reports transitive vulnerabilities (including high/critical advisories in the dependency tree). The frontend CI already enforces `pnpm audit --audit-level=high` in `.github/workflows/frontend-ci.yml`, so vulnerable upgrades are caught on pull requests.

**Action:** keep the CI audit gate enabled; resolve advisories by upgrading the affected direct dependency or its locked transitive version, then re-run `pnpm audit`.

### Rust (backend)

```bash
cd backend
cargo audit
```

**Result (2026-03 local check):** `cargo-audit` is not installed in this execution environment (`cargo audit` subcommand unavailable), so a local audit could not be completed here.

**CI coverage:** backend CI installs and runs `cargo-audit` (`cargo install cargo-audit --locked --quiet && cargo audit`) in `.github/workflows/backend.yml`.

**Action:** run `cargo audit` in CI/on a Rust dev machine before release; patch or pin vulnerable crates and record any required exception with rationale.

## Outdated/Update Policy

- Use Dependabot weekly updates for `/backend` (cargo), `/contract` (cargo), `/frontend` (npm/pnpm lockfile), and GitHub Actions.
- Apply security patches promptly; prefer minimal version bumps for framework-critical packages.
- Remove unused packages only after confirming there are no runtime/build/import references.
- Re-run `pnpm audit`, frontend tests/typecheck, and backend `cargo test`/`cargo audit` after dependency changes.

## Pinned Versions / Rationale

| Ecosystem | Package | Pin | Rationale |
|---|---|---|---|
| Frontend | `next` | `15.1.9` (exact) | Security pin for CVE-2025-66478 / CVE-2025-49826; avoid accidental resolution to vulnerable 15.x releases. |
| Frontend | `eslint-config-next` | `15.1.9` (exact) | Must match the pinned Next.js version. |
| Backend | `sqlx` | `0.8` (features pinned, no default features) | Keeps runtime/driver surface explicit (`runtime-tokio-rustls`, `postgres`, migrations). |
| Backend | `reqwest` | `0.12` (`rustls-tls`, no default features) | Avoids native-tls/OpenSSL drift; keeps TLS backend consistent. |
| Backend | `jsonwebtoken` | `9` | Stable JWT API used by auth; upgrade requires compatibility review. |
| Backend | `redis` | `0.25` | Matches tokio connection-manager usage in current cache layer. |

## Notes

- No unused frontend dependencies were removed in this pass because the apparent candidate (`react-is`) is required by the locked `recharts` dependency graph.
- Backend dependency updates should be validated against `cargo test --workspace`, `cargo clippy -- -D warnings`, and migration/OpenAPI checks in CI.
