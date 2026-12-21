/**
 * Context barrel — re-exports all app-wide React contexts and their hooks.
 *
 * Always import contexts from here rather than individual files:
 *   import { useWallet, WalletProvider, useWalletAddress } from "@/lib/context";
 *   import { useThemeContext, ThemeProvider } from "@/lib/context";
 *
 * `useCurrentUserAddress` is exported here as the safe (non-throwing) address
 * selector. Its legacy hook path (`@/lib/hooks/useCurrentUserAddress`) re-exports
 * from this module for backwards compatibility.
 */

export {
  WalletContext,
  WalletProvider,
  useWallet,
  useWalletAddress,
  useCurrentUserAddress,
  type WalletConnectionState,
} from "./WalletContext";

export {
  ThemeContext,
  ThemeProvider,
  useThemeContext,
  type ThemeContextValue,
} from "./ThemeContext";
