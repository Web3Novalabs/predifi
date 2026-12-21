"use client";

import React from "react";
import { AlertTriangle, RefreshCw } from "lucide-react";
import { reportFrontendError } from "@/lib/telemetry";

type ErrorBoundaryProps = {
  children: React.ReactNode;
  /** Human label for the section, shown in fallback UI. */
  section: string;
  /** Optional extra context included in telemetry. */
  context?: string;
  /** Optional custom fallback. */
  fallback?: (args: { error: Error; reset: () => void }) => React.ReactNode;
};

type ErrorBoundaryState = {
  error: Error | null;
};

export class ErrorBoundary extends React.Component<
  ErrorBoundaryProps,
  ErrorBoundaryState
> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo): void {
    console.error(`[ErrorBoundary:${this.props.section}]`, error, info);
    void reportFrontendError(error, {
      componentStack: info.componentStack ?? undefined,
      context: this.props.context ?? this.props.section,
    });
  }

  private reset = () => {
    this.setState({ error: null });
  };

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;

    if (this.props.fallback) {
      return this.props.fallback({ error, reset: this.reset });
    }

    return (
      <div
        role="alert"
        aria-live="polite"
        className="rounded-xl border border-red-500/20 bg-red-500/5 p-5 text-sm text-zinc-200"
      >
        <div className="flex items-start gap-3">
          <div className="mt-0.5 rounded-full bg-red-500/10 p-2 text-red-400">
            <AlertTriangle className="h-4 w-4" aria-hidden="true" />
          </div>
          <div className="min-w-0 flex-1">
            <p className="font-medium text-white">
              {this.props.section} couldn&apos;t load
            </p>
            <p className="mt-1 text-zinc-400">
              This section hit an error, but the rest of the page is still
              available. You can retry loading this section.
            </p>
            {process.env.NODE_ENV === "development" && error.message && (
              <p className="mt-2 break-words font-mono text-xs text-red-300">
                {error.message}
              </p>
            )}
            <button
              type="button"
              onClick={this.reset}
              className="mt-4 inline-flex items-center gap-2 rounded-lg border border-[#37B7C3]/30 bg-[#37B7C3]/10 px-3 py-2 text-xs font-medium text-[#37B7C3] transition-colors hover:bg-[#37B7C3]/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#37B7C3]"
            >
              <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
              Try again
            </button>
          </div>
        </div>
      </div>
    );
  }
}
