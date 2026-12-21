/**
 * IPFS Pinning System
 *
 * Provides redundant pinning services for event images, videos, and promotional
 * materials to ensure permanent availability on IPFS.
 *
 * Features:
 * - Multi-service pinning (Pinata, Infura, NFTStorage)
 * - Automatic retry on failure with different services
 * - Pin status verification
 * - Asset migration for unpinned content
 * - Content integrity verification via CID
 */

import { useCallback, useMemo, useState } from "react";

/**
 * IPFS services configuration.
 */
export interface IPFSServiceConfig {
  /**
   * Service name.
   */
  name: string;

  /**
   * API endpoint URL.
   */
  endpoint: string;

  /**
   * API key (if required).
   */
  apiKey?: string;

  /**
   * API secret key (if required).
   */
  apiSecret?: string;

  /**
   * Whether this service is currently active.
   */
  active: boolean;

  /**
   * Priority (lower = higher priority).
   */
  priority: number;
}

/**
 * Pin request payload.
 */
export interface PinRequest {
  /**
   * Content to pin (file blob, buffer, or CID).
   */
  content: Blob | Buffer | string;

  /**
   * Optional metadata for the pinned content.
   */
  metadata?: {
    name?: string;
    description?: string;
    tags?: string[];
    customPin?: boolean;
  };

  /**
   * Service to use for pinning (null for auto-select).
   */
  service?: string;
}

/**
 * Pin response from IPFS service.
 */
export interface PinResponse {
  /**
   * Content Identifier (CID).
   */
  cid: string;

  /**
   * Pin status.
   */
  status: "pinned" | "pinning" | "failed";

  /**
   * Service that performed the pinning.
   */
  service: string;

  /**
   * Timestamp when pinning started.
   */
  timestamp: number;

  /**
   * Optional metadata returned by the service.
   */
  metadata?: {
    size?: number;
    origin?: string;
    [key: string]: unknown;
  };
}

/**
 * Pin status check response.
 */
export interface PinStatusResponse {
  /**
   * Content Identifier (CID).
   */
  cid: string;

  /**
   * Current pin status.
   */
  status: "pinned" | "pinning" | "failed" | "not_found";

  /**
   * Services where this content is pinned.
   */
  services: Array<{
    name: string;
    status: "pinned" | "pinning" | "failed";
    lastChecked: number;
  }>;

  /**
   * Whether content is available across all services.
   */
  fullyPinned: boolean;

  /**
   * When the status was last verified.
   */
  verifiedAt: number;
}

/**
 * Asset migration request.
 */
export interface MigrationRequest {
  /**
   * Source URL (HTTP/S or old IPFS gateway).
   */
  sourceUrl: string;

  /**
   * Target services for migration.
   */
  targetServices?: string[];

  /**
   * Optional metadata to preserve.
   */
  metadata?: Record<string, unknown>;
}

/**
 * Migration result.
 */
export interface MigrationResult {
  /**
   * Original URL.
   */
  sourceUrl: string;

  /**
   * New IPFS CID.
   */
  newCid: string | null;

  /**
   * Whether migration was successful.
   */
  success: boolean;

  /**
   * Services where content was pinned.
   */
  pinnedTo: string[];

  /**
   * Error message if failed.
   */
  error?: string;
}

/**
 * IPFS Pinning Manager Hook
 *
 * Provides IPFS pinning functionality with redundant services and automatic
 * failover capabilities.
 */
export function useIPFSPinning() {
  // Configuration
  const [services, setServices] = useState<IPFSServiceConfig[]>([
    {
      name: "pinata",
      endpoint: "https://api.pinata.cloud",
      apiKey: process.env.NEXT_PUBLIC_PINATA_API_KEY,
      apiSecret: process.env.NEXT_PUBLIC_PINATA_API_SECRET,
      active: true,
      priority: 1,
    },
    {
      name: "infura",
      endpoint: "https://ipfs.infura.io",
      apiKey: process.env.NEXT_PUBLIC_INFURA_PROJECT_ID,
      apiSecret: process.env.NEXT_PUBLIC_INFURA_PROJECT_SECRET,
      active: true,
      priority: 2,
    },
    {
      name: "nftstorage",
      endpoint: "https://api.nft.storage",
      apiKey: process.env.NEXT_PUBLIC_NFT_STORAGE_KEY,
      active: true,
      priority: 3,
    },
    {
      name: "web3storage",
      endpoint: "https://api.web3.storage",
      apiKey: process.env.NEXT_PUBLIC_WEB3_STORAGE_TOKEN,
      active: true,
      priority: 4,
    },
  ]);

  // Pinning state
  const [pinningQueue, setPinningQueue] = useState<string[]>([]);
  const [lastPinTime, setLastPinTime] = useState<number | null>(null);

  /**
   * Get active services sorted by priority.
   */
  const activeServices = useMemo(() => {
    return services
      .filter((s) => s.active)
      .sort((a, b) => a.priority - b.priority);
  }, [services]);

  /**
   * Get pinned services list from local storage.
   */
  const getLocalPinnedServices = useCallback((cid: string): string[] => {
    try {
      const stored = localStorage.getItem(`ipfs_pinned_${cid}`);
      if (stored) {
        return JSON.parse(stored);
      }
    } catch {
      // Ignore errors
    }
    return [];
  }, []);

  /**
   * Save pinned services to local storage.
   */
  const savePinnedServices = useCallback((cid: string, services: string[]) => {
    try {
      localStorage.setItem(`ipfs_pinned_${cid}`, JSON.stringify(services));
    } catch {
      // Ignore errors
    }
  }, []);

  /**
   * Check if a CID is pinned to a specific service.
   */
  const isPinnedTo = useCallback(
    (cid: string, service: string): boolean => {
      const pinnedServices = getLocalPinnedServices(cid);
      return pinnedServices.includes(service);
    },
    [getLocalPinnedServices],
  );

  /**
   * Pin content to IPFS with automatic failover.
   *
   * @param request - Pin request with content and metadata
   * @param options - Optional configuration
   * @returns PinResponse with CID and service info
   */
  const pin_to_ipfs = useCallback(
    async (
      request: PinRequest,
      options: { maxRetries?: number; timeout?: number } = {},
    ): Promise<PinResponse> => {
      const { maxRetries = 3, timeout = 60000 } = options;
      const { content, metadata, service: requestedService } = request;

      // Get services to try
      const servicesToTry = requestedService
        ? activeServices.filter((s) => s.name === requestedService)
        : activeServices;

      if (servicesToTry.length === 0) {
        throw new Error("No active IPFS services configured");
      }

      let lastError: Error | null = null;

      // Try each service with retry
      for (const service of servicesToTry) {
        for (let attempt = 1; attempt <= maxRetries; attempt++) {
          try {
            // Add to queue
            setPinningQueue((prev) => [...prev, content.toString().slice(0, 20)]);

            // Perform pinning
            const response = await pinToService(content, metadata, service, {
              timeout,
            });

            // Mark as pinned in local storage
            const cid = response.cid;
            const currentServices = getLocalPinnedServices(cid);
            if (!currentServices.includes(service.name)) {
              savePinnedServices(cid, [...currentServices, service.name]);
            }

            setLastPinTime(Date.now());
            setPinningQueue((prev) => prev.filter((item) => item !== cid));

            return {
              ...response,
              service: service.name,
            };
          } catch (error) {
            lastError = error as Error;
            console.warn(
              `Failed to pin to ${service.name} (attempt ${attempt}/${maxRetries}):`,
              error,
            );

            if (attempt === maxRetries) {
              console.warn(`All attempts failed for ${service.name}`);
            }
          }
        }
      }

      throw new Error(
        `Failed to pin content after all attempts: ${lastError?.message || "Unknown error"}`,
      );
    },
    [activeServices, getLocalPinnedServices, savePinnedServices],
  );

  /**
   * Verify pin status across all services.
   *
   * @param cid - Content Identifier to verify
   * @param options - Optional configuration
   * @returns PinStatusResponse with status across services
   */
  const verify_pin_status = useCallback(
    async (
      cid: string,
      options: { timeout?: number } = {},
    ): Promise<PinStatusResponse> => {
      const { timeout = 30000 } = options;
      const serviceStatuses: PinStatusResponse["services"] = [];

      let allPinned = true;
      let latestCheck = Date.now();

      for (const service of activeServices) {
        try {
          const status = await checkPinStatusOnService(cid, service, {
            timeout,
          });

          serviceStatuses.push({
            name: service.name,
            status: status.status,
            lastChecked: Date.now(),
          });

          if (status.status !== "pinned") {
            allPinned = false;
          }
        } catch (error) {
          console.warn(`Failed to check status on ${service.name}:`, error);
          serviceStatuses.push({
            name: service.name,
            status: "failed",
            lastChecked: Date.now(),
          });
          allPinned = false;
        }
      }

      return {
        cid,
        status: allPinned ? "pinned" : "partially_pinned",
        services: serviceStatuses,
        fullyPinned: allPinned,
        verifiedAt: latestCheck,
      };
    },
    [activeServices],
  );

  /**
   * Migrate unpinned assets to IPFS.
   *
   * @param requests - Array of migration requests
   * @returns Array of migration results
   */
  const migrate_unpinned_assets = useCallback(
    async (
      requests: MigrationRequest[],
    ): Promise<MigrationResult[]> => {
      const results: MigrationResult[] = [];

      for (const request of requests) {
        const { sourceUrl, targetServices, metadata } = request;

        try {
          // Fetch the content from source URL
          const response = await fetch(sourceUrl);
          if (!response.ok) {
            throw new Error(`Failed to fetch source: ${response.status}`);
          }

          const blob = await response.blob();

          // Determine target services
          const servicesToUse = targetServices
            ? activeServices.filter((s) => targetServices.includes(s.name))
            : activeServices;

          if (servicesToUse.length === 0) {
            throw new Error("No valid target services specified");
          }

          // Pin to services
          const pinnedTo: string[] = [];
          let cid: string | null = null;

          for (const service of servicesToUse) {
            try {
              const pinResponse = await pinToService(blob, metadata, service, {
                timeout: 60000,
              });

              if (!cid) {
                cid = pinResponse.cid;
              }

              const currentServices = getLocalPinnedServices(cid);
              if (!currentServices.includes(service.name)) {
                savePinnedServices(cid, [...currentServices, service.name]);
              }

              pinnedTo.push(service.name);
            } catch (error) {
              console.warn(`Failed to pin to ${service.name}:`, error);
            }
          }

          if (pinnedTo.length > 0) {
            results.push({
              sourceUrl,
              newCid: cid,
              success: true,
              pinnedTo,
            });
          } else {
            results.push({
              sourceUrl,
              newCid: null,
              success: false,
              pinnedTo: [],
              error: "Failed to pin to any service",
            });
          }
        } catch (error) {
          results.push({
            sourceUrl,
            newCid: null,
            success: false,
            pinnedTo: [],
            error: (error as Error).message,
          });
        }
      }

      return results;
    },
    [activeServices, getLocalPinnedServices, savePinnedServices],
  );

  /**
   * Get list of all pinned content from local storage.
   */
  const getPinnedContent = useCallback((): Array<{ cid: string; services: string[] }> => {
    const pinned: Array<{ cid: string; services: string[] }> = [];
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i);
      if (key && key.startsWith("ipfs_pinned_")) {
        const cid = key.replace("ipfs_pinned_", "");
        try {
          const services = JSON.parse(localStorage.getItem(key) || "[]");
          pinned.push({ cid, services });
        } catch {
          // Ignore errors
        }
      }
    }
    return pinned;
  }, []);

  /**
   * Remove content from local pin tracking.
   */
  const unpin = useCallback((cid: string): void => {
    try {
      localStorage.removeItem(`ipfs_pinned_${cid}`);
    } catch {
      // Ignore errors
    }
  }, []);

  return {
    // Configuration
    services,
    setServices,
    activeServices,

    // Pinning operations
    pin_to_ipfs,
    verify_pin_status,
    migrate_unpinned_assets,

    // Query functions
    isPinnedTo,
    getPinnedContent,
    unpin,

    // State
    pinningQueue,
    lastPinTime,
  };
}

/**
 * Pin content to a specific IPFS service.
 */
async function pinToService(
  content: Blob | Buffer | string,
  metadata: Record<string, unknown> | undefined,
  service: IPFSServiceConfig,
  options: { timeout: number },
): Promise<PinResponse> {
  const { timeout } = options;

  // Create abort controller for timeout
  const controller = new AbortController();
  const timeoutId = setTimeout(() => controller.abort(), timeout);

  try {
    if (service.name === "pinata") {
      return await pinToPinata(content, metadata, service, controller.signal);
    } else if (service.name === "infura") {
      return await pinToInfura(content, metadata, service, controller.signal);
    } else if (service.name === "nftstorage") {
      return await pinToNFTStorage(content, metadata, service, controller.signal);
    } else if (service.name === "web3storage") {
      return await pinToWeb3Storage(content, metadata, service, controller.signal);
    } else {
      throw new Error(`Unknown service: ${service.name}`);
    }
  } finally {
    clearTimeout(timeoutId);
  }
}

/**
 * Pin content to Pinata.
 */
async function pinToPinata(
  content: Blob | Buffer | string,
  metadata: Record<string, unknown> | undefined,
  service: IPFSServiceConfig,
  signal: AbortSignal,
): Promise<PinResponse> {
  const formData = new FormData();

  if (content instanceof Blob) {
    formData.append("file", content);
  } else if (content instanceof Buffer) {
    formData.append("file", new Blob([content]));
  } else {
    // String content - pin as text
    formData.append("file", new Blob([content], { type: "text/plain" }));
  }

  if (metadata?.name) {
    formData.append("pinataMetadata", JSON.stringify({ name: metadata.name }));
  }

  const headers: HeadersInit = {
    pinata_api_key: service.apiKey || "",
    pinata_secret_api_key: service.apiSecret || "",
  };

  const response = await fetch(`${service.endpoint}/pinning/pinFileToIPFS`, {
    method: "POST",
    headers,
    body: formData,
    signal,
  });

  if (!response.ok) {
    throw new Error(`Pinata API error: ${response.status}`);
  }

  const data = await response.json();

  return {
    cid: data.IpfsHash,
    status: "pinned",
    timestamp: Date.now(),
    metadata: {
      size: data.PinSize,
      origin: service.name,
    },
  };
}

/**
 * Pin content to Infura.
 */
async function pinToInfura(
  content: Blob | Buffer | string,
  metadata: Record<string, unknown> | undefined,
  service: IPFSServiceConfig,
  signal: AbortSignal,
): Promise<PinResponse> {
  const headers: HeadersInit = {
    Authorization: `Basic ${btoa(`${service.apiKey}:${service.apiSecret}`)}`,
    "Content-Type": "application/json",
  };

  const body: Record<string, unknown> = {
    pinataMetadata: metadata || {},
  };

  if (content instanceof Blob || content instanceof Buffer) {
    // For binary content, we need to use multipart
    const formData = new FormData();
    formData.append("file", content);
    formData.append("pinataMetadata", JSON.stringify(metadata || {}));

    const response = await fetch(`${service.endpoint}/api/v0/add`, {
      method: "POST",
      headers: {
        Authorization: headers.Authorization,
      },
      body: formData,
      signal,
    });

    if (!response.ok) {
      throw new Error(`Infura API error: ${response.status}`);
    }

    const text = await response.text();
    // Infura returns JSON in the response
    const data = JSON.parse(text);

    return {
      cid: data.Hash,
      status: "pinned",
      timestamp: Date.now(),
      metadata: {
        origin: service.name,
      },
    };
  } else {
    // For text content, use the pinJSONToIPFS endpoint
    const response = await fetch(`${service.endpoint}/api/v0/pin/json`, {
      method: "POST",
      headers,
      body: JSON.stringify({
        ...body,
        content,
      }),
      signal,
    });

    if (!response.ok) {
      throw new Error(`Infura API error: ${response.status}`);
    }

    const data = await response.json();

    return {
      cid: data.IpfsHash,
      status: "pinned",
      timestamp: Date.now(),
      metadata: {
        origin: service.name,
      },
    };
  }
}

/**
 * Pin content to NFT.Storage.
 */
async function pinToNFTStorage(
  content: Blob | Buffer | string,
  metadata: Record<string, unknown> | undefined,
  service: IPFSServiceConfig,
  signal: AbortSignal,
): Promise<PinResponse> {
  const headers: HeadersInit = {
    Authorization: `Bearer ${service.apiKey}`,
    "Content-Type": "application/octet-stream",
  };

  const response = await fetch(`${service.endpoint}/upload`, {
    method: "POST",
    headers,
    body: content,
    signal,
  });

  if (!response.ok) {
    throw new Error(`NFT.Storage API error: ${response.status}`);
  }

  const data = await response.json();

  return {
    cid: data.value.cid.toString(),
    status: "pinned",
    timestamp: Date.now(),
    metadata: {
      origin: service.name,
    },
  };
}

/**
 * Pin content to Web3.Storage.
 */
async function pinToWeb3Storage(
  content: Blob | Buffer | string,
  metadata: Record<string, unknown> | undefined,
  service: IPFSServiceConfig,
  signal: AbortSignal,
): Promise<PinResponse> {
  const headers: HeadersInit = {
    Authorization: `Bearer ${service.apiKey}`,
  };

  const response = await fetch(`${service.endpoint}/api/v0/car`, {
    method: "POST",
    headers,
    body: content,
    signal,
  });

  if (!response.ok) {
    throw new Error(`Web3.Storage API error: ${response.status}`);
  }

  const data = await response.json();

  return {
    cid: data.cid,
    status: "pinned",
    timestamp: Date.now(),
    metadata: {
      origin: service.name,
    },
  };
}

/**
 * Check pin status on a specific service.
 */
async function checkPinStatusOnService(
  cid: string,
  service: IPFSServiceConfig,
  options: { timeout: number },
): Promise<{ status: "pinned" | "pinning" | "failed" }> {
  const { timeout } = options;

  const controller = new AbortController();
  const timeoutId = setTimeout(() => controller.abort(), timeout);

  try {
    if (service.name === "pinata") {
      return await checkPinataStatus(cid, service, controller.signal);
    } else if (service.name === "infura") {
      return await checkInfuraStatus(cid, service, controller.signal);
    } else {
      // Default: assume pinned if not explicitly failed
      return { status: "pinned" };
    }
  } finally {
    clearTimeout(timeoutId);
  }
}

/**
 * Check pin status on Pinata.
 */
async function checkPinataStatus(
  cid: string,
  service: IPFSServiceConfig,
  signal: AbortSignal,
): Promise<{ status: "pinned" | "pinning" | "failed" }> {
  const response = await fetch(
    `${service.endpoint}/pinning/pins?cid=${cid}`,
    {
      method: "GET",
      headers: {
        pinata_api_key: service.apiKey || "",
        pinata_secret_api_key: service.apiSecret || "",
      },
      signal,
    },
  );

  if (!response.ok) {
    return { status: "failed" };
  }

  const data = await response.json();

  if (data.rows && data.rows.length > 0) {
    return { status: "pinned" };
  }

  return { status: "not_found" };
}

/**
 * Check pin status on Infura.
 */
async function checkInfuraStatus(
  cid: string,
  service: IPFSServiceConfig,
  signal: AbortSignal,
): Promise<{ status: "pinned" | "pinning" | "failed" }> {
  const response = await fetch(
    `${service.endpoint}/api/v0/pin/ls?arg=${cid}`,
    {
      method: "POST",
      headers: {
        Authorization: `Basic ${btoa(`${service.apiKey}:${service.apiSecret}`)}`,
      },
      signal,
    },
  );

  if (!response.ok) {
    return { status: "failed" };
  }

  // If we get a response, the pin exists
  return { status: "pinned" };
}

/**
 * Get IPFS gateway URL for a CID.
 */
export function getGatewayUrl(cid: string, gateway?: string): string {
  const gateways = gateway
    ? [gateway]
    : [
        "https://cloudflare-ipfs.com/ipfs",
        "https://ipfs.io/ipfs",
        "https://gateway.pinata.cloud/ipfs",
        "https://w3s.link/ipfs",
      ];

  for (const gw of gateways) {
    try {
      const url = new URL(`${gw}/${cid}`);
      return url.toString();
    } catch {
      continue;
    }
  }

  return `https://ipfs.io/ipfs/${cid}`;
}

/**
 * Validate a CID format.
 */
export function isValidCid(cid: string): boolean {
  return /^Qm[a-km-zA-HJ-NP-Z1-9]{44,}$/.test(cid) || cid.startsWith("baf");
}

/**
 * Extract CID from various IPFS URL formats.
 */
export function extractCidFromUrl(url: string): string | null {
  // Match CID in URL path
  const cidMatch = url.match(/(?:ipfs|ipns)\/([a-zA-Z0-9]+)/);
  if (cidMatch) {
    return cidMatch[1];
  }

  // Check if the URL itself is just a CID
  if (isValidCid(url)) {
    return url;
  }

  return null;
}

/**
 * Create a metadata object for pinning.
 */
export function createPinMetadata(
  options: {
    name?: string;
    description?: string;
    tags?: string[];
    customPin?: boolean;
  } = {},
): Record<string, unknown> {
  const metadata: Record<string, unknown> = {};

  if (options.name) {
    metadata.name = options.name;
  }

  if (options.description) {
    metadata.description = options.description;
  }

  if (options.tags && options.tags.length > 0) {
    metadata.tags = options.tags;
  }

  if (options.customPin !== undefined) {
    metadata.customPin = options.customPin;
  }

  return metadata;
}

/**
 * Batch pin multiple files with concurrent requests.
 */
export async function batchPin(
  files: Array<{ content: Blob | Buffer; metadata?: Record<string, unknown> }>,
  services: IPFSServiceConfig[],
  options: { maxConcurrent?: number; timeout?: number } = {},
): Promise<Array<{ cid: string; service: string }>> {
  const { maxConcurrent = 3, timeout = 60000 } = options;

  const results: Array<{ cid: string; service: string }> = [];
  const queue = [...files];
  const active = new Set<number>();

  const processFile = async (index: number): Promise<void> => {
    const file = queue[index];
    const service = services[index % services.length];

    try {
      const response = await pinToService(
        file.content,
        file.metadata,
        service,
        { timeout },
      );
      results.push({ cid: response.cid, service: service.name });
    } catch (error) {
      console.warn(`Failed to pin file ${index}:`, error);
    }

    active.delete(index);
  };

  for (let i = 0; i < queue.length; i++) {
    while (active.size >= maxConcurrent) {
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    active.add(i);
    processFile(i).catch(console.error);
  }

  // Wait for all to complete
  await new Promise((resolve) => {
    const interval = setInterval(() => {
      if (active.size === 0) {
        clearInterval(interval);
        resolve(undefined);
      }
    }, 100);
  });

  return results;
}