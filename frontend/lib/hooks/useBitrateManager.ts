/**
 * Adaptive Bitrate Streaming Hook
 *
 * Provides automatic bandwidth detection and bitrate tier management for video
 * streaming in prediction pools. Automatically adjusts video quality based on
 * viewer connection while allowing manual quality overrides.
 *
 * Features:
 * - Automatic bandwidth estimation via downloading test files
 * - Buffering event tracking for quality degradation signals
 * - Manual quality override with tier selection
 * - Quality metrics reporting via callback
 */

import { useCallback, useEffect, useRef, useState } from "react";

/**
 * Bitrate tiers for adaptive streaming.
 */
export enum BitrateTier {
  LOW = "low",      // ~300-600 Kbps (240p-360p)
  MEDIUM = "medium", // ~600-1500 Kbps (480p)
  HIGH = "high",    // ~1500-3000 Kbps (720p)
  ULTRA = "ultra",  // ~3000+ Kbps (1080p+)
}

/**
 * Current streaming state and metrics.
 */
export interface StreamingState {
  /**
   * Currently selected bitrate tier.
   */
  currentTier: BitrateTier;

  /**
   * Whether manual override is active (user selected quality).
   */
  isManualOverride: boolean;

  /**
   * Estimated bandwidth in Kbps.
   */
  estimatedBandwidthKbps: number | null;

  /**
   * Buffer health indicators.
   */
  bufferEvents: {
    /**
     * Number of buffering events in the last window.
     */
    recentBufferingCount: number;

    /**
     * Average buffer duration in ms.
     */
    averageBufferDurationMs: number | null;

    /**
     * Total buffering events since start.
     */
    totalCount: number;
  };
}

/**
 * Configuration for bitrate manager.
 */
export interface BitrateManagerOptions {
  /**
   * URL for test file download to measure bandwidth.
   * Should be a small static file (~100KB-500KB).
   */
  testFileUrl?: string;

  /**
   * Thresholds for tier selection (in Kbps).
   */
  tierThresholds?: Partial<Record<BitrateTier, number>>;

  /**
   * Time window for buffering analysis (seconds).
   */
  bufferAnalysisWindow?: number;

  /**
   * Maximum buffer events before automatic degradation.
   */
  maxBufferingBeforeDegradation?: number;

  /**
   * Callback for metrics reporting.
   */
  onMetrics?: (state: StreamingState) => void;
}

/**
 * Results from bandwidth measurement.
 */
interface BandwidthMeasurement {
  /**
   * Estimated bandwidth in Kbps.
   */
  bandwidthKbps: number;

  /**
   * Download duration in milliseconds.
   */
  durationMs: number;

  /**
   * Bytes downloaded.
   */
  bytesDownloaded: number;
}

/**
 * Buffering event.
 */
interface BufferingEvent {
  /**
   * Timestamp when buffering started.
   */
  startTime: number;

  /**
   * Duration in milliseconds (null if still buffering).
   */
  durationMs: number | null;
}

/**
 * Adaptive bitrate streaming hook.
 *
 * Automatically detects viewer bandwidth and adjusts video quality.
 * Provides manual override controls and buffering event tracking.
 *
 * @example
 * ```ts
 * const { currentTier, estimatedBandwidthKbps, switchBitrateTier, reportBufferingEvent } =
 *   useBitrateManager({
 *     testFileUrl: "/api/stream/test.bin",
 *     onMetrics: (state) => console.log(state),
 *   });
 *
 * return (
 *   <video
 *     src={getStreamUrl(currentTier)}
 *     onWaiting={() => reportBufferingEvent(true)}
 *     onPlaying={() => reportBufferingEvent(false)}
 *   />
 * );
 * ```
 */
export function useBitrateManager(
  options: BitrateManagerOptions = {},
): {
  /**
   * Current streaming state and metrics.
   */
  state: StreamingState;

  /**
   * Switch to a specific bitrate tier (manual override).
   *
   * @param tier - Target bitrate tier.
   */
  switchBitrateTier: (tier: BitrateTier) => void;

  /**
   * Report a buffering event for quality analysis.
   *
   * @param isBuffering - Whether buffering is currently occurring.
   * @param durationMs - Optional duration in milliseconds.
   */
  reportBufferingEvent: (isBuffering: boolean, durationMs?: number) => void;

  /**
   * Get recommended bitrate tier based on current bandwidth.
   */
  getRecommendedTier: () => BitrateTier;

  /**
   * Get current bandwidth estimate in Kbps.
   */
  getEstimatedBandwidthKbps: () => number | null;

  /**
   * Get current bitrate tier.
   */
  getCurrentTier: () => BitrateTier;

  /**
   * Reset to automatic mode (removes manual override).
   */
  resetToAutomatic: () => void;
} {
  const {
    testFileUrl = "/api/stream/test.bin",
    tierThresholds = {
      [BitrateTier.LOW]: 300,
      [BitrateTier.MEDIUM]: 800,
      [BitrateTier.HIGH]: 1800,
      [BitrateTier.ULTRA]: 3000,
    },
    bufferAnalysisWindow = 30,
    maxBufferingBeforeDegradation = 3,
    onMetrics,
  } = options;

  // State
  const [currentTier, setCurrentTier] = useState<BitrateTier>(BitrateTier.MEDIUM);
  const [isManualOverride, setIsManualOverride] = useState(false);
  const [estimatedBandwidthKbps, setEstimatedBandwidthKbps] = useState<number | null>(null);
  const [bufferEvents, setBufferEvents] = useState<BufferingEvent[]>([]);

  // Refs for tracking
  const bufferingStartTimeRef = useRef<number | null>(null);
  const measurementTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const lastBandwidthMeasurementRef = useRef<number>(0);
  const bufferEventsRef = useRef<BufferingEvent[]>([]);
  const metricsCallbackRef = useRef(onMetrics);

  // Update callback ref
  useEffect(() => {
    metricsCallbackRef.current = onMetrics;
  }, [onMetrics]);

  /**
   * Measure viewer bandwidth using HTTP download.
   */
  const measureBandwidth = useCallback(async (): Promise<BandwidthMeasurement> => {
    const testFileSize = 102400; // 100KB test file
    const startTime = performance.now();

    try {
      const response = await fetch(`${testFileUrl}?t=${Date.now()}`, {
        method: "GET",
        cache: "no-store",
      });

      if (!response.ok || !response.body) {
        throw new Error("Failed to download test file");
      }

      // Read the response body
      const reader = response.body.getReader();
      let receivedBytes = 0;

      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        receivedBytes += value.length;
      }

      const endTime = performance.now();
      const durationSeconds = (endTime - startTime) / 1000;
      const bandwidthKbps = (receivedBytes * 8) / durationSeconds / 1000;

      return {
        bandwidthKbps,
        durationMs: endTime - startTime,
        bytesDownloaded: receivedBytes,
      };
    } catch (error) {
      console.error("Bandwidth measurement failed:", error);
      throw error;
    }
  }, [testFileUrl]);

  /**
   * Perform bandwidth estimation.
   */
  const detectViewerBandwidth = useCallback(async (): Promise<void> => {
    // Throttle measurements (minimum 30 seconds between)
    const now = Date.now();
    if (now - lastBandwidthMeasurementRef.current < 30000 && estimatedBandwidthKbps !== null) {
      return;
    }

    try {
      const measurement = await measureBandwidth();
      setEstimatedBandwidthKbps(measurement.bandwidthKbps);
      lastBandwidthMeasurementRef.current = now;

      // Automatically adjust tier if not in manual mode
      if (!isManualOverride) {
        const recommended = getTierForBandwidth(measurement.bandwidthKbps);
        if (recommended !== currentTier) {
          setCurrentTier(recommended);
        }
      }
    } catch (error) {
      console.warn("Failed to measure bandwidth, using fallback:", error);
    }
  }, [measureBandwidth, estimatedBandwidthKbps, isManualOverride, currentTier]);

  /**
   * Get recommended tier based on bandwidth.
   */
  const getTierForBandwidth = useCallback(
    (bandwidthKbps: number): BitrateTier => {
      const thresholds = tierThresholds as Record<BitrateTier, number>;

      if (bandwidthKbps >= thresholds[BitrateTier.ULTRA]) {
        return BitrateTier.ULTRA;
      }
      if (bandwidthKbps >= thresholds[BitrateTier.HIGH]) {
        return BitrateTier.HIGH;
      }
      if (bandwidthKbps >= thresholds[BitrateTier.MEDIUM]) {
        return BitrateTier.MEDIUM;
      }
      return BitrateTier.LOW;
    },
    [tierThresholds],
  );

  /**
   * Get recommended tier for current bandwidth.
   */
  const getRecommendedTier = useCallback((): BitrateTier => {
    if (estimatedBandwidthKbps !== null) {
      return getTierForBandwidth(estimatedBandwidthKbps);
    }
    return BitrateTier.MEDIUM; // Default fallback
  }, [estimatedBandwidthKbps, getTierForBandwidth]);

  /**
   * Switch to a specific bitrate tier (manual override).
   */
  const switchBitrateTier = useCallback((tier: BitrateTier): void => {
    setCurrentTier(tier);
    setIsManualOverride(true);
  }, []);

  /**
   * Report a buffering event.
   */
  const reportBufferingEvent = useCallback(
    (isBuffering: boolean, durationMs?: number): void => {
      const now = Date.now();

      if (isBuffering && bufferingStartTimeRef.current === null) {
        // Start buffering event
        bufferingStartTimeRef.current = now;
      } else if (!isBuffering && bufferingStartTimeRef.current !== null) {
        // End buffering event
        const bufferDuration = durationMs ?? (now - bufferingStartTimeRef.current);
        const newEvent: BufferingEvent = {
          startTime: bufferingStartTimeRef.current!,
          durationMs: bufferDuration,
        };

        bufferEventsRef.current = [...bufferEventsRef.current, newEvent];
        setBufferEvents(bufferEventsRef.current);

        // Clean old events
        const cutoffTime = now - bufferAnalysisWindow * 1000;
        bufferEventsRef.current = bufferEventsRef.current.filter(
          (e) => e.startTime >= cutoffTime,
        );
        setBufferEvents(bufferEventsRef.current);

        bufferingStartTimeRef.current = null;

        // If buffering is frequent, consider automatic degradation
        const recentBufferingCount = bufferEventsRef.current.length;
        if (recentBufferingCount >= maxBufferingBeforeDegradation && !isManualOverride) {
          const current = getTierForBandwidth(estimatedBandwidthKbps ?? 0);
          const degraded =
            current === BitrateTier.ULTRA
              ? BitrateTier.HIGH
              : current === BitrateTier.HIGH
                ? BitrateTier.MEDIUM
                : current === BitrateTier.MEDIUM
                  ? BitrateTier.LOW
                  : BitrateTier.LOW;

          if (degraded !== current) {
            setCurrentTier(degraded);
          }
        }
      }
    },
    [
      bufferAnalysisWindow,
      maxBufferingBeforeDegradation,
      isManualOverride,
      estimatedBandwidthKbps,
      getTierForBandwidth,
    ],
  );

  /**
   * Reset to automatic mode.
   */
  const resetToAutomatic = useCallback((): void => {
    setIsManualOverride(false);

    // Trigger immediate bandwidth measurement
    detectViewerBandwidth();
  }, [detectViewerBandwidth]);

  // Get current metrics
  const getEstimatedBandwidthKbps = useCallback((): number | null => {
    return estimatedBandwidthKbps;
  }, [estimatedBandwidthKbps]);

  const getCurrentTier = useCallback((): BitrateTier => {
    return currentTier;
  }, [currentTier]);

  // Buffer metrics
  const bufferMetrics = useMemo(() => {
    const now = Date.now();
    const cutoffTime = now - bufferAnalysisWindow * 1000;

    const recentEvents = bufferEvents.filter((e) => e.startTime >= cutoffTime);
    const recentBufferingCount = recentEvents.length;

    const totalDuration = recentEvents.reduce((sum, e) => sum + (e.durationMs ?? 0), 0);
    const averageBufferDurationMs =
      recentBufferingCount > 0 ? totalDuration / recentBufferingCount : null;

    return {
      recentBufferingCount,
      averageBufferDurationMs,
      totalCount: bufferEvents.length,
    };
  }, [bufferEvents, bufferAnalysisWindow]);

  // State object
  const state: StreamingState = {
    currentTier,
    isManualOverride,
    estimatedBandwidthKbps,
    bufferEvents: bufferMetrics,
  };

  // Report metrics via callback
  useEffect(() => {
    if (metricsCallbackRef.current) {
      metricsCallbackRef.current(state);
    }
  }, [state]);

  // Auto-detect bandwidth periodically
  useEffect(() => {
    if (!isManualOverride && estimatedBandwidthKbps === null) {
      // Initial measurement
      detectViewerBandwidth();
    }

    // Periodic measurements (every 30 seconds)
    const intervalId = setInterval(() => {
      if (!isManualOverride) {
        detectViewerBandwidth();
      }
    }, 30000);

    return () => {
      clearInterval(intervalId);
      if (measurementTimeoutRef.current) {
        clearTimeout(measurementTimeoutRef.current);
      }
    };
  }, [isManualOverride, estimatedBandwidthKbps, detectViewerBandwidth]);

  return {
    state,
    switchBitrateTier,
    reportBufferingEvent,
    getRecommendedTier,
    getEstimatedBandwidthKbps,
    getCurrentTier,
    resetToAutomatic,
  };
}

/**
 * Get stream URL for a specific bitrate tier.
 *
 * @param tier - Target bitrate tier.
 * @param baseStreamUrl - Base URL for the stream (e.g., "/api/stream/123").
 * @param qualityParam - Query parameter name for quality (default: "quality").
 */
export function getStreamUrlForTier(
  tier: BitrateTier,
  baseStreamUrl: string,
  qualityParam: string = "quality",
): string {
  const url = new URL(baseStreamUrl, window.location.origin);
  url.searchParams.set(qualityParam, tier);
  return url.toString();
}

/**
 * Parse bitrate tier from URL search params.
 */
export function parseTierFromUrl(
  url: string | URL,
  qualityParam: string = "quality",
): BitrateTier | null {
  const params = new URL(url).searchParams;
  const tier = params.get(qualityParam);

  if (tier && Object.values(BitrateTier).includes(tier as BitrateTier)) {
    return tier as BitrateTier;
  }
  return null;
}

/**
 * Default bandwidth thresholds for bitrate tiers.
 */
export const DEFAULT_TIER_THRESHOLDS: Record<BitrateTier, number> = {
  [BitrateTier.LOW]: 300,
  [BitrateTier.MEDIUM]: 800,
  [BitrateTier.HIGH]: 1800,
  [BitrateTier.ULTRA]: 3000,
};

/**
 * Get tier name in human-readable format.
 */
export function getTierDisplayName(tier: BitrateTier): string {
  const names: Record<BitrateTier, string> = {
    [BitrateTier.LOW]: "Low (240p-360p)",
    [BitrateTier.MEDIUM]: "Medium (480p)",
    [BitrateTier.HIGH]: "High (720p)",
    [BitrateTier.ULTRA]: "Ultra (1080p+)",
  };
  return names[tier] || tier;
}

/**
 * Get expected bitrate range for a tier (in Kbps).
 */
export function getTierBitrateRange(tier: BitrateTier): { min: number; max: number } {
  const thresholds = DEFAULT_TIER_THRESHOLDS;
  const tiers = Object.values(BitrateTier);

  const tierIndex = tiers.indexOf(tier);

  if (tierIndex === -1) {
    return { min: 0, max: 0 };
  }

  const min = thresholds[tiers[tierIndex]];
  const max = tierIndex < tiers.length - 1 ? thresholds[tiers[tierIndex + 1]] : Infinity;

  return { min, max };
}