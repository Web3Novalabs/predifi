"use client";

import Link from "next/link";
import { ArrowLeft, ExternalLink, Settings, Trophy, Compass } from "lucide-react";
import { NotificationBell } from "@/components/notifications/NotificationBell";
import { WalletConnectionControl } from "@/components/WalletConnectionControl";
import { CopyButton, ShareButton } from "@/components/ui";

const SITE_URL = "https://predifi.app";

function truncateAddress(address: string): string {
  if (address.length <= 14) return address;
  return `${address.slice(0, 6)}…${address.slice(-6)}`;
}

function addressInitials(address: string | undefined): string {
  if (!address) return "PF";
  const cleaned = address.replace(/[^a-zA-Z0-9]/g, "");
  return (cleaned.slice(-2) || "PF").toUpperCase();
}

export interface ProfileHeaderProps {
  /** Address currently being displayed (either connected wallet or inspected address). */
  displayAddress: string | undefined;
  /** True when the displayed address differs from the connected wallet. */
  isViewingPublicAddress?: boolean;
  /** Optional refresh callback. */
  onRefresh?: () => void;
  isLoading?: boolean;
}

/**
 * Header and top navigation bar for the user profile page.
 */
export function ProfileHeader({
  displayAddress,
  isViewingPublicAddress = false,
  onRefresh,
  isLoading = false,
}: ProfileHeaderProps) {
  const profileShareUrl = displayAddress
    ? `${SITE_URL}/user/profile/${encodeURIComponent(displayAddress)}`
    : `${SITE_URL}/user/my-profile`;

  const explorerUrl = displayAddress
    ? `https://stellar.expert/explorer/public/account/${encodeURIComponent(displayAddress)}`
    : null;

  return (
    <header className="space-y-5">
      {/* Top navigation */}
      <nav
        aria-label="Profile navigation"
        className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800/80 pb-4"
      >
        <div className="flex flex-wrap items-center gap-3 text-xs">
          <Link
            href="/user/pool-market"
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900/70 px-3 py-1.5 text-zinc-300 hover:border-zinc-700 hover:text-white transition-colors"
          >
            <Compass className="h-3.5 w-3.5 text-[#37B7C3]" aria-hidden="true" />
            Explore Pools
          </Link>
          <Link
            href="/user/dashboard"
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900/70 px-3 py-1.5 text-zinc-300 hover:border-zinc-700 hover:text-white transition-colors"
          >
            <ArrowLeft className="h-3.5 w-3.5" aria-hidden="true" />
            Dashboard
          </Link>
          <Link
            href="/user/leaderboard"
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900/70 px-3 py-1.5 text-zinc-300 hover:border-zinc-700 hover:text-white transition-colors"
          >
            <Trophy className="h-3.5 w-3.5 text-amber-400" aria-hidden="true" />
            Leaderboard
          </Link>
          {!isViewingPublicAddress && (
            <Link
              href="/settings"
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-900/70 px-3 py-1.5 text-zinc-300 hover:border-zinc-700 hover:text-white transition-colors"
            >
              <Settings className="h-3.5 w-3.5" aria-hidden="true" />
              Settings
            </Link>
          )}
        </div>

        <div className="flex items-center gap-2.5">
          {onRefresh && displayAddress && (
            <button
              type="button"
              onClick={onRefresh}
              disabled={isLoading}
              className="rounded-lg border border-zinc-800 bg-zinc-900/70 px-3 py-1.5 text-xs font-medium text-zinc-300 hover:border-zinc-700 hover:text-white disabled:opacity-50 transition-colors"
            >
              {isLoading ? "Refreshing…" : "Refresh"}
            </button>
          )}
          <NotificationBell />
          <WalletConnectionControl />
        </div>
      </nav>

      {/* Identity banner */}
      <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
        <div className="flex items-center gap-4 min-w-0">
          <div
            aria-hidden="true"
            className="w-16 h-16 rounded-full bg-gradient-to-br from-[#37B7C3]/40 via-cyan-500/20 to-indigo-500/40 border border-white/10 flex items-center justify-center flex-shrink-0"
          >
            <span className="text-lg font-bold tracking-wider text-white font-mono">
              {addressInitials(displayAddress)}
            </span>
          </div>
          <div className="min-w-0 space-y-1">
            <div className="flex items-center gap-2 flex-wrap">
              <h1 className="text-2xl font-bold text-white">
                {isViewingPublicAddress ? "Predictor Profile" : "My Profile"}
              </h1>
              {isViewingPublicAddress && (
                <span className="rounded-full bg-zinc-800 px-2.5 py-0.5 text-[10px] font-medium uppercase tracking-wider text-zinc-300">
                  Public View
                </span>
              )}
            </div>

            {displayAddress ? (
              <div className="flex flex-wrap items-center gap-2 text-xs text-zinc-400">
                <span className="font-mono text-zinc-300" title={displayAddress}>
                  {truncateAddress(displayAddress)}
                </span>
                <CopyButton
                  text={displayAddress}
                  size="xs"
                  aria-label="Copy wallet address"
                />
                {explorerUrl && (
                  <a
                    href={explorerUrl}
                    target="_blank"
                    rel="noreferrer noopener"
                    className="inline-flex items-center gap-1 text-zinc-400 hover:text-[#37B7C3] transition-colors"
                  >
                    Explorer
                    <ExternalLink className="h-3 w-3" aria-hidden="true" />
                  </a>
                )}
              </div>
            ) : (
              <p className="text-zinc-400 text-xs">
                Connect your Stellar wallet to inspect your predictions, earnings, and claim status.
              </p>
            )}
          </div>
        </div>

        {displayAddress && (
          <div className="flex items-center gap-2">
            <CopyButton
              text={profileShareUrl}
              size="sm"
              aria-label="Copy profile link"
            />
            <ShareButton
              url={profileShareUrl}
              title="Check out my PrediFi prediction profile"
              text={`View prediction history and stats for ${truncateAddress(displayAddress)} on PrediFi`}
            />
          </div>
        )}
      </div>
    </header>
  );
}
