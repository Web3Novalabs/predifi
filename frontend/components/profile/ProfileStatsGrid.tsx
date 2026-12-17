"use client";

import { Coins, Scale, TrendingUp, Activity, Gift } from "lucide-react";
import { Skeleton } from "@/components/ui";
import { formatChartValue } from "@/lib/stakeFilters";
import { cn } from "@/lib/utils";
import {
  getClaimState,
  getWinLossRatio,
  type ClaimStatus,
  type ProfileStats,
} from "@/lib/api/profile";

export interface ProfileStatsGridProps {
  stats?: ProfileStats;
  claims?: ClaimStatus[];
  isLoading: boolean;
}

/**
 * Top-level KPI grid summarizing total earnings, win/loss ratio,
 * active positions, total staked, and claim status across all pools.
 */
export function ProfileStatsGrid({ stats, claims = [], isLoading }: ProfileStatsGridProps) {
  if (isLoading || !stats) {
    return (
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-4">
        {Array.from({ length: 5 }).map((_, i) => (
          <div key={i} className="rounded-xl border border-zinc-800 bg-zinc-900 p-4 space-y-2.5">
            <Skeleton className="h-3 w-24" />
            <Skeleton className="h-6 w-20" />
            <Skeleton className="h-3 w-28" />
          </div>
        ))}
      </div>
    );
  }

  const { label: ratioLabel } = getWinLossRatio(stats);
  const netProfit = stats.total_earnings - stats.total_staked;

  const claimableFromList = claims.filter((c) => getClaimState(c) === "claimable");
  const claimableCount = stats.claimable_count ?? claimableFromList.length;
  const claimableAmount =
    stats.claimable_amount ?? claimableFromList.reduce((sum, c) => sum + c.amount, 0);
  const claimedCount = claims.filter((c) => getClaimState(c) === "claimed").length;

  const activeStakeTotal = claims
    .filter((c) => c.pool_state === "active")
    .reduce((sum, c) => sum + c.amount, 0);

  const cards = [
    {
      label: "Total Earnings",
      value: formatChartValue(stats.total_earnings),
      subtext:
        stats.total_staked > 0
          ? `Net ${netProfit >= 0 ? "+" : ""}${formatChartValue(netProfit)}`
          : "No settled payouts yet",
      subtextClass:
        stats.total_staked > 0
          ? netProfit >= 0
            ? "text-emerald-400"
            : "text-zinc-400"
          : "text-zinc-500",
      icon: TrendingUp,
      accent: "text-[#37B7C3]",
    },
    {
      label: "Win / Loss Ratio",
      value: ratioLabel,
      subtext: `${stats.wins}W · ${stats.losses}L · ${stats.pending}P (${stats.win_rate.toFixed(0)}%)`,
      subtextClass: "text-zinc-400",
      icon: Scale,
      accent: "text-emerald-400",
    },
    {
      label: "Active Positions",
      value: String(stats.active_positions),
      subtext:
        activeStakeTotal > 0
          ? `${formatChartValue(activeStakeTotal)} currently staked`
          : "Across open pools",
      subtextClass: "text-zinc-400",
      icon: Activity,
      accent: "text-blue-400",
    },
    {
      label: "Total Staked",
      value: formatChartValue(stats.total_staked),
      subtext: `${stats.total_predictions} total prediction${stats.total_predictions === 1 ? "" : "s"}`,
      subtextClass: "text-zinc-400",
      icon: Coins,
      accent: "text-indigo-400",
    },
    {
      label: "Claim Status",
      value: claimableCount > 0 ? `${claimableCount} Ready` : `${claimedCount} Claimed`,
      subtext:
        claimableCount > 0
          ? `${formatChartValue(claimableAmount)} stake claimable`
          : claimedCount > 0
            ? "All winning pools claimed"
            : "No claimable rewards",
      subtextClass: claimableCount > 0 ? "text-amber-400" : "text-zinc-400",
      icon: Gift,
      accent: claimableCount > 0 ? "text-amber-400" : "text-zinc-400",
    },
  ];

  return (
    <section aria-label="Profile statistics" className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-4">
      {cards.map(({ label, value, subtext, subtextClass, icon: Icon, accent }) => (
        <div
          key={label}
          className="rounded-xl border border-zinc-800 bg-[#121212] p-4 space-y-2 hover:border-zinc-700/80 transition-colors"
        >
          <div className="flex items-center justify-between gap-2">
            <p className="text-[11px] text-zinc-400 uppercase tracking-wider">{label}</p>
            <Icon className={cn("h-4 w-4", accent)} aria-hidden="true" />
          </div>
          <p className="text-2xl font-bold text-white font-mono">{value}</p>
          <p className={cn("text-xs truncate", subtextClass)}>{subtext}</p>
        </div>
      ))}
    </section>
  );
}
