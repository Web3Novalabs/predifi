"use client";

/**
 * WalletContext — single source of truth for the connected wallet address.
 *
 * Why a context instead of calling useWalletConnection() everywhere?
 * ─────────────────────────────────────────────────────────────────
 * • One connection object for the entire component tree — no duplicate wallet
 *   state across siblings.
 * • Eliminates prop-drilling: NotificationBell, ProfileHeader, and any
 *   future auth-gated UI all read from context, not from props passed through
 *   multiple intermediate layers.
 * • Replaces the hardcoded placeholder address in useCurrentUserAddress with
 *   the real connect/disconnect flow (issue #1406).
 * • Cache invalidation: on disconnect the SWR keys that include the address
 *   (notifications, profile) can be invalidated in one place.
 *
 * Usage
 * ─────
 *   // In app/layout.tsx — already wraps SWRProvider / NetworkGuardProvider:
 *   <WalletProvider>…</WalletProvider>
 *
 *   // In any client component:
 *   const { address, connect, disconnect, isConnecting, error } = useWallet();
 *
 *   // When only the address is needed and the provider is guaranteed:
 *   const address = useWalletAddress();
 *
 *   // When only the address is needed and the provider may be absent
 *   // (marketing pages / isolated tests):
 *   const address = useCurrentUserAddress();
 */

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  type ReactNode,
} from "react";
import { useSWRConfig } from "swr";
import {
  useWalletConnection,
  type WalletConnectionState,
} from "@/lib/hooks/useWalletConnection";

// ── Context ───────────────────────────────────────────────────────────────────

/**
 * Exported so consumers can opt into a safe (non-throwing) read without going
 * through the barrel and without creating import cycles.
 */
export const WalletContext = createContext<WalletConnectionState | undefined>(
  undefined,
);
WalletContext.displayName = "WalletContext";

// ── Provider ──────────────────────────────────────────────────────────────────

export function WalletProvider({ children }: { children: ReactNode }) {
  const wallet = useWalletConnection();
  const { mutate } = useSWRConfig();

  // Track the previous address so we can detect a disconnect transition.
  const prevAddressRef = useRef<string | null>(wallet.address);

  // When the user disconnects (address transitions from some value to null),
  // invalidate all address-scoped SWR cache entries (notifications, profile,
  // referral earnings). This prevents stale data from a previous session
  // appearing when a different wallet connects.
  useEffect(() => {
    const prev = prevAddressRef.current;
    const curr = wallet.address;

    if (prev !== null && curr === null) {
      // Invalidate every cached key — the simplest correct strategy.
      // SWR will refetch any key that is currently mounted.
      void mutate(() => true, undefined, { revalidate: false });
    }

    prevAddressRef.current = curr;
  }, [wallet.address, mutate]);

  // Wrap disconnect to also clear the cache immediately on user action,
  // without waiting for the useEffect to run on the next render cycle.
  const disconnect = useCallback(() => {
    wallet.disconnect();
    void mutate(() => true, undefined, { revalidate: false });
  }, [wallet, mutate]);

  // Keep the context value object reference stable when wallet state is
  // unchanged — prevents all consumers from re-rendering on unrelated updates.
  const value = useMemo<WalletConnectionState>(
    () => ({
      address: wallet.address,
      isConnecting: wallet.isConnecting,
      error: wallet.error,
      requiredNetworkLabel: wallet.requiredNetworkLabel,
      connect: wallet.connect,
      disconnect,
      clearError: wallet.clearError,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [
      wallet.address,
      wallet.isConnecting,
      wallet.error,
      wallet.requiredNetworkLabel,
      wallet.connect,
      disconnect,
      wallet.clearError,
    ],
  );

  return (
    <WalletContext.Provider value={value}>{children}</WalletContext.Provider>
  );
}

// ── Hooks ─────────────────────────────────────────────────────────────────────

/**
 * useWallet — full wallet state from context.
 *
 * Throws a descriptive error when called outside <WalletProvider> so
 * misconfiguration surfaces immediately in development.
 */
export function useWallet(): WalletConnectionState {
  const ctx = useContext(WalletContext);
  if (ctx === undefined) {
    throw new Error(
      "useWallet must be used within a <WalletProvider>. " +
        "Add <WalletProvider> to your root layout.",
    );
  }
  return ctx;
}

/**
 * useWalletAddress — returns only the connected address (or `undefined`).
 *
 * Prefer this over useWallet() in components that only need the address.
 * Must be used within <WalletProvider>.
 */
export function useWalletAddress(): string | undefined {
  const ctx = useContext(WalletContext);
  if (ctx === undefined) {
    throw new Error(
      "useWalletAddress must be used within a <WalletProvider>. " +
        "Add <WalletProvider> to your root layout.",
    );
  }
  return ctx.address ?? undefined;
}

/**
 * useCurrentUserAddress — returns the connected wallet address.
 *
 * Safe variant of the address selector: returns `undefined` when
 * WalletProvider is not mounted (e.g. marketing pages or isolated tests)
 * instead of throwing. This is the canonical implementation; the legacy
 * `@/lib/hooks/useCurrentUserAddress` module re-exports it for compatibility.
 */
export function useCurrentUserAddress(): string | undefined {
  const ctx = useContext(WalletContext);
  return ctx?.address ?? undefined;
}

// Re-export the state type so consumers don't need to import from the hook.
export type { WalletConnectionState };
