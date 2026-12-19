export type FrontendErrorPayload = {
  message: string;
  stack?: string;
  componentStack?: string;
  digest?: string;
  context?: string;
  url?: string;
  userAgent?: string;
  timestamp: string;
};

const TELEMETRY_ENDPOINT =
  process.env.NEXT_PUBLIC_TELEMETRY_ENDPOINT || "/api/telemetry/errors";

/**
 * Best-effort error reporting to backend telemetry. Never throws.
 */
export async function reportFrontendError(
  error: unknown,
  meta: { componentStack?: string; context?: string; digest?: string } = {},
): Promise<void> {
  try {
    const err = error instanceof Error ? error : new Error(String(error));
    const payload: FrontendErrorPayload = {
      message: err.message || "Unknown frontend error",
      stack: err.stack,
      componentStack: meta.componentStack,
      digest: meta.digest,
      context: meta.context,
      url: typeof window !== "undefined" ? window.location.href : undefined,
      userAgent:
        typeof navigator !== "undefined" ? navigator.userAgent : undefined,
      timestamp: new Date().toISOString(),
    };

    // Fire-and-forget; keepalive allows logging during navigation/unmount.
    await fetch(TELEMETRY_ENDPOINT, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(payload),
      keepalive: true,
    });
  } catch {
    // Telemetry must never impact the user experience.
  }
}
