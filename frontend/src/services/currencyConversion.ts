/**
 * Currency Conversion Service
 * 
 * Client-side interface for currency conversion and exchange rate locking.
 * Handles:
 * - Fetching live exchange rates from the smart contract
 * - Converting buyer payment amounts to organizer settlement amounts
 * - Locking exchange rates during checkout to prevent slippage
 * - Managing rate caching and invalidation
 */

import { Contract, nativeToScVal } from "@stellar/js-sdk";

// ═══════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════

export interface ExchangeRate {
  sourceCurrency: string;
  targetCurrency: string;
  rate: bigint; // 1e8 precision
  timestamp: number;
  validityDurationSeconds: number;
}

export interface LockedExchangeRate {
  lockId: string;
  exchangeRate: ExchangeRate;
  lockedAt: number;
  lockDurationSeconds: number;
  owner: string;
}

export interface ConversionResult {
  sourceAmount: bigint;
  sourceCurrency: string;
  targetAmount: bigint;
  targetCurrency: string;
  rate: bigint;
  conversionTimestamp: number;
}

export interface CheckoutSession {
  sessionId: string;
  buyerAddress: string;
  buyerCurrency: string;
  buyerAmount: bigint;
  organizerAddress: string;
  organizerCurrency: string;
  lockedRate: LockedExchangeRate;
  expiresAt: number;
}

// ═══════════════════════════════════════════════════════════════════════════
// CONFIGURATION
// ═══════════════════════════════════════════════════════════════════════════

const RATE_CACHE_TTL_MS = 60_000; // 1 minute
const LOCK_DURATION_DEFAULT_SECONDS = 1800; // 30 minutes
const RATE_PRECISION = BigInt(100_000_000); // 1e8

// ═══════════════════════════════════════════════════════════════════════════
// RATE CACHE
// ═══════════════════════════════════════════════════════════════════════════

interface CachedRate {
  rate: ExchangeRate;
  cachedAt: number;
}

const rateCache = new Map<string, CachedRate>();

function getCacheKey(source: string, target: string): string {
  return `${source}_${target}`;
}

function getCachedRate(source: string, target: string): ExchangeRate | null {
  const key = getCacheKey(source, target);
  const cached = rateCache.get(key);

  if (!cached) return null;

  const ageMs = Date.now() - cached.cachedAt;
  if (ageMs > RATE_CACHE_TTL_MS) {
    rateCache.delete(key);
    return null;
  }

  return cached.rate;
}

function setCachedRate(rate: ExchangeRate): void {
  const key = getCacheKey(rate.sourceCurrency, rate.targetCurrency);
  rateCache.set(key, {
    rate,
    cachedAt: Date.now(),
  });
}

export function clearRateCache(): void {
  rateCache.clear();
}

// ═══════════════════════════════════════════════════════════════════════════
// EXCHANGE RATE FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Fetch live exchange rate between two currencies
 * 
 * @param contract - Soroban contract instance
 * @param sourceCurrency - Source currency code (e.g., "USD")
 * @param targetCurrency - Target currency code (e.g., "USDC")
 * @returns Current exchange rate with freshness metadata
 * 
 * @example
 * const rate = await fetchLiveExchangeRate(contract, "USD", "USDC");
 * console.log("1 USD =", rate.rate / 1e8, "USDC");
 */
export async function fetchLiveExchangeRate(
  contract: Contract,
  sourceCurrency: string,
  targetCurrency: string
): Promise<ExchangeRate> {
  // Check cache first
  const cached = getCachedRate(sourceCurrency, targetCurrency);
  if (cached) {
    // Verify cached rate hasn't expired on-chain
    const now = Math.floor(Date.now() / 1000);
    if (now < cached.timestamp + cached.validityDurationSeconds) {
      return cached;
    }
  }

  // Fetch from contract
  try {
    const result = await contract.invoke({
      method: "fetch_live_exchange_rate",
      args: [
        nativeToScVal(sourceCurrency, { type: "string" }),
        nativeToScVal(targetCurrency, { type: "string" }),
      ],
    });

    const rate: ExchangeRate = parseExchangeRateResult(result);
    setCachedRate(rate);
    return rate;
  } catch (error) {
    throw new Error(
      `Failed to fetch exchange rate for ${sourceCurrency}/${targetCurrency}: ${error}`
    );
  }
}

/**
 * Convert an amount from source currency to target currency
 * 
 * Uses fixed-point arithmetic (1e8 precision) to avoid floating-point errors.
 * 
 * @param contract - Soroban contract instance
 * @param sourceAmount - Amount in source currency (in base units)
 * @param sourceCurrency - Source currency code
 * @param targetCurrency - Target currency code
 * @returns Conversion result with rate information
 * 
 * @example
 * // Convert 100 USD to USDC
 * const result = await convertCheckoutCurrency(
 *   contract,
 *   100_000_000n, // 100 USD (8 decimals)
 *   "USD",
 *   "USDC"
 * );
 * console.log("Buyer pays: 100 USD");
 * console.log("Organizer receives:", result.targetAmount / 1e8, "USDC");
 */
export async function convertCheckoutCurrency(
  contract: Contract,
  sourceAmount: bigint,
  sourceCurrency: string,
  targetCurrency: string
): Promise<ConversionResult> {
  if (sourceAmount <= 0n) {
    throw new Error("Source amount must be positive");
  }

  try {
    const result = await contract.invoke({
      method: "convert_checkout_currency",
      args: [
        nativeToScVal(sourceAmount, { type: "i128" }),
        nativeToScVal(sourceCurrency, { type: "string" }),
        nativeToScVal(targetCurrency, { type: "string" }),
      ],
    });

    return parseConversionResult(result);
  } catch (error) {
    throw new Error(
      `Failed to convert ${sourceAmount} ${sourceCurrency} to ${targetCurrency}: ${error}`
    );
  }
}

/**
 * Lock an exchange rate for a checkout session
 * 
 * Creates a guaranteed rate for the duration of checkout, protecting both
 * buyer and organizer from slippage.
 * 
 * @param contract - Soroban contract instance
 * @param lockId - Unique identifier for this lock (e.g., checkout session ID)
 * @param sourceCurrency - Source currency code
 * @param targetCurrency - Target currency code
 * @param ownerAddress - Address that owns this lock (typically buyer)
 * @param lockDurationSeconds - How long to lock the rate (default: 1800 = 30 min)
 * @returns Locked exchange rate record
 * 
 * @example
 * // Lock USD→USDC rate for 30 minutes
 * const locked = await lockExchangeRate(
 *   contract,
 *   "checkout_sess_abc123",
 *   "USD",
 *   "USDC",
 *   buyerAddress,
 *   1800
 * );
 * console.log("Rate locked until:", new Date(locked.lockedAt * 1000 + 1800_000));
 */
export async function lockExchangeRate(
  contract: Contract,
  lockId: string,
  sourceCurrency: string,
  targetCurrency: string,
  ownerAddress: string,
  lockDurationSeconds: number = LOCK_DURATION_DEFAULT_SECONDS
): Promise<LockedExchangeRate> {
  if (!lockId || lockId.length > 256) {
    throw new Error("lockId must be 1-256 characters");
  }

  if (lockDurationSeconds < 1 || lockDurationSeconds > 3600) {
    throw new Error("Lock duration must be 1-3600 seconds");
  }

  try {
    const result = await contract.invoke({
      method: "lock_exchange_rate",
      args: [
        nativeToScVal(lockId, { type: "string" }),
        nativeToScVal(sourceCurrency, { type: "string" }),
        nativeToScVal(targetCurrency, { type: "string" }),
        nativeToScVal(ownerAddress, { type: "address" }),
        nativeToScVal(lockDurationSeconds, { type: "u64" }),
      ],
    });

    return parseLockedExchangeRateResult(result);
  } catch (error) {
    throw new Error(`Failed to lock exchange rate: ${error}`);
  }
}

// ═══════════════════════════════════════════════════════════════════════════
// CHECKOUT HELPERS
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Initiate a checkout session with currency conversion
 * 
 * This is the typical flow for a buyer paying in one currency while
 * the organizer receives settlement in another.
 * 
 * @param contract - Soroban contract instance
 * @param buyerAddress - Address of the buyer
 * @param buyerCurrency - Buyer's preferred payment currency (e.g., "USD")
 * @param buyerAmount - Amount buyer will pay (in base units)
 * @param organizerAddress - Address of the organizer
 * @param organizerCurrency - Organizer's settlement currency (e.g., "USDC")
 * @returns Checkout session with locked rate
 * 
 * @example
 * const session = await initiateCheckoutSession(
 *   contract,
 *   buyerAddress,
 *   "USD",
 *   100_000_000n, // 100 USD
 *   organizerAddress,
 *   "USDC"
 * );
 * 
 * console.log(`Buyer pays: 100 USD`);
 * console.log(`Organizer receives: ${session.lockedRate.exchangeRate.rate * 100n / RATE_PRECISION / 1e8n} USDC`);
 * console.log(`Session expires at: ${new Date(session.expiresAt)}`);
 */
export async function initiateCheckoutSession(
  contract: Contract,
  buyerAddress: string,
  buyerCurrency: string,
  buyerAmount: bigint,
  organizerAddress: string,
  organizerCurrency: string
): Promise<CheckoutSession> {
  // Validate inputs
  if (buyerAmount <= 0n) {
    throw new Error("Buyer amount must be positive");
  }

  // Generate session ID
  const sessionId = generateSessionId();

  // Convert amount
  const conversionResult = await convertCheckoutCurrency(
    contract,
    buyerAmount,
    buyerCurrency,
    organizerCurrency
  );

  // Lock the rate
  const lockedRate = await lockExchangeRate(
    contract,
    sessionId,
    buyerCurrency,
    organizerCurrency,
    buyerAddress,
    LOCK_DURATION_DEFAULT_SECONDS
  );

  const now = Math.floor(Date.now() / 1000);
  const expiresAt = (now + LOCK_DURATION_DEFAULT_SECONDS) * 1000;

  return {
    sessionId,
    buyerAddress,
    buyerCurrency,
    buyerAmount,
    organizerAddress,
    organizerCurrency,
    lockedRate,
    expiresAt,
  };
}

/**
 * Calculate final settlement amount using a locked rate
 * 
 * Use this when actually settling the transaction to ensure the
 * organizer receives exactly what was promised.
 * 
 * @param lockedRate - The locked exchange rate from checkout
 * @param buyerAmount - Amount the buyer actually paid
 * @returns Amount organizer will receive
 * 
 * @example
 * const organizerAmount = calculateSettlementAmount(session.lockedRate, buyerAmount);
 * console.log("Organizer receives:", organizerAmount / 1e8);
 */
export function calculateSettlementAmount(
  lockedRate: LockedExchangeRate,
  buyerAmount: bigint
): bigint {
  const rate = lockedRate.exchangeRate.rate;
  return (buyerAmount * rate) / RATE_PRECISION;
}

/**
 * Check if a locked rate is still valid
 * 
 * @param lockedRate - The locked exchange rate
 * @returns true if lock is still valid
 */
export function isLockedRateValid(lockedRate: LockedExchangeRate): boolean {
  const now = Math.floor(Date.now() / 1000);
  const expirationTime = lockedRate.lockedAt + lockedRate.lockDurationSeconds;
  return now < expirationTime;
}

/**
 * Get time remaining on a locked rate (in seconds)
 * 
 * @param lockedRate - The locked exchange rate
 * @returns Seconds until lock expires, or 0 if already expired
 */
export function getLockedRateTimeRemaining(lockedRate: LockedExchangeRate): number {
  const now = Math.floor(Date.now() / 1000);
  const expirationTime = lockedRate.lockedAt + lockedRate.lockDurationSeconds;
  return Math.max(0, expirationTime - now);
}

/**
 * Format exchange rate for display
 * 
 * @param rate - Exchange rate (1e8 precision)
 * @param decimals - Decimal places for display (default: 2)
 * @returns Formatted rate string
 * 
 * @example
 * console.log(formatExchangeRate(100_000_000)); // "1.00"
 * console.log(formatExchangeRate(123_456_789)); // "1.23"
 */
export function formatExchangeRate(rate: bigint, decimals: number = 2): string {
  const rateNumber = Number(rate) / Number(RATE_PRECISION);
  return rateNumber.toFixed(decimals);
}

/**
 * Format currency amount for display
 * 
 * @param amount - Amount in base units
 * @param decimals - Decimal places (default: 2 for most fiat)
 * @returns Formatted amount string
 * 
 * @example
 * console.log(formatCurrencyAmount(100_500_000)); // "100.50"
 * console.log(formatCurrencyAmount(1_000_000, 8)); // "0.01000000"
 */
export function formatCurrencyAmount(amount: bigint, decimals: number = 2): string {
  const factor = BigInt(10 ** decimals);
  const wholePart = amount / factor;
  const fractionalPart = amount % factor;
  const fractionalStr = fractionalPart.toString().padStart(decimals, "0");
  return `${wholePart}.${fractionalStr}`;
}

// ═══════════════════════════════════════════════════════════════════════════
// INTERNAL HELPERS
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Generate a unique session ID
 */
function generateSessionId(): string {
  const timestamp = Date.now().toString(36);
  const random = Math.random().toString(36).substring(2, 8);
  return `checkout_${timestamp}_${random}`;
}

/**
 * Parse ExchangeRate from contract result
 * 
 * @param result - Contract result (would be actual parsed value from Soroban)
 */
function parseExchangeRateResult(result: any): ExchangeRate {
  // This would parse the actual Soroban contract result
  // For now, placeholder implementation
  return {
    sourceCurrency: result.source_currency,
    targetCurrency: result.target_currency,
    rate: BigInt(result.rate),
    timestamp: result.timestamp,
    validityDurationSeconds: result.validity_duration_seconds,
  };
}

/**
 * Parse ConversionResult from contract result
 */
function parseConversionResult(result: any): ConversionResult {
  return {
    sourceAmount: BigInt(result.source_amount),
    sourceCurrency: result.source_currency,
    targetAmount: BigInt(result.target_amount),
    targetCurrency: result.target_currency,
    rate: BigInt(result.rate),
    conversionTimestamp: result.conversion_timestamp,
  };
}

/**
 * Parse LockedExchangeRate from contract result
 */
function parseLockedExchangeRateResult(result: any): LockedExchangeRate {
  return {
    lockId: result.lock_id,
    exchangeRate: {
      sourceCurrency: result.exchange_rate.source_currency,
      targetCurrency: result.exchange_rate.target_currency,
      rate: BigInt(result.exchange_rate.rate),
      timestamp: result.exchange_rate.timestamp,
      validityDurationSeconds: result.exchange_rate.validity_duration_seconds,
    },
    lockedAt: result.locked_at,
    lockDurationSeconds: result.lock_duration_seconds,
    owner: result.owner,
  };
}

// ═══════════════════════════════════════════════════════════════════════════
// SUPPORTED CURRENCIES
// ═══════════════════════════════════════════════════════════════════════════

/**
 * List of supported fiat currencies
 */
export const SUPPORTED_FIAT_CURRENCIES = [
  { code: "USD", label: "US Dollar", symbol: "$" },
  { code: "EUR", label: "Euro", symbol: "€" },
  { code: "GBP", label: "British Pound", symbol: "£" },
  { code: "JPY", label: "Japanese Yen", symbol: "¥" },
  { code: "CHF", label: "Swiss Franc", symbol: "CHF" },
  { code: "CAD", label: "Canadian Dollar", symbol: "$" },
  { code: "AUD", label: "Australian Dollar", symbol: "$" },
  { code: "SGD", label: "Singapore Dollar", symbol: "$" },
];

/**
 * List of supported settlement currencies (Stellar assets)
 */
export const SUPPORTED_SETTLEMENT_CURRENCIES = [
  { code: "USDC", label: "USD Coin", decimals: 6 },
  { code: "XLM", label: "Stellar Lumens", decimals: 7 },
  { code: "BTC", label: "Bitcoin (wrapped)", decimals: 8 },
  { code: "ETH", label: "Ethereum (wrapped)", decimals: 8 },
];
