"use client";

/**
 * useCurrentUserAddress — returns the connected wallet address.
 *
 * Canonical implementation lives in `@/lib/context/WalletContext` so wallet
 * state has a single source of truth. This module remains as a backwards-
 * compatible re-export for existing imports.
 */
export { useCurrentUserAddress } from "@/lib/context";
