"use client";

import Link from "next/link";
import { useMemo, useState } from "react";
import { ArrowUpRight, CheckCircle2, Clock, Gift, XCircle } from "lucide-react";
import { formatUtcDateTime } from "@/lib/date";
import { formatChartValue } from "@/lib/stakeFilters";
import { cn } from "@/lib/utils";
import { Skeleton } from "@/components/ui";
import {
  summarizeClaimsByPool,
  type ClaimState,
  type ClaimStatus,
  type PoolClaimSummary,
} from "@/lib/api/profile";

type ClaimFilter = "all" | ClaimState;

const FILTER_OPTIONS: { value: ClaimFilter; label: string }[] = [
  { value: "all", label: "All Pools" },
  { value: "claimable", label: "Claimable" },
  { value: "claimed", label: "Claimed" },
  { value: "pending", label: "Pending" },
  { value: "expired", label: "Expired" },
  { value: "not_won", label: "Not Won" },
];

const CLAIM_BADGE: Record<
  ClaimState,
  { label: string; className: string }
> = {
  claimable: {
    label: "Claimable",
    className: "bg-amber-500/20 text-amber-300 border border-amber-500/30",
  },
  claimed: {
    label: "Claimed",
    className: "bg-emerald-500/20 text-emerald-400 border border-emerald-500/30",
  },
  pending: {
    label: "Pending",
    className: "bg-blue-500/15 text-blue-300 border border-blue-500/20",
  },
  expired: {
    label: "Expired",
    className: "bg-red-500/20 text-red-400 border border-red-500/30",
  },
  not_won: {
    label: "Not Won",
    className: "bg-zinc-800 text-zinc-400 border border-zinc-700/60",
  },
};

function PoolClaimMeta({ summary }: { summary: PoolClaimSummary }) {
  switch (summary.claim_state) {
    case "claimable":
      return (
        <span className="inline-flex items-center gap-1 text-xs text-amber-300">
          <Clock className="h-3.5 w-3.5" aria-hidden="true" />
          {summary.claim_window_expires_at
            ? `Claim by ${formatUtcDateTime(summary.claim_window_expires_at)}`
            : "Ready to claim"}
        </span>
      );
    case "claimed":
      return (
        <span className="inline-flex items-center gap-1 text-xs text-emerald-400 font-mono">
          <CheckCircle2 className="h-3.5 w-3.5" aria-hidden="true" />
          Paid {formatChartValue(summary.claimed_amount)}
          {summary.claimed_at ? ` · ${formatUtcDateTime(summary.claimed_at)}` : ""}
        </span>
      );
    case "expired":
      return (
        <span className="inline-flex items-center gap-1 text-xs text-red-400">
          <XCircle className="h-3.5 w-3.5" aria-hidden="true" />
          {summary.claim_window_expires_at
            ? `Expired ${formatUtcDateTime(summary.claim_window_expires_at)}`
            : "Claim window closed"}
        </span>
      );
    case "pending":
      return (
        <span className="text-xs text-zinc-400">
          Pool {summary.pool_state} — awaiting settlement
        </span>
      );
    case "not_won":
      return (
        <span className="text-xs text-zinc-500">
          {summary.pool_result !== null
            ? `Winning outcome: ${summary.pool_result}`
            : "Settled"}
        </span>
      );
  }
}

export interface ClaimStatusSectionProps {
  claims: ClaimStatus[];
  isLoading: boolean;
}

/**
 * Pool-level claim status overview across every pool the user participated in.
 */
export function ClaimStatusSection({ claims, isLoading }: ClaimStatusSectionProps) {
  const [filter, setFilter] = useState<ClaimFilter>("all");

  const summaries = useMemo(() => summarizeClaimsByPool(claims), [claims]);

  const counts = useMemo(() => {
    const map: Record<ClaimFilter, number> = {
      all: summaries.length,
      claimable: 0,
      claimed: 0,
      pending: 0,
      expired: 0,
      not_won: 0,
    };
    for (const s of summaries) {
      map[s.claim_state] += 1;
    }
    return map;
  }, [summaries]);

  const visible = useMemo(() => {
    if (filter === "all") return summaries;
    return summaries.filter((s) => s.claim_state === filter);
  }, [summaries, filter]);

  return (
    <section aria-labelledby="claim-status-heading" className="space-y-4">
      <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <Gift className="h-4 w-4 text-amber-400" aria-hidden="true" />
          <h2 id="claim-status-heading" className="text-base font-semibold text-white">
            Claim Status Across Pools
          </h2>
          <span className="rounded-full bg-zinc-800 px-2.5 py-0.5 text-xs font-mono text-zinc-300">
            {summaries.length}
          </span>
        </div>

        {/* Filter pills */}
        <div
          role="group"
          aria-label="Filter pools by claim status"
          className="flex flex-wrap items-center gap-1.5"
        >
          {FILTER_OPTIONS.map((opt) => {
            const count = counts[opt.value];
            if (opt.value !== "all" && count === 0) return null;
            return (
              <button
                key={opt.value}
                type="button"
                onClick={() => setFilter(opt.value)}
                aria-pressed={filter === opt.value}
                className={cn(
                  "rounded-full px-3 py-1 text-xs font-medium transition-colors",
                  filter === opt.value
                    ? "bg-[#37B7C3] text-black font-semibold"
                    : "border border-zinc-800 bg-zinc-900/70 text-zinc-400 hover:text-white",
                )}
              >
                {opt.label} ({count})
              </button>
            );
          })}
        </div>
      </div>

      {isLoading ? (
        <div className="space-y-2">
          {Array.from({ length: 3 }).map((_, i) => (
            <Skeleton key={i} className="h-16 w-full rounded-xl" />
          ))}
        </div>
      ) : visible.length === 0 ? (
        <div className="rounded-xl border border-zinc-800 bg-[#121212] py-8 text-center text-sm text-zinc-500">
          No pools match this claim status filter.
        </div>
      ) : (
        <div className="rounded-xl border border-zinc-800 bg-[#121212] divide-y divide-zinc-800/70 overflow-hidden">
          {visible.map((summary) => {
            const badge = CLAIM_BADGE[summary.claim_state];
            return (
              <div
                key={summary.pool_id}
                className="flex flex-col md:flex-row md:items-center justify-between gap-3 px-4 py-3.5 hover:bg-white/[0.02] transition-colors"
              >
                <div className="min-w-0 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <Link
                      href={`/user/pool-market/${summary.pool_id}`}
                      className="text-sm font-medium text-white hover:text-[#37B7C3] transition-colors truncate"
                    >
                      {summary.pool_name}
                    </Link>
                    {summary.pool_category && (
                      <span className="rounded bg-zinc-800 px-2 py-0.5 text-[10px] text-zinc-300">
                        {summary.pool_category}
                      </span>
                    )}
                    <span
                      className={cn(
                        "rounded-full px-2 py-0.5 text-[10px] font-semibold",
                        badge.className,
                      )}
                    >
                      {badge.label}
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-zinc-400">
                    <span>
                      {summary.prediction_count} stake
                      {summary.prediction_count === 1 ? "" : "s"} (Outcome{" "}
                      {summary.outcomes.join(", ")})
                    </span>
                    <span className="font-mono text-zinc-300">
                      Staked {formatChartValue(summary.total_staked)}
                    </span>
                  </div>
                </div>

                <div className="flex flex-wrap items-center justify-between md:justify-end gap-3 shrink-0">
                  <PoolClaimMeta summary={summary} />
                  <Link
                    href={`/user/pool-market/${summary.pool_id}`}
                    className={cn(
                      "inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors",
                      summary.claim_state === "claimable"
                        ? "bg-[#37B7C3] text-black font-semibold hover:bg-[#2aa0ac]"
                        : "border border-zinc-800 text-zinc-300 hover:border-zinc-700 hover:text-white",
                    )}
                  >
                    {summary.claim_state === "claimable" ? "Claim Pool" : "View Pool"}
                    <ArrowUpRight className="h-3.5 w-3.5" aria-hidden="true" />
                  </Link>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
