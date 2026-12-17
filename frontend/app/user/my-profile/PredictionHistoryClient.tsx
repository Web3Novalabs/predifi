"use client";

import { useContext } from "react";
import dynamic from "next/dynamic";
import Link from "next/link";
import { Wallet, ArrowUpRight } from "lucide-react";
import { useCurrentUserAddress } from "@/lib/hooks/useCurrentUserAddress";
import { useProfile } from "@/lib/hooks/useProfile";
import { WalletContext } from "@/lib/context/WalletContext";
import { Button, Skeleton } from "@/components/ui";
import { ProfileHeader } from "@/components/profile/ProfileHeader";
import { ProfileStatsGrid } from "@/components/profile/ProfileStatsGrid";
import { ActivePositionsSection } from "@/components/profile/ActivePositionsSection";
import { ClaimStatusSection } from "@/components/profile/ClaimStatusSection";
import { PredictionHistoryTable } from "@/components/profile/PredictionHistoryTable";
import type { PerformanceChartsProps } from "@/components/profile/PerformanceCharts";

/**
 * Dynamically import the recharts-based performance charts so the recharts
 * library (and its d3 dependencies) is code-split into its own chunk instead
 * of inflating the initial profile bundle (#1939).
 */
const PerformanceCharts = dynamic<PerformanceChartsProps>(
  () =>
    import("@/components/profile/PerformanceCharts").then(
      (mod) => mod.PerformanceCharts,
    ),
  {
    ssr: false,
    loading: () => (
      <div className="space-y-4">
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <Skeleton className="h-[320px] lg:col-span-2 rounded-xl" />
          <Skeleton className="h-[320px] rounded-xl" />
        </div>
        <Skeleton className="h-[260px] w-full rounded-xl" />
      </div>
    ),
  },
);

export interface PredictionHistoryClientProps {
  /** Optional Stellar address to inspect instead of the connected wallet. */
  addressOverride?: string;
}

export function PredictionHistoryClient({
  addressOverride,
}: PredictionHistoryClientProps) {
  const connectedAddress = useCurrentUserAddress();
  const walletCtx = useContext(WalletContext);
  const displayAddress = addressOverride?.trim() || connectedAddress;
  const isViewingPublicAddress = Boolean(
    addressOverride &&
      connectedAddress &&
      addressOverride.trim() !== connectedAddress,
  ) || Boolean(addressOverride && !connectedAddress);

  const { profile, isLoading, isError, refresh } = useProfile(displayAddress);
  const stats = profile?.stats;
  const claims = profile?.claims ?? [];
  const performance = profile?.performance ?? [];

  return (
    <main
      id="main-content"
      tabIndex={-1}
      className="min-h-screen bg-[#0A0A0A] p-6 lg:p-8"
    >
      <div className="mx-auto max-w-6xl space-y-8">
        <ProfileHeader
          displayAddress={displayAddress}
          isViewingPublicAddress={isViewingPublicAddress}
          onRefresh={refresh}
          isLoading={isLoading}
        />

        {!displayAddress ? (
          <section
            aria-label="Connect wallet prompt"
            className="rounded-2xl border border-zinc-800 bg-[#121212] p-8 sm:p-12 text-center space-y-4"
          >
            <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-[#37B7C3]/10 border border-[#37B7C3]/20 text-[#37B7C3]">
              <Wallet className="h-6 w-6" aria-hidden="true" />
            </div>
            <div className="space-y-1.5 max-w-md mx-auto">
              <h2 className="text-lg font-semibold text-white">
                Connect your wallet to view your profile
              </h2>
              <p className="text-xs text-zinc-400 leading-relaxed">
                See your prediction history, win/loss ratio, total earnings, active
                positions, claim status across pools, and performance charts over time.
              </p>
            </div>
            <div className="flex flex-wrap items-center justify-center gap-3 pt-2">
              {walletCtx && (
                <Button
                  type="button"
                  onClick={() => void walletCtx.connect()}
                  disabled={walletCtx.isConnecting}
                >
                  {walletCtx.isConnecting ? "Connecting..." : "Connect Wallet"}
                </Button>
              )}
              <Link
                href="/user/pool-market"
                className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-700 px-4 py-2 text-xs font-medium text-zinc-200 hover:border-zinc-500 hover:text-white transition-colors"
              >
                Explore Pools
                <ArrowUpRight className="h-3.5 w-3.5" aria-hidden="true" />
              </Link>
            </div>
          </section>
        ) : isError ? (
          <div
            role="alert"
            className="flex flex-col items-center justify-center gap-3 rounded-xl border border-zinc-800 bg-zinc-900 py-12 text-zinc-400"
          >
            <p>Couldn&apos;t load profile data for this address.</p>
            <button
              type="button"
              onClick={refresh}
              className="text-sm font-medium text-[#37B7C3] hover:underline"
            >
              Try again
            </button>
          </div>
        ) : (
          <>
            <ProfileStatsGrid
              stats={stats}
              claims={claims}
              isLoading={isLoading}
            />

            {isLoading || !stats ? (
              <div className="space-y-4">
                <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
                  <Skeleton className="h-[320px] lg:col-span-2 rounded-xl" />
                  <Skeleton className="h-[320px] rounded-xl" />
                </div>
                <Skeleton className="h-[260px] w-full rounded-xl" />
              </div>
            ) : (
              <PerformanceCharts stats={stats} performance={performance} />
            )}

            <ActivePositionsSection claims={claims} isLoading={isLoading} />

            <ClaimStatusSection claims={claims} isLoading={isLoading} />

            <PredictionHistoryTable claims={claims} isLoading={isLoading} />
          </>
        )}
      </div>
    </main>
  );
}
