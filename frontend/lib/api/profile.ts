/**
 * User profile API client & domain helpers.
 *
 * Thin, typed wrapper around `GET /api/v1/users/:address/profile` — the
 * aggregated payload behind the profile page (prediction history, win/loss
 * ratio, total earnings, active positions, and claim status across all pools).
 */

import { API_BASE_URL, ApiError } from "@/lib/api/pools";

export interface ProfileStats {
  total_predictions: number;
  wins: number;
  losses: number;
  pending: number;
  /** Win rate as a percentage (0-100) of settled predictions. */
  win_rate: number;
  /** Win-to-loss ratio (`wins / losses`), or `null` when losses === 0. */
  win_loss_ratio?: number | null;
  total_staked: number;
  total_earnings: number;
  active_positions: number;
  claimable_count?: number;
  claimable_amount?: number;
}

export interface ClaimStatus {
  prediction_id: number;
  pool_id: number;
  pool_name: string;
  pool_category?: string;
  pool_token?: string;
  pool_total_stake?: number;
  pool_end_time?: string;
  outcome: number;
  amount: number;
  pool_state: string;
  pool_result: string | null;
  is_winner: boolean | null;
  claimed: boolean;
  claimed_amount: number;
  claimed_at?: string | null;
  claim_window_expires_at: string | null;
  claim_expired: boolean;
  created_at?: string;
}

export interface PerformancePoint {
  day: string;
  staked: number;
  earnings: number;
  predictions: number;
  wins?: number;
  losses?: number;
}

export interface UserProfile {
  address: string;
  stats: ProfileStats;
  claims: ClaimStatus[];
  performance: PerformancePoint[];
}

export type PredictionStatus = "Active" | "Won" | "Lost" | "Pending";
export type ClaimState = "claimable" | "claimed" | "expired" | "pending" | "not_won";

export interface PoolClaimSummary {
  pool_id: number;
  pool_name: string;
  pool_category?: string;
  pool_token?: string;
  pool_state: string;
  pool_result: string | null;
  pool_end_time?: string;
  pool_total_stake?: number;
  prediction_count: number;
  outcomes: number[];
  total_staked: number;
  claimed_amount: number;
  claim_state: ClaimState;
  claim_window_expires_at: string | null;
  claimed_at: string | null;
  latest_created_at: string | null;
}

/** Type guard to validate ProfileStats shape. */
function isProfileStats(obj: unknown): obj is ProfileStats {
  if (!obj || typeof obj !== "object") return false;
  const stats = obj as Record<string, unknown>;
  return (
    typeof stats.total_predictions === "number" &&
    typeof stats.wins === "number" &&
    typeof stats.losses === "number" &&
    typeof stats.pending === "number" &&
    typeof stats.win_rate === "number" &&
    typeof stats.total_staked === "number" &&
    typeof stats.total_earnings === "number" &&
    typeof stats.active_positions === "number" &&
    (stats.win_loss_ratio === undefined ||
      stats.win_loss_ratio === null ||
      typeof stats.win_loss_ratio === "number") &&
    (stats.claimable_count === undefined || typeof stats.claimable_count === "number") &&
    (stats.claimable_amount === undefined || typeof stats.claimable_amount === "number")
  );
}

/** Type guard to validate ClaimStatus shape. */
function isClaimStatus(obj: unknown): obj is ClaimStatus {
  if (!obj || typeof obj !== "object") return false;
  const claim = obj as Record<string, unknown>;
  return (
    typeof claim.prediction_id === "number" &&
    typeof claim.pool_id === "number" &&
    typeof claim.pool_name === "string" &&
    typeof claim.outcome === "number" &&
    typeof claim.amount === "number" &&
    typeof claim.pool_state === "string" &&
    (claim.pool_result === null || typeof claim.pool_result === "string") &&
    (claim.is_winner === null || typeof claim.is_winner === "boolean") &&
    typeof claim.claimed === "boolean" &&
    typeof claim.claimed_amount === "number" &&
    (claim.claim_window_expires_at === null || typeof claim.claim_window_expires_at === "string") &&
    typeof claim.claim_expired === "boolean" &&
    (claim.pool_category === undefined || typeof claim.pool_category === "string") &&
    (claim.pool_token === undefined || typeof claim.pool_token === "string") &&
    (claim.pool_total_stake === undefined || typeof claim.pool_total_stake === "number") &&
    (claim.pool_end_time === undefined || typeof claim.pool_end_time === "string") &&
    (claim.claimed_at === undefined || claim.claimed_at === null || typeof claim.claimed_at === "string") &&
    (claim.created_at === undefined || typeof claim.created_at === "string")
  );
}

/** Type guard to validate PerformancePoint shape. */
function isPerformancePoint(obj: unknown): obj is PerformancePoint {
  if (!obj || typeof obj !== "object") return false;
  const point = obj as Record<string, unknown>;
  return (
    typeof point.day === "string" &&
    typeof point.staked === "number" &&
    typeof point.earnings === "number" &&
    typeof point.predictions === "number" &&
    (point.wins === undefined || typeof point.wins === "number") &&
    (point.losses === undefined || typeof point.losses === "number")
  );
}

/** Type guard to validate UserProfile shape. */
function isUserProfile(obj: unknown): obj is UserProfile {
  if (!obj || typeof obj !== "object") return false;
  const profile = obj as Record<string, unknown>;
  return (
    typeof profile.address === "string" &&
    isProfileStats(profile.stats) &&
    Array.isArray(profile.claims) &&
    profile.claims.every(isClaimStatus) &&
    Array.isArray(profile.performance) &&
    profile.performance.every(isPerformancePoint)
  );
}

export function profileUrl(address: string): string {
  return `${API_BASE_URL}/api/v1/users/${encodeURIComponent(address)}/profile`;
}

export async function fetchProfile(url: string): Promise<UserProfile> {
  const res = await fetch(url, { headers: { Accept: "application/json" } });

  if (!res.ok) {
    throw new ApiError(`Failed to load profile (HTTP ${res.status})`, res.status);
  }

  const body = await res.json();

  // Handle both wrapped and unwrapped responses
  const profile =
    body && typeof body === "object" && "data" in body && body.data ? body.data : body;

  // Validate response shape at boundary
  if (!isUserProfile(profile)) {
    throw new ApiError("Invalid profile response shape", 500);
  }

  return profile;
}

/** Derives a display prediction status from a claim row. */
export function getPredictionStatus(claim: ClaimStatus): PredictionStatus {
  if (claim.pool_state === "active") return "Active";
  if (claim.pool_state !== "settled" || claim.is_winner === null) return "Pending";
  return claim.is_winner ? "Won" : "Lost";
}

/** Derives normalized claim lifecycle state for a prediction. */
export function getClaimState(claim: ClaimStatus): ClaimState {
  if (claim.pool_state !== "settled" || claim.is_winner === null) return "pending";
  if (claim.is_winner === false) return "not_won";
  if (claim.claimed) return "claimed";
  if (claim.claim_expired) return "expired";
  return "claimable";
}

/** Computes a user's formatted win/loss ratio from aggregate stats. */
export function getWinLossRatio(stats: ProfileStats): {
  ratio: number | null;
  label: string;
} {
  if (stats.wins === 0 && stats.losses === 0) {
    return { ratio: null, label: "—" };
  }
  if (stats.losses === 0) {
    return { ratio: null, label: `${stats.wins}:0` };
  }
  const ratio = stats.win_loss_ratio ?? stats.wins / stats.losses;
  return { ratio, label: `${ratio.toFixed(2)}x` };
}

const CLAIM_PRIORITY: Record<ClaimState, number> = {
  claimable: 4,
  claimed: 3,
  pending: 2,
  expired: 1,
  not_won: 0,
};

/**
 * Aggregates per-prediction claim rows into one summary row per pool,
 * reflecting the contract model where claims happen once per `(user, pool)`.
 */
export function summarizeClaimsByPool(claims: ClaimStatus[]): PoolClaimSummary[] {
  const byPool = new Map<number, PoolClaimSummary>();

  for (const claim of claims) {
    const state = getClaimState(claim);
    const existing = byPool.get(claim.pool_id);

    if (!existing) {
      byPool.set(claim.pool_id, {
        pool_id: claim.pool_id,
        pool_name: claim.pool_name,
        pool_category: claim.pool_category,
        pool_token: claim.pool_token,
        pool_state: claim.pool_state,
        pool_result: claim.pool_result,
        pool_end_time: claim.pool_end_time,
        pool_total_stake: claim.pool_total_stake,
        prediction_count: 1,
        outcomes: [claim.outcome],
        total_staked: claim.amount,
        claimed_amount: claim.claimed_amount,
        claim_state: state,
        claim_window_expires_at: claim.claim_window_expires_at,
        claimed_at: claim.claimed_at ?? null,
        latest_created_at: claim.created_at ?? null,
      });
      continue;
    }

    existing.prediction_count += 1;
    if (!existing.outcomes.includes(claim.outcome)) {
      existing.outcomes.push(claim.outcome);
    }
    existing.total_staked += claim.amount;
    existing.claimed_amount += claim.claimed_amount;

    if (CLAIM_PRIORITY[state] > CLAIM_PRIORITY[existing.claim_state]) {
      existing.claim_state = state;
    }
    if (!existing.claimed_at && claim.claimed_at) {
      existing.claimed_at = claim.claimed_at;
    }
    if (!existing.claim_window_expires_at && claim.claim_window_expires_at) {
      existing.claim_window_expires_at = claim.claim_window_expires_at;
    }
    if (
      claim.created_at &&
      (!existing.latest_created_at || claim.created_at > existing.latest_created_at)
    ) {
      existing.latest_created_at = claim.created_at;
    }
  }

  return Array.from(byPool.values());
}
