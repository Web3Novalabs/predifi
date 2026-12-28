/**
 * Royalty Distribution Service
 * 
 * Client-side interface for managing and distributing ticket revenue
 * across multiple artist wallets with configurable percentage splits.
 */

import { Contract, nativeToScVal, Address } from "@stellar/js-sdk";

// ═══════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════

export interface RoyaltySplitRecipient {
  address: string; // Stellar address
  percentageBps: number; // Basis points (100 = 1%, 10000 = 100%)
}

export interface RoyaltySplitConfig {
  entityId: string;
  entityType: string;
  recipients: RoyaltySplitRecipient[];
  createdAt: number;
  updatedAt: number;
  admin: string;
}

export interface RoyaltyDistributionRecord {
  distributionId: string;
  entityId: string;
  totalAmount: bigint;
  recipient: string;
  recipientAmount: bigint;
  percentageBps: number;
  token: string;
  distributedAt: number;
  transactionRef: string;
}

export interface RecipientRoyaltySummary {
  recipient: string;
  totalDistributed: bigint;
  distributionCount: number;
  lastDistributedAt: number;
  token: string;
}

export interface EntityRoyaltyStats {
  entityId: string;
  totalDistributed: bigint;
  distributionCount: number;
  token: string;
  firstDistributedAt: number;
  lastDistributedAt: number;
}

export interface RoyaltyError {
  code: number;
  message: string;
}

// ═══════════════════════════════════════════════════════════════════════════
// ERROR TYPES
// ═══════════════════════════════════════════════════════════════════════════

export const ROYALTY_ERROR_CODES = {
  InvalidRoyaltyPercentage: 401,
  InvalidRecipient: 402,
  RoyaltyConfigNotFound: 403,
  RecipientNotFound: 404,
  InsufficientBalance: 405,
  InvalidDistributionAmount: 406,
  NoRecipients: 407,
  DistributionInProgress: 408,
  InvalidRecipientPercentage: 409,
  TooManyRecipients: 410,
  LedgerEntryNotFound: 411,
  InvalidPagination: 412,
  PartialDistributionFailure: 413,
} as const;

// ═══════════════════════════════════════════════════════════════════════════
// CONFIGURATION MANAGEMENT
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Set up or update royalty splits for an entity
 * 
 * Configures how revenue should be distributed among recipients.
 * All percentages must sum to exactly 10000 (100%).
 * 
 * @param contract - Soroban contract instance
 * @param entityId - Unique identifier for the entity (pool_id, ticket_id, etc.)
 * @param entityType - Type of entity ("pool", "ticket", "event", etc.)
 * @param recipients - List of recipients with percentage splits
 * @param adminAddress - Address that has permission to modify configuration
 * @returns Royalty split configuration
 * 
 * @example
 * const config = await setRoyaltySplits(
 *   contract,
 *   "pool_123",
 *   "pool",
 *   [
 *     { address: artist1, percentageBps: 6000 }, // 60%
 *     { address: artist2, percentageBps: 4000 }, // 40%
 *   ],
 *   adminAddress
 * );
 */
export async function setRoyaltySplits(
  contract: Contract,
  entityId: string,
  entityType: string,
  recipients: RoyaltySplitRecipient[],
  adminAddress: string
): Promise<RoyaltySplitConfig> {
  // Validate inputs
  if (!entityId || entityId.length > 256) {
    throw new Error("Entity ID must be 1-256 characters");
  }

  if (!entityType || entityType.length > 50) {
    throw new Error("Entity type must be 1-50 characters");
  }

  if (!recipients || recipients.length === 0) {
    throw new Error("Must provide at least one recipient");
  }

  if (recipients.length > 100) {
    throw new Error("Maximum 100 recipients allowed");
  }

  // Validate percentages sum to exactly 10000
  const totalPercentage = recipients.reduce((sum, r) => sum + r.percentageBps, 0);
  if (totalPercentage !== 10000) {
    throw new Error(
      `Percentages must sum to 10000 (100%), got ${totalPercentage}`
    );
  }

  // Validate each percentage is between 1 and 10000
  for (const recipient of recipients) {
    if (recipient.percentageBps <= 0 || recipient.percentageBps > 10000) {
      throw new Error(
        `Percentage for ${recipient.address} must be between 1 and 10000`
      );
    }
  }

  // Validate no duplicate recipients
  const addressSet = new Set(recipients.map(r => r.address));
  if (addressSet.size !== recipients.length) {
    throw new Error("Duplicate recipients not allowed");
  }

  try {
    const result = await contract.invoke({
      method: "set_royalty_splits",
      args: [
        nativeToScVal(entityId, { type: "string" }),
        nativeToScVal(entityType, { type: "string" }),
        nativeToScVal(recipients, { type: "vec" }), // Will serialize vector of recipients
        nativeToScVal(adminAddress, { type: "address" }),
      ],
    });

    return parseRoyaltySplitConfigResult(result);
  } catch (error) {
    throw new Error(`Failed to set royalty splits: ${error}`);
  }
}

/**
 * Update an existing royalty split configuration
 * 
 * Modifies the recipients and their percentage splits for an entity.
 * Only the admin can update an existing configuration.
 * 
 * @param contract - Soroban contract instance
 * @param entityId - Entity to update
 * @param recipients - New list of recipients
 * @param adminAddress - Admin address
 * @returns Updated configuration
 */
export async function updateRoyaltySplits(
  contract: Contract,
  entityId: string,
  recipients: RoyaltySplitRecipient[],
  adminAddress: string
): Promise<RoyaltySplitConfig> {
  // For now, re-use setRoyaltySplits (in production, might have separate update logic)
  // We'd need to know the entity_type from the existing config
  
  throw new Error("Use setRoyaltySplits with updated recipients");
}

// ═══════════════════════════════════════════════════════════════════════════
// DISTRIBUTION
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Distribute revenue to all recipients according to configured splits
 * 
 * Calculates and distributes the specified amount to each recipient
 * based on their configured percentage.
 * 
 * @param contract - Soroban contract instance
 * @param entityId - Entity being distributed
 * @param totalAmount - Total amount to distribute
 * @param tokenAddress - Token contract to use for distribution
 * @param payerAddress - Address that pays for the distribution
 * @returns Array of distribution records (one per recipient)
 * 
 * @example
 * const records = await distributeRoyalties(
 *   contract,
 *   "pool_123",
 *   1_000_000n, // Distribute 1 million tokens
 *   usdcAddress,
 *   poolCreatorAddress
 * );
 * 
 * for (const record of records) {
 *   console.log(`Sent ${record.recipientAmount} to ${record.recipient}`);
 * }
 */
export async function distributeRoyalties(
  contract: Contract,
  entityId: string,
  totalAmount: bigint,
  tokenAddress: string,
  payerAddress: string
): Promise<RoyaltyDistributionRecord[]> {
  // Validate inputs
  if (!entityId) {
    throw new Error("Entity ID is required");
  }

  if (totalAmount <= 0n) {
    throw new Error("Total amount must be positive");
  }

  if (!tokenAddress) {
    throw new Error("Token address is required");
  }

  if (!payerAddress) {
    throw new Error("Payer address is required");
  }

  try {
    const result = await contract.invoke({
      method: "distribute_royalties",
      args: [
        nativeToScVal(entityId, { type: "string" }),
        nativeToScVal(totalAmount, { type: "i128" }),
        nativeToScVal(tokenAddress, { type: "address" }),
        nativeToScVal(payerAddress, { type: "address" }),
      ],
    });

    return parseDistributionRecordsResult(result);
  } catch (error) {
    throw new Error(`Failed to distribute royalties: ${error}`);
  }
}

/**
 * Batch distribute to multiple pools/entities in one transaction
 * 
 * @param contract - Soroban contract instance
 * @param distributions - Array of distribution specifications
 * @param payerAddress - Address that pays for the distributions
 * @returns Array of all distribution records
 */
export async function batchDistributeRoyalties(
  contract: Contract,
  distributions: Array<{
    entityId: string;
    amount: bigint;
    token: string;
  }>,
  payerAddress: string
): Promise<RoyaltyDistributionRecord[]> {
  const allRecords: RoyaltyDistributionRecord[] = [];

  for (const distribution of distributions) {
    const records = await distributeRoyalties(
      contract,
      distribution.entityId,
      distribution.amount,
      distribution.token,
      payerAddress
    );
    allRecords.push(...records);
  }

  return allRecords;
}

// ═══════════════════════════════════════════════════════════════════════════
// QUERIES
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Query royalty distribution ledger for an entity
 * 
 * Retrieves historical distribution records with pagination support.
 * 
 * @param contract - Soroban contract instance
 * @param entityId - Entity to query
 * @param offset - Start position (default: 0)
 * @param limit - Maximum records to return (default: 50, max: 1000)
 * @returns Array of distribution records
 * 
 * @example
 * const records = await queryRoyaltyLedger(contract, "pool_123", 0, 50);
 * console.log(`Found ${records.length} distribution records`);
 */
export async function queryRoyaltyLedger(
  contract: Contract,
  entityId: string,
  offset: number = 0,
  limit: number = 50
): Promise<RoyaltyDistributionRecord[]> {
  // Validate pagination
  if (offset < 0) {
    throw new Error("Offset must be non-negative");
  }

  if (limit <= 0 || limit > 1000) {
    throw new Error("Limit must be between 1 and 1000");
  }

  if (!entityId) {
    throw new Error("Entity ID is required");
  }

  try {
    const result = await contract.invoke({
      method: "query_royalty_ledger",
      args: [
        nativeToScVal(entityId, { type: "string" }),
        nativeToScVal(offset, { type: "u32" }),
        nativeToScVal(limit, { type: "u32" }),
      ],
    });

    return parseDistributionRecordsResult(result);
  } catch (error) {
    throw new Error(`Failed to query royalty ledger: ${error}`);
  }
}

/**
 * Get total royalties distributed to a specific recipient
 * 
 * @param contract - Soroban contract instance
 * @param recipientAddress - Recipient to query
 * @param tokenAddress - Token to filter by
 * @returns Summary of recipient's earnings
 * 
 * @example
 * const summary = await queryRecipientRoyalties(
 *   contract,
 *   artistAddress,
 *   usdcAddress
 * );
 * console.log(`Artist has earned: ${summary.totalDistributed}`);
 */
export async function queryRecipientRoyalties(
  contract: Contract,
  recipientAddress: string,
  tokenAddress: string
): Promise<RecipientRoyaltySummary> {
  if (!recipientAddress) {
    throw new Error("Recipient address is required");
  }

  if (!tokenAddress) {
    throw new Error("Token address is required");
  }

  try {
    const result = await contract.invoke({
      method: "query_recipient_royalties",
      args: [
        nativeToScVal(recipientAddress, { type: "address" }),
        nativeToScVal(tokenAddress, { type: "address" }),
      ],
    });

    return parseRecipientRoyaltySummaryResult(result);
  } catch (error) {
    throw new Error(`Failed to query recipient royalties: ${error}`);
  }
}

/**
 * Get statistics about an entity's total distributions
 * 
 * @param contract - Soroban contract instance
 * @param entityId - Entity to query
 * @param tokenAddress - Token to filter by
 * @returns Statistics about entity's distributions
 * 
 * @example
 * const stats = await queryEntityRoyaltyStats(contract, "pool_123", usdcAddress);
 * console.log(`Total distributed: ${stats.totalDistributed}`);
 * console.log(`Distribution count: ${stats.distributionCount}`);
 */
export async function queryEntityRoyaltyStats(
  contract: Contract,
  entityId: string,
  tokenAddress: string
): Promise<EntityRoyaltyStats> {
  if (!entityId) {
    throw new Error("Entity ID is required");
  }

  if (!tokenAddress) {
    throw new Error("Token address is required");
  }

  try {
    const result = await contract.invoke({
      method: "query_entity_royalty_stats",
      args: [
        nativeToScVal(entityId, { type: "string" }),
        nativeToScVal(tokenAddress, { type: "address" }),
      ],
    });

    return parseEntityRoyaltyStatsResult(result);
  } catch (error) {
    throw new Error(`Failed to query entity royalty stats: ${error}`);
  }
}

// ═══════════════════════════════════════════════════════════════════════════
// HELPERS
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Calculate what a recipient would receive from a distribution
 * 
 * @param totalAmount - Total amount being distributed
 * @param percentageBps - Recipient's percentage in basis points
 * @returns Amount recipient would receive
 * 
 * @example
 * const share = calculateRecipientShare(1_000_000n, 5000); // 50%
 * // Returns: 500_000n
 */
export function calculateRecipientShare(
  totalAmount: bigint,
  percentageBps: number
): bigint {
  if (totalAmount <= 0n) {
    return 0n;
  }

  if (percentageBps <= 0 || percentageBps > 10000) {
    throw new Error("Percentage must be between 1 and 10000 basis points");
  }

  return (totalAmount * BigInt(percentageBps)) / BigInt(10000);
}

/**
 * Calculate total amount that would be distributed
 * considering rounding
 * 
 * @param totalAmount - Total amount to distribute
 * @param splits - Array of percentage splits
 * @returns Total amount that would actually be distributed
 */
export function calculateTotalDistributed(
  totalAmount: bigint,
  splits: number[]
): bigint {
  let total = 0n;
  for (const percentageBps of splits) {
    total += calculateRecipientShare(totalAmount, percentageBps);
  }
  return total;
}

/**
 * Calculate rounding loss from a distribution
 * 
 * @param totalAmount - Total amount being distributed
 * @param splits - Array of percentage splits
 * @returns Amount lost to rounding
 */
export function calculateRoundingLoss(
  totalAmount: bigint,
  splits: number[]
): bigint {
  const distributed = calculateTotalDistributed(totalAmount, splits);
  return totalAmount - distributed;
}

/**
 * Validate royalty split configuration
 * 
 * @param recipients - Recipients to validate
 * @returns Error message if invalid, undefined if valid
 */
export function validateRoyaltySplits(
  recipients: RoyaltySplitRecipient[]
): string | undefined {
  if (!recipients || recipients.length === 0) {
    return "Must provide at least one recipient";
  }

  if (recipients.length > 100) {
    return "Maximum 100 recipients allowed";
  }

  // Check for duplicates
  const addresses = new Set<string>();
  for (const recipient of recipients) {
    if (addresses.has(recipient.address)) {
      return `Duplicate recipient: ${recipient.address}`;
    }
    addresses.add(recipient.address);

    // Validate percentage
    if (recipient.percentageBps <= 0 || recipient.percentageBps > 10000) {
      return `Invalid percentage for ${recipient.address}: ${recipient.percentageBps}`;
    }
  }

  // Check total equals 10000
  const total = recipients.reduce((sum, r) => sum + r.percentageBps, 0);
  if (total !== 10000) {
    return `Percentages must sum to 10000, got ${total}`;
  }

  return undefined;
}

/**
 * Format BPS percentage to human-readable percentage
 * 
 * @param bps - Basis points value
 * @returns Formatted percentage string
 * 
 * @example
 * formatPercentage(5000); // "50.00%"
 * formatPercentage(1000); // "10.00%"
 * formatPercentage(100);  // "1.00%"
 */
export function formatPercentage(bps: number): string {
  const percentage = (bps / 100).toFixed(2);
  return `${percentage}%`;
}

/**
 * Format amount for display
 * 
 * @param amount - Amount in base units
 * @param decimals - Number of decimals to display
 * @returns Formatted amount string
 */
export function formatAmount(amount: bigint, decimals: number = 2): string {
  const factor = BigInt(10 ** decimals);
  const wholePart = amount / factor;
  const fractionalPart = amount % factor;
  const fractionalStr = fractionalPart.toString().padStart(decimals, "0");
  return `${wholePart}.${fractionalStr}`;
}

// ═══════════════════════════════════════════════════════════════════════════
// PARSING HELPERS
// ═══════════════════════════════════════════════════════════════════════════

function parseRoyaltySplitConfigResult(result: any): RoyaltySplitConfig {
  return {
    entityId: result.entity_id,
    entityType: result.entity_type,
    recipients: result.recipients.map((r: any) => ({
      address: r.address,
      percentageBps: r.percentage_bps,
    })),
    createdAt: result.created_at,
    updatedAt: result.updated_at,
    admin: result.admin,
  };
}

function parseDistributionRecordsResult(
  result: any
): RoyaltyDistributionRecord[] {
  if (Array.isArray(result)) {
    return result.map((r) => ({
      distributionId: r.distribution_id,
      entityId: r.entity_id,
      totalAmount: BigInt(r.total_amount),
      recipient: r.recipient,
      recipientAmount: BigInt(r.recipient_amount),
      percentageBps: r.percentage_bps,
      token: r.token,
      distributedAt: r.distributed_at,
      transactionRef: r.transaction_ref,
    }));
  }
  return [];
}

function parseRecipientRoyaltySummaryResult(
  result: any
): RecipientRoyaltySummary {
  return {
    recipient: result.recipient,
    totalDistributed: BigInt(result.total_distributed),
    distributionCount: result.distribution_count,
    lastDistributedAt: result.last_distribution_at,
    token: result.token,
  };
}

function parseEntityRoyaltyStatsResult(result: any): EntityRoyaltyStats {
  return {
    entityId: result.entity_id,
    totalDistributed: BigInt(result.total_distributed),
    distributionCount: result.distribution_count,
    token: result.token,
    firstDistributedAt: result.first_distribution_at,
    lastDistributedAt: result.last_distribution_at,
  };
}

// ═══════════════════════════════════════════════════════════════════════════
// SUPPORTED CONFIGURATIONS
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Common royalty split presets
 */
export const ROYALTY_PRESETS = {
  // Single artist (100%)
  SINGLE_ARTIST: (artistAddress: string): RoyaltySplitRecipient[] => [
    { address: artistAddress, percentageBps: 10000 },
  ],

  // 50/50 split
  EQUAL_TWO: (
    address1: string,
    address2: string
  ): RoyaltySplitRecipient[] => [
    { address: address1, percentageBps: 5000 },
    { address: address2, percentageBps: 5000 },
  ],

  // Three equal split (with rounding)
  EQUAL_THREE: (
    address1: string,
    address2: string,
    address3: string
  ): RoyaltySplitRecipient[] => [
    { address: address1, percentageBps: 3333 },
    { address: address2, percentageBps: 3333 },
    { address: address3, percentageBps: 3334 }, // Gets remainder
  ],

  // Producer and artist (20/80)
  PRODUCER_ARTIST: (
    producerAddress: string,
    artistAddress: string
  ): RoyaltySplitRecipient[] => [
    { address: producerAddress, percentageBps: 2000 },
    { address: artistAddress, percentageBps: 8000 },
  ],

  // Label, producer, and artist (10/20/70)
  LABEL_PRODUCER_ARTIST: (
    labelAddress: string,
    producerAddress: string,
    artistAddress: string
  ): RoyaltySplitRecipient[] => [
    { address: labelAddress, percentageBps: 1000 },
    { address: producerAddress, percentageBps: 2000 },
    { address: artistAddress, percentageBps: 7000 },
  ],
};
