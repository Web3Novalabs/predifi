"use client";

import Link from "next/link";
import { useMemo } from "react";
import { Activity, ArrowUpRight, Clock } from "lucide-react";
import { formatUtcDateTime } from "@/lib/date";
import { formatChartValue } from "@/lib/stakeFilters";
import { ShareButton, Skeleton } from "@/components/ui";
import type { ClaimStatus } from "@/lib/api/profile";

const SITE_URL = "https://predifi.app";

export interface ActivePositionsSectionProps {
  claims: ClaimStatus[];
  isLoading: boolean;
}

/**
 * Dedicated section displaying all currently open/active positions across pools.
 */
export function ActivePositionsSection({
  claims,
  isLoading,
}: ActivePositionsSectionProps) {
  const activeClaims = useMemo(
    () => claims.filter((c) => c.pool_state === "active"),
    [claims],
  );

  const totalActiveStake = useMemo(
    () => activeClaims.reduce((sum, c) => sum + c.amount, 0),
    [activeClaims],
  );

  return (
    <section aria-labelledby="active-positions-heading" className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <Activity className="h-4 w-4 text-blue-400" aria-hidden="true" />
          <h2 id="active-positions-heading" className="text-base font-semibold text-white">
            Active Positions
          </h2>
          <span className="rounded-full bg-blue-500/15 px-2.5 py-0.5 text-xs font-mono font-semibold text-blue-400">
            {activeClaims.length}
          </span>
        </div>

        {activeClaims.length > 0 && (
          <span className="text-xs text-zinc-400">
            Active exposure:{" "}
            <span className="font-mono font-semibold text-white">
              {formatChartValue(totalActiveStake)}
            </span>
          </span>
        )}
      </div>

      {isLoading ? (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {Array.from({ length: 3 }).map((_, i) => (
            <Skeleton key={i} className="h-36 w-full rounded-xl" />
          ))}
        </div>
      ) : activeClaims.length === 0 ? (
        <div className="rounded-xl border border-zinc-800 bg-[#121212] p-6 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
          <div className="space-y-1">
            <p className="text-sm font-medium text-zinc-200">No active positions</p>
            <p className="text-xs text-zinc-500">
              You don&apos;t have any open stakes in active prediction pools right now.
            </p>
          </div>
          <Link
            href="/user/pool-market"
            className="inline-flex items-center gap-1.5 rounded-lg bg-[#37B7C3] px-4 py-2 text-xs font-semibold text-black hover:bg-[#2aa0ac] transition-colors shrink-0"
          >
            Browse Active Pools
            <ArrowUpRight className="h-3.5 w-3.5" aria-hidden="true" />
          </Link>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {activeClaims.map((pos) => {
            const sharePct =
              pos.pool_total_stake && pos.pool_total_stake > 0
                ? Math.min(100, (pos.amount / pos.pool_total_stake) * 100)
                : null;
            const shareUrl = `${SITE_URL}/user/pool-market/${pos.pool_id}?outcome=${pos.outcome}`;
            const shareTitle = `I staked on Outcome ${pos.outcome} in "${pos.pool_name}" on PrediFi`;

            return (
              <div
                key={pos.prediction_id}
                className="rounded-xl border border-zinc-800 bg-[#121212] p-4 flex flex-col justify-between gap-4 hover:border-zinc-700 transition-colors"
              >
                <div className="space-y-2">
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      {pos.pool_category && (
                        <span className="inline-block rounded bg-zinc-800 px-2 py-0.5 text-[10px] font-medium text-zinc-300 mb-1.5">
                          {pos.pool_category}
                        </span>
                      )}
                      <Link
                        href={`/user/pool-market/${pos.pool_id}?outcome=${pos.outcome}`}
                        className="block text-sm font-semibold text-white hover:text-[#37B7C3] transition-colors line-clamp-2"
                      >
                        {pos.pool_name}
                      </Link>
                    </div>
                    <span className="shrink-0 rounded-full bg-blue-500/20 px-2.5 py-0.5 text-[10px] font-semibold text-blue-400">
                      Outcome {pos.outcome}
                    </span>
                  </div>
                </div>

                <div className="space-y-2 border-t border-zinc-800/80 pt-3 text-xs">
                  <div className="flex items-center justify-between">
                    <span className="text-zinc-500">Your Stake</span>
                    <span className="font-mono font-semibold text-white">
                      {formatChartValue(pos.amount)}
                    </span>
                  </div>
                  {sharePct !== null && (
                    <div className="flex items-center justify-between">
                      <span className="text-zinc-500">Pool Share</span>
                      <span className="font-mono text-zinc-300">
                        {sharePct.toFixed(1)}% of {formatChartValue(pos.pool_total_stake)}
                      </span>
                    </div>
                  )}
                  <div className="flex items-center justify-between">
                    <span className="text-zinc-500 inline-flex items-center gap-1">
                      <Clock className="h-3 w-3" aria-hidden="true" />
                      Closes
                    </span>
                    <span className="font-mono text-zinc-300">
                      {pos.pool_end_time ? formatUtcDateTime(pos.pool_end_time) : "Active"}
                    </span>
                  </div>
                </div>

                <div className="flex items-center justify-between gap-2 pt-1">
                  <Link
                    href={`/user/pool-market/${pos.pool_id}?outcome=${pos.outcome}`}
                    className="inline-flex items-center gap-1 text-xs font-medium text-[#37B7C3] hover:underline"
                  >
                    View pool
                    <ArrowUpRight className="h-3.5 w-3.5" aria-hidden="true" />
                  </Link>
                  <ShareButton url={shareUrl} title={shareTitle} text={pos.pool_name} />
                </div>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
