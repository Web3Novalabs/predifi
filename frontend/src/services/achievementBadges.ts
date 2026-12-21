/**
 * Achievement Badges Service
 * 
 * Client-side interface for minting soulbound NFT badges
 * tied to gamification milestones.
 */

import { Contract, nativeToScVal } from "@stellar/js-sdk";

// ═══════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════

export type MilestoneType =
  | "EventsAttended"
  | "LoyaltyPoints"
  | "TokensSpent"
  | "PoolsParticipated"
  | "CorrectPredictions"
  | "WinStreak"
  | "CommunityContributions"
  | "Custom";

export interface Milestone {
  milestoneId: string;
  name: string;
  description: string;
  milestoneType: MilestoneType;
  threshold: bigint;
  badgeImageUri: string;
  metadataUri: string;
  active: boolean;
  createdAt: number;
  expiresAt: number; // 0 = never expires
  admin: string;
  maxBadges: number; // 0 = unlimited
  badgesMinted: number;
}

export interface SoulboundProperties {
  nonTransferable: boolean;
  canRevoke: boolean;
  publiclyQueryable: boolean;
  rarityTier: number; // 0-3
}

export interface BadgeAttribute {
  name: string;
  value: string;
}

export interface BadgeMetadata {
  name: string;
  description: string;
  imageUri: string;
  rarity: number;
  attributes: BadgeAttribute[];
}

export interface AchievementBadge {
  badgeId: string;
  recipient: string;
  milestoneId: string;
  metadata: BadgeMetadata;
  soulboundProps: SoulboundProperties;
  mintedAt: number;
  expiresAt: number;
  isActive: boolean;
  revocationReason: string;
}

export interface MilestoneProgress {
  user: string;
  milestoneId: string;
  currentValue: bigint;
  alreadyEarned: boolean;
  lastUpdated: number;
}

export interface UserAchievementSummary {
  user: string;
  totalBadges: number;
  earnedMilestones: string[];
  inProgress: MilestoneProgress[];
  firstBadgeEarnedAt: number;
  lastBadgeEarnedAt: number;
}

export interface AchievementError {
  code: number;
  message: string;
}

// ═══════════════════════════════════════════════════════════════════════════
// ERROR CODES
// ═══════════════════════════════════════════════════════════════════════════

export const ACHIEVEMENT_ERROR_CODES = {
  MilestoneNotFound: 501,
  NotEligible: 502,
  AlreadyOwned: 503,
  BadgeNotFound: 504,
  InvalidMilestoneConfig: 505,
  AchievementSystemPaused: 506,
  ProgressNotFound: 507,
  InvalidBadgeMetadata: 508,
  BadgeExpiredOrInvalid: 509,
  MaxBadgesExceeded: 510,
  InvalidParameters: 511,
  AchievementAlreadyExists: 512,
  InsufficientPermissions: 513,
  RegistryFull: 514,
} as const;

// ═══════════════════════════════════════════════════════════════════════════
// CORE FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Check if a user is eligible to mint a specific achievement badge
 * 
 * @param contract - Soroban contract instance
 * @param userAddress - User to check eligibility for
 * @param milestoneId - Milestone to check
 * @param currentValue - User's current progress toward milestone
 * @returns Eligibility status and progress data
 * 
 * @example
 * const (eligible, progress) = await checkMilestoneEligibility(
 *   contract,
 *   userAddress,
 *   "frequent_attendee",
 *   10  // User attended 10 events
 * );
 * 
 * if (eligible) {
 *   console.log("User can mint badge!");
 * }
 */
export async function checkMilestoneEligibility(
  contract: Contract,
  userAddress: string,
  milestoneId: string,
  currentValue: bigint
): Promise<[boolean, MilestoneProgress]> {
  // Validate inputs
  if (!userAddress) {
    throw new Error("User address required");
  }

  if (!milestoneId || milestoneId.length > 256) {
    throw new Error("Invalid milestone ID");
  }

  if (currentValue < 0n) {
    throw new Error("Current value must be non-negative");
  }

  try {
    const result = await contract.invoke({
      method: "check_milestone_eligibility",
      args: [
        nativeToScVal(userAddress, { type: "address" }),
        nativeToScVal(milestoneId, { type: "string" }),
        nativeToScVal(currentValue, { type: "i128" }),
      ],
    });

    return parseEligibilityResult(result);
  } catch (error) {
    throw new Error(`Failed to check milestone eligibility: ${error}`);
  }
}

/**
 * Mint an achievement badge for an eligible user
 * 
 * Creates a soulbound NFT badge for a user who has reached a milestone.
 * 
 * @param contract - Soroban contract instance
 * @param userAddress - User receiving the badge
 * @param milestoneId - Associated milestone
 * @param issuerAddress - Address authorized to mint (usually admin)
 * @returns Minted badge details
 * 
 * @example
 * const badge = await mintAchievementBadge(
 *   contract,
 *   userAddress,
 *   "frequent_attendee",
 *   adminAddress
 * );
 * 
 * console.log(`Badge minted: ${badge.badgeId}`);
 * console.log(`Recipient: ${badge.recipient}`);
 */
export async function mintAchievementBadge(
  contract: Contract,
  userAddress: string,
  milestoneId: string,
  issuerAddress: string
): Promise<AchievementBadge> {
  // Validate inputs
  if (!userAddress) {
    throw new Error("User address required");
  }

  if (!milestoneId) {
    throw new Error("Milestone ID required");
  }

  if (!issuerAddress) {
    throw new Error("Issuer address required");
  }

  try {
    const result = await contract.invoke({
      method: "mint_achievement_badge",
      args: [
        nativeToScVal(userAddress, { type: "address" }),
        nativeToScVal(milestoneId, { type: "string" }),
        nativeToScVal(issuerAddress, { type: "address" }),
      ],
    });

    return parseBadgeResult(result);
  } catch (error) {
    throw new Error(`Failed to mint achievement badge: ${error}`);
  }
}

/**
 * Revoke an expired or invalid badge
 * 
 * @param contract - Soroban contract instance
 * @param badgeId - ID of badge to revoke
 * @param reason - Reason for revocation
 * @param issuerAddress - Address authorized to revoke
 * @returns Revoked badge details
 * 
 * @example
 * const revoked = await revokeExpiredBadge(
 *   contract,
 *   badgeId,
 *   "Milestone expired",
 *   adminAddress
 * );
 */
export async function revokeExpiredBadge(
  contract: Contract,
  badgeId: string,
  reason: string,
  issuerAddress: string
): Promise<AchievementBadge> {
  // Validate inputs
  if (!badgeId || badgeId.length > 256) {
    throw new Error("Invalid badge ID");
  }

  if (!reason || reason.length > 512) {
    throw new Error("Invalid revocation reason");
  }

  if (!issuerAddress) {
    throw new Error("Issuer address required");
  }

  try {
    const result = await contract.invoke({
      method: "revoke_expired_badge",
      args: [
        nativeToScVal(badgeId, { type: "string" }),
        nativeToScVal(reason, { type: "string" }),
        nativeToScVal(issuerAddress, { type: "address" }),
      ],
    });

    return parseBadgeResult(result);
  } catch (error) {
    throw new Error(`Failed to revoke badge: ${error}`);
  }
}

// ═══════════════════════════════════════════════════════════════════════════
// QUERY FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Get a user's achievement summary
 * 
 * @param contract - Soroban contract instance
 * @param userAddress - User to query
 * @returns User's badges and progress
 */
export async function getUserAchievementSummary(
  contract: Contract,
  userAddress: string
): Promise<UserAchievementSummary> {
  if (!userAddress) {
    throw new Error("User address required");
  }

  try {
    const result = await contract.invoke({
      method: "get_user_achievement_summary",
      args: [nativeToScVal(userAddress, { type: "address" })],
    });

    return parseSummaryResult(result);
  } catch (error) {
    throw new Error(`Failed to get achievement summary: ${error}`);
  }
}

/**
 * Check if a user owns a specific badge
 * 
 * @param contract - Soroban contract instance
 * @param userAddress - User to check
 * @param milestoneId - Milestone to check
 * @returns Whether user owns the badge
 */
export async function checkUserOwnesBadge(
  contract: Contract,
  userAddress: string,
  milestoneId: string
): Promise<boolean> {
  if (!userAddress) {
    throw new Error("User address required");
  }

  if (!milestoneId) {
    throw new Error("Milestone ID required");
  }

  try {
    const result = await contract.invoke({
      method: "check_user_owns_badge",
      args: [
        nativeToScVal(userAddress, { type: "address" }),
        nativeToScVal(milestoneId, { type: "string" }),
      ],
    });

    return Boolean(result);
  } catch (error) {
    throw new Error(`Failed to check badge ownership: ${error}`);
  }
}

// ═══════════════════════════════════════════════════════════════════════════
// HELPER FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Check if a badge is active/valid
 * 
 * @param badge - Badge to check
 * @returns Whether badge is currently active
 */
export function isBadgeActive(badge: AchievementBadge): boolean {
  if (!badge.isActive) {
    return false;
  }

  // Check expiration
  if (badge.expiresAt > 0) {
    const now = Math.floor(Date.now() / 1000);
    if (now >= badge.expiresAt) {
      return false;
    }
  }

  return true;
}

/**
 * Calculate time until badge expires
 * 
 * @param badge - Badge to check
 * @returns Seconds until expiration (0 if no expiration or already expired)
 */
export function getTimeUntilExpiration(badge: AchievementBadge): number {
  if (badge.expiresAt === 0) {
    return 0; // Never expires
  }

  const now = Math.floor(Date.now() / 1000);
  const secondsUntil = badge.expiresAt - now;

  return Math.max(0, secondsUntil);
}

/**
 * Format badge for display
 * 
 * @param badge - Badge to format
 * @returns Formatted badge string
 */
export function formatBadge(badge: AchievementBadge): string {
  return `${badge.metadata.name} (${badge.badgeId})`;
}

/**
 * Calculate badge rarity label
 * 
 * @param rarityTier - Rarity tier (0-3)
 * @returns Human-readable rarity label
 */
export function getRarityLabel(rarityTier: number): string {
  switch (rarityTier) {
    case 0:
      return "Common";
    case 1:
      return "Rare";
    case 2:
      return "Epic";
    case 3:
      return "Legendary";
    default:
      return "Unknown";
  }
}

/**
 * Validate milestone threshold
 * 
 * @param threshold - Threshold value
 * @param milestoneType - Type of milestone
 * @returns Error message if invalid, undefined if valid
 */
export function validateMilestoneThreshold(
  threshold: bigint,
  milestoneType: MilestoneType
): string | undefined {
  if (threshold <= 0n) {
    return "Threshold must be positive";
  }

  // Type-specific validation
  switch (milestoneType) {
    case "EventsAttended":
      if (threshold > 1000n) {
        return "Events attended threshold too high";
      }
      break;
    case "LoyaltyPoints":
      if (threshold > 1_000_000n) {
        return "Loyalty points threshold too high";
      }
      break;
    case "TokensSpent":
      if (threshold > 100_000_000n) {
        return "Tokens spent threshold too high";
      }
      break;
  }

  return undefined;
}

// ═══════════════════════════════════════════════════════════════════════════
// MILESTONE TEMPLATES
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Common milestone presets
 */
export const MILESTONE_PRESETS = {
  // Events
  EVENTS_10: {
    name: "Event Enthusiast",
    description: "Attended 10 events",
    threshold: 10n,
    type: "EventsAttended" as MilestoneType,
  },
  EVENTS_25: {
    name: "Event Master",
    description: "Attended 25 events",
    threshold: 25n,
    type: "EventsAttended" as MilestoneType,
  },
  EVENTS_50: {
    name: "Event Legend",
    description: "Attended 50 events",
    threshold: 50n,
    type: "EventsAttended" as MilestoneType,
  },

  // Loyalty Points
  LOYALTY_1000: {
    name: "Loyal Supporter",
    description: "Earned 1000 loyalty points",
    threshold: 1000n,
    type: "LoyaltyPoints" as MilestoneType,
  },
  LOYALTY_5000: {
    name: "Loyalty Master",
    description: "Earned 5000 loyalty points",
    threshold: 5000n,
    type: "LoyaltyPoints" as MilestoneType,
  },
  LOYALTY_10000: {
    name: "Loyalty Legend",
    description: "Earned 10000 loyalty points",
    threshold: 10000n,
    type: "LoyaltyPoints" as MilestoneType,
  },

  // Tokens Spent
  SPENT_1000: {
    name: "Big Spender",
    description: "Spent 1000 tokens",
    threshold: 1000n,
    type: "TokensSpent" as MilestoneType,
  },
  SPENT_10000: {
    name: "Mega Spender",
    description: "Spent 10000 tokens",
    threshold: 10000n,
    type: "TokensSpent" as MilestoneType,
  },

  // Correct Predictions
  PREDICTIONS_100: {
    name: "Prediction Expert",
    description: "Made 100 correct predictions",
    threshold: 100n,
    type: "CorrectPredictions" as MilestoneType,
  },
  PREDICTIONS_500: {
    name: "Prediction Master",
    description: "Made 500 correct predictions",
    threshold: 500n,
    type: "CorrectPredictions" as MilestoneType,
  },
};

// ═══════════════════════════════════════════════════════════════════════════
// PARSING HELPERS
// ═══════════════════════════════════════════════════════════════════════════

function parseEligibilityResult(result: any): [boolean, MilestoneProgress] {
  return [
    Boolean(result[0]),
    {
      user: result[1].user,
      milestoneId: result[1].milestone_id,
      currentValue: BigInt(result[1].current_value),
      alreadyEarned: Boolean(result[1].already_earned),
      lastUpdated: result[1].last_updated,
    },
  ];
}

function parseBadgeResult(result: any): AchievementBadge {
  return {
    badgeId: result.badge_id,
    recipient: result.recipient,
    milestoneId: result.milestone_id,
    metadata: {
      name: result.metadata.name,
      description: result.metadata.description,
      imageUri: result.metadata.image_uri,
      rarity: result.metadata.rarity,
      attributes: result.metadata.attributes.map((a: any) => ({
        name: a.name,
        value: a.value,
      })),
    },
    soulboundProps: {
      nonTransferable: Boolean(result.soulbound_props.non_transferable),
      canRevoke: Boolean(result.soulbound_props.can_revoke),
      publiclyQueryable: Boolean(result.soulbound_props.publicly_queryable),
      rarityTier: result.soulbound_props.rarity_tier,
    },
    mintedAt: result.minted_at,
    expiresAt: result.expires_at,
    isActive: Boolean(result.is_active),
    revocationReason: result.revocation_reason,
  };
}

function parseSummaryResult(result: any): UserAchievementSummary {
  return {
    user: result.user,
    totalBadges: result.total_badges,
    earnedMilestones: result.earned_milestones,
    inProgress: result.in_progress.map((p: any) => ({
      user: p.user,
      milestoneId: p.milestone_id,
      currentValue: BigInt(p.current_value),
      alreadyEarned: Boolean(p.already_earned),
      lastUpdated: p.last_updated,
    })),
    firstBadgeEarnedAt: result.first_badge_earned_at,
    lastBadgeEarnedAt: result.last_badge_earned_at,
  };
}
