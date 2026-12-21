"use client";

import Link from "next/link";
import { useId, useMemo, useState, type KeyboardEvent } from "react";
import { ArrowUpRight, Search } from "lucide-react";
import { cn } from "@/lib/utils";
import { formatUtcDateTime } from "@/lib/date";
import { formatChartValue } from "@/lib/stakeFilters";
import { CopyButton, ShareButton, Skeleton } from "@/components/ui";
import {
  getClaimState,
  getPredictionStatus,
  type ClaimStatus,
  type PredictionStatus,
} from "@/lib/api/profile";

const SITE_URL = "https://predifi.app";

function shareUrlForClaim(claim: ClaimStatus): string {
  return `${SITE_URL}/user/pool-market/${claim.pool_id}?outcome=${claim.outcome}`;
}

const STATUS_STYLES: Record<PredictionStatus, string> = {
  Active: "bg-blue-500/20 text-blue-400",
  Won: "bg-emerald-500/20 text-emerald-400",
  Lost: "bg-red-500/20 text-red-400",
  Pending: "bg-yellow-500/20 text-yellow-400",
};

type Tab = "All" | PredictionStatus;
const TABS: Tab[] = ["All", "Active", "Won", "Lost", "Pending"];

type SortKey = "newest" | "stake_desc" | "payout_desc";

function ClaimBadge({ claim }: { claim: ClaimStatus }) {
  const state = getClaimState(claim);
  if (state === "not_won") {
    return <span className="text-xs text-zinc-500">—</span>;
  }
  if (state === "pending") {
    return <span className="text-xs text-zinc-400">Pending resolution</span>;
  }
  if (state === "claimed") {
    return (
      <span className="text-xs font-medium text-emerald-400">
        Claimed ({formatChartValue(claim.claimed_amount)})
      </span>
    );
  }
  if (state === "expired") {
    return <span className="text-xs font-medium text-red-400">Expired</span>;
  }
  if (claim.claim_window_expires_at) {
    return (
      <span className="text-xs font-medium text-amber-400">
        Claim by {formatUtcDateTime(claim.claim_window_expires_at)}
      </span>
    );
  }
  return <span className="text-xs font-medium text-amber-400">Claimable</span>;
}

export interface PredictionHistoryTableProps {
  claims: ClaimStatus[];
  isLoading: boolean;
}

/**
 * Filterable, searchable prediction history list with desktop table and
 * mobile-friendly card layout.
 */
export function PredictionHistoryTable({
  claims,
  isLoading,
}: PredictionHistoryTableProps) {
  const [activeTab, setActiveTab] = useState<Tab>("All");
  const [search, setSearch] = useState("");
  const [sortBy, setSortBy] = useState<SortKey>("newest");
  const id = useId();

  const tabCounts = useMemo(() => {
    const counts: Record<Tab, number> = {
      All: claims.length,
      Active: 0,
      Won: 0,
      Lost: 0,
      Pending: 0,
    };
    for (const claim of claims) {
      counts[getPredictionStatus(claim)] += 1;
    }
    return counts;
  }, [claims]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    const list = claims.filter((c) => {
      if (activeTab !== "All" && getPredictionStatus(c) !== activeTab) {
        return false;
      }
      if (!q) return true;
      return (
        c.pool_name.toLowerCase().includes(q) ||
        (c.pool_category?.toLowerCase().includes(q) ?? false)
      );
    });

    if (sortBy === "stake_desc") {
      return [...list].sort((a, b) => b.amount - a.amount);
    }
    if (sortBy === "payout_desc") {
      return [...list].sort((a, b) => b.claimed_amount - a.claimed_amount);
    }
    return list;
  }, [claims, activeTab, search, sortBy]);

  const handleTabKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (
      event.key !== "ArrowLeft" &&
      event.key !== "ArrowRight" &&
      event.key !== "Home" &&
      event.key !== "End"
    ) {
      return;
    }

    event.preventDefault();
    const tabs = Array.from(
      event.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>(
        '[role="tab"]',
      ) ?? [],
    );
    if (tabs.length === 0) return;

    const currentIndex = tabs.indexOf(event.currentTarget);
    const nextIndex =
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? tabs.length - 1
          : (currentIndex + (event.key === "ArrowRight" ? 1 : -1) + tabs.length) %
            tabs.length;
    tabs[nextIndex].focus();
    tabs[nextIndex].click();
  };

  return (
    <section aria-labelledby="prediction-history-heading" className="space-y-4">
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-3">
        <h2 id="prediction-history-heading" className="text-base font-semibold text-white">
          Prediction History
        </h2>

        <div className="flex flex-wrap items-center gap-2.5">
          <div className="relative flex-1 sm:flex-initial">
            <Search
              className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 h-3.5 w-3.5 text-zinc-500"
              aria-hidden="true"
            />
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search pool or category…"
              aria-label="Search prediction history"
              className="w-full sm:w-56 rounded-lg border border-zinc-800 bg-zinc-900/80 pl-8 pr-3 py-1.5 text-xs text-white placeholder:text-zinc-500 focus:outline-none focus:border-[#37B7C3]"
            />
          </div>

          <label className="sr-only" htmlFor={`${id}-sort`}>
            Sort predictions
          </label>
          <select
            id={`${id}-sort`}
            value={sortBy}
            onChange={(e) => setSortBy(e.target.value as SortKey)}
            className="rounded-lg border border-zinc-800 bg-zinc-900/80 px-2.5 py-1.5 text-xs text-zinc-200 focus:outline-none focus:border-[#37B7C3]"
          >
            <option value="newest">Newest first</option>
            <option value="stake_desc">Highest stake</option>
            <option value="payout_desc">Highest payout</option>
          </select>
        </div>
      </div>

      {/* Tabs */}
      <div
        role="tablist"
        aria-label="Filter prediction history"
        className="flex items-center gap-1 border-b border-zinc-800 overflow-x-auto"
      >
        {TABS.map((tab) => (
          <button
            key={tab}
            type="button"
            id={`${id}-tab-${tab.toLowerCase()}`}
            role="tab"
            aria-selected={activeTab === tab}
            aria-controls={`${id}-prediction-panel`}
            tabIndex={activeTab === tab ? 0 : -1}
            onClick={() => setActiveTab(tab)}
            onKeyDown={handleTabKeyDown}
            className={cn(
              "px-4 py-2.5 text-sm font-medium transition-colors relative whitespace-nowrap flex items-center gap-2",
              activeTab === tab ? "text-[#37B7C3]" : "text-zinc-500 hover:text-zinc-300",
            )}
          >
            <span>{tab}</span>
            <span className="rounded-full bg-zinc-800/90 px-1.5 py-0.5 text-[10px] font-mono text-zinc-300">
              {tabCounts[tab]}
            </span>
            {activeTab === tab && (
              <span className="absolute bottom-0 left-0 w-full h-0.5 bg-[#37B7C3]" />
            )}
          </button>
        ))}
      </div>

      {/* Table panel */}
      <div
        id={`${id}-prediction-panel`}
        role="tabpanel"
        aria-labelledby={`${id}-tab-${activeTab.toLowerCase()}`}
        tabIndex={0}
        aria-busy={isLoading}
      >
        {isLoading ? (
          <div className="space-y-2">
            <p className="sr-only" role="status">
              Loading predictions…
            </p>
            {Array.from({ length: 4 }).map((_, i) => (
              <Skeleton key={i} className="h-14 w-full rounded-lg" />
            ))}
          </div>
        ) : filtered.length === 0 ? (
          <div className="rounded-xl border border-zinc-800 bg-[#121212] py-10 text-center text-zinc-500 text-sm">
            No predictions found.
          </div>
        ) : (
          <div
            className="rounded-xl border border-zinc-800 bg-[#121212] overflow-hidden"
            role="table"
            aria-label="Prediction history"
          >
            {/* Desktop Header */}
            <div role="rowgroup">
              <div
                className="hidden md:grid grid-cols-12 px-4 py-2.5 bg-zinc-900 text-[10px] text-zinc-500 uppercase tracking-wider border-b border-zinc-800"
                role="row"
              >
                <span className="col-span-4" role="columnheader">
                  Pool
                </span>
                <span className="col-span-2" role="columnheader">
                  Outcome
                </span>
                <span className="col-span-1" role="columnheader">
                  Stake
                </span>
                <span className="col-span-1" role="columnheader">
                  Status
                </span>
                <span className="col-span-3" role="columnheader">
                  Claim Status
                </span>
                <span className="col-span-1 text-right" role="columnheader">
                  Share
                </span>
              </div>
            </div>

            {/* Rows */}
            <div role="rowgroup" className="divide-y divide-zinc-800/60">
              {filtered.map((claim) => {
                const status = getPredictionStatus(claim);
                const shareUrl = shareUrlForClaim(claim);
                const shareTitle = `I predicted Outcome ${claim.outcome} on "${claim.pool_name}" — predict with me on PrediFi`;

                return (
                  <div
                    key={claim.prediction_id}
                    role="row"
                    className="px-4 py-3.5 hover:bg-white/[0.02] transition-colors flex flex-col gap-3 md:grid md:grid-cols-12 md:items-center md:gap-2"
                  >
                    {/* Pool */}
                    <div className="md:col-span-4 min-w-0 space-y-1" role="cell">
                      <Link
                        href={`/user/pool-market/${claim.pool_id}?outcome=${claim.outcome}`}
                        className="inline-flex items-center gap-1 text-sm font-medium text-white hover:text-[#37B7C3] transition-colors max-w-full"
                      >
                        <span className="truncate">{claim.pool_name}</span>
                        <ArrowUpRight className="h-3.5 w-3.5 shrink-0 opacity-60" aria-hidden="true" />
                      </Link>
                      <div className="flex flex-wrap items-center gap-2 text-[11px] text-zinc-500">
                        {claim.pool_category && <span>{claim.pool_category}</span>}
                        {claim.created_at && (
                          <span>Placed {formatUtcDateTime(claim.created_at)}</span>
                        )}
                      </div>
                    </div>

                    {/* Outcome */}
                    <div className="md:col-span-2 flex items-center justify-between md:block" role="cell">
                      <span className="text-[11px] text-zinc-500 md:hidden">Outcome</span>
                      <div className="text-sm text-zinc-300">
                        Outcome {claim.outcome}
                        {claim.pool_result !== null && (
                          <span className="block text-[11px] text-zinc-500">
                            Result: Outcome {claim.pool_result}
                          </span>
                        )}
                      </div>
                    </div>

                    {/* Stake */}
                    <div className="md:col-span-1 flex items-center justify-between md:block" role="cell">
                      <span className="text-[11px] text-zinc-500 md:hidden">Stake</span>
                      <span className="text-sm font-mono text-zinc-200">
                        {formatChartValue(claim.amount)}
                      </span>
                    </div>

                    {/* Status */}
                    <div className="md:col-span-1 flex items-center justify-between md:block" role="cell">
                      <span className="text-[11px] text-zinc-500 md:hidden">Status</span>
                      <span
                        className={cn(
                          "inline-block text-[10px] font-semibold px-2.5 py-1 rounded-full w-fit",
                          STATUS_STYLES[status],
                        )}
                      >
                        {status}
                      </span>
                    </div>

                    {/* Claim status */}
                    <div className="md:col-span-3 flex items-center justify-between md:block" role="cell">
                      <span className="text-[11px] text-zinc-500 md:hidden">Claim</span>
                      <ClaimBadge claim={claim} />
                    </div>

                    {/* Share actions */}
                    <div className="md:col-span-1 flex items-center justify-end gap-1" role="cell">
                      <CopyButton
                        text={shareUrl}
                        size="sm"
                        aria-label="Copy prediction link"
                      />
                      <ShareButton url={shareUrl} title={shareTitle} text={claim.pool_name} />
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
