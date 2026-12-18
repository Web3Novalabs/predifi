"use client";

/**
 * SeatSelectionMap (Issue #2300)
 *
 * Interactive zoomable, pannable SVG seat map displaying live seat
 * availability, pricing tiers, obstructed-view warnings, and temporary seat
 * holds with automatic expiry release during ticket purchase.
 */

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, Clock, RotateCcw, Ticket, ZoomIn, ZoomOut } from "lucide-react";
import { cn } from "@/lib/utils";
import {
  DEFAULT_RESERVATION_TTL_MS,
  createDefaultViewport,
  panViewport,
  release_expired_reservation,
  render_seat_map,
  reserve_seat_temporarily,
  zoomViewport,
  type PricingTier,
  type RenderedSeatNode,
  type Seat,
  type SeatMapState,
  type SeatMapViewport,
  type SeatReservation,
} from "@/lib/seatMap";

export {
  render_seat_map,
  reserve_seat_temporarily,
  release_expired_reservation,
  type PricingTier,
  type Seat,
  type SeatMapState,
  type SeatMapViewport,
  type SeatReservation,
};

export interface SeatSelectionMapProps {
  /** Initial / live seat map state (tiers, seats, venue dimensions). */
  mapState: SeatMapState;
  /** Current buyer identifier used for temporary seat holds. */
  currentUserId: string;
  /** Temporary reservation duration in milliseconds (default: 5 minutes). */
  reservationTtlMs?: number;
  /** Maximum seats a buyer may hold at once (default: 8). */
  maxSelectableSeats?: number;
  /** Callback fired whenever a seat is temporarily reserved. */
  onSeatReserved?: (reservation: SeatReservation, seats: Seat[]) => void;
  /** Callback fired when expired reservations are automatically released. */
  onReservationsExpired?: (releasedSeatIds: string[], seats: Seat[]) => void;
  /** Callback fired when the buyer releases one of their selected seats. */
  onSeatReleased?: (seatId: string, seats: Seat[]) => void;
  /** Optional custom class name on the outer container. */
  className?: string;
}

function formatCountdown(ms: number): string {
  const totalSeconds = Math.max(0, Math.ceil(ms / 1000));
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;
  return `${mins}:${secs.toString().padStart(2, "0")}`;
}

export function SeatSelectionMap({
  mapState,
  currentUserId,
  reservationTtlMs = DEFAULT_RESERVATION_TTL_MS,
  maxSelectableSeats = 8,
  onSeatReserved,
  onReservationsExpired,
  onSeatReleased,
  className,
}: SeatSelectionMapProps) {
  const [seats, setSeats] = useState<Seat[]>(() => mapState.seats);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [filterTierId, setFilterTierId] = useState<string | null>(null);
  const [hoveredSeatId, setHoveredSeatId] = useState<string | null>(null);
  const [feedbackError, setFeedbackError] = useState<string | null>(null);
  const [now, setNow] = useState<number>(() => Date.now());
  const [viewport, setViewport] = useState<SeatMapViewport>(() =>
    createDefaultViewport(mapState.width, mapState.height),
  );

  // Drag-to-pan pointer tracking
  const dragStateRef = useRef<{ active: boolean; lastX: number; lastY: number }>({
    active: false,
    lastX: 0,
    lastY: 0,
  });
  const [isDragging, setIsDragging] = useState(false);

  // Sync external live seat updates (e.g. from WebSocket stream)
  useEffect(() => {
    setSeats(mapState.seats);
  }, [mapState.seats]);

  // Tick every second to keep reservation countdowns live and release expired holds
  useEffect(() => {
    const timer = setInterval(() => {
      const tick = Date.now();
      setNow(tick);
      setSeats((prev) => {
        const result = release_expired_reservation(prev, tick);
        if (result.releasedSeatIds.length > 0) {
          setSelectedIds((cur) =>
            cur.filter((id) => !result.releasedSeatIds.includes(id)),
          );
          onReservationsExpired?.(result.releasedSeatIds, result.seats);
          return result.seats;
        }
        return prev;
      });
    }, 1000);

    return () => clearInterval(timer);
  }, [onReservationsExpired]);

  const effectiveState = useMemo<SeatMapState>(
    () => ({
      ...mapState,
      seats,
    }),
    [mapState, seats],
  );

  const renderModel = useMemo(
    () =>
      render_seat_map(effectiveState, viewport, {
        now,
        currentUserId,
        selectedSeatIds: selectedIds,
        filterTierId,
      }),
    [effectiveState, viewport, now, currentUserId, selectedIds, filterTierId],
  );

  const hoveredNode = useMemo<RenderedSeatNode | null>(
    () => renderModel.nodes.find((n) => n.seat.id === hoveredSeatId) ?? null,
    [renderModel.nodes, hoveredSeatId],
  );

  const selectedNodes = useMemo(
    () => renderModel.nodes.filter((n) => n.effectiveStatus === "selected"),
    [renderModel.nodes],
  );

  const obstructedSelectedNodes = useMemo(
    () => selectedNodes.filter((n) => n.hasObstructedWarning),
    [selectedNodes],
  );

  const totalPrice = useMemo(
    () => selectedNodes.reduce((sum, node) => sum + (node.tier?.price ?? 0), 0),
    [selectedNodes],
  );

  const primaryCurrency = mapState.tiers[0]?.currency ?? "USD";

  const handleToggleSeat = useCallback(
    (node: RenderedSeatNode) => {
      if (!node.interactive) return;
      setFeedbackError(null);
      const clickTime = Date.now();
      setNow(clickTime);

      const isAlreadySelected = selectedIds.includes(node.seat.id);
      if (isAlreadySelected) {
        const nextSeats = seats.map((s) => {
          if (s.id !== node.seat.id) return s;
          const { reservedBy: _r, reservationExpiresAt: _e, ...rest } = s;
          return { ...rest, status: "available" as const };
        });
        setSeats(nextSeats);
        setSelectedIds((prev) => prev.filter((id) => id !== node.seat.id));
        onSeatReleased?.(node.seat.id, nextSeats);
        return;
      }

      if (selectedIds.length >= maxSelectableSeats) {
        setFeedbackError(`You can select at most ${maxSelectableSeats} seats per order.`);
        return;
      }

      const result = reserve_seat_temporarily(
        seats,
        node.seat.id,
        currentUserId,
        reservationTtlMs,
        clickTime,
      );

      if (!result.ok) {
        setSeats(result.seats);
        setFeedbackError(result.error);
        return;
      }

      setSeats(result.seats);
      setSelectedIds((prev) => [...prev, node.seat.id]);
      onSeatReserved?.(result.reservation, result.seats);
    },
    [
      seats,
      selectedIds,
      maxSelectableSeats,
      currentUserId,
      reservationTtlMs,
      onSeatReserved,
      onSeatReleased,
    ],
  );

  const handleZoomIn = useCallback(() => {
    setViewport((vp) => zoomViewport(vp, 0.25));
  }, []);

  const handleZoomOut = useCallback(() => {
    setViewport((vp) => zoomViewport(vp, -0.25));
  }, []);

  const handleResetView = useCallback(() => {
    setViewport(createDefaultViewport(mapState.width, mapState.height));
  }, [mapState.width, mapState.height]);

  const handleWheel = useCallback((event: React.WheelEvent<SVGSVGElement>) => {
    event.preventDefault();
    const delta = event.deltaY < 0 ? 0.15 : -0.15;
    setViewport((vp) => zoomViewport(vp, delta));
  }, []);

  const handlePointerDown = useCallback((event: React.PointerEvent<SVGSVGElement>) => {
    // Only pan on background canvas drags, not when clicking a seat directly.
    if ((event.target as Element).getAttribute("data-seat-id")) {
      return;
    }
    dragStateRef.current = {
      active: true,
      lastX: event.clientX,
      lastY: event.clientY,
    };
    setIsDragging(true);
  }, []);

  const handlePointerMove = useCallback((event: React.PointerEvent<SVGSVGElement>) => {
    if (!dragStateRef.current.active) return;
    const dx = event.clientX - dragStateRef.current.lastX;
    const dy = event.clientY - dragStateRef.current.lastY;
    dragStateRef.current.lastX = event.clientX;
    dragStateRef.current.lastY = event.clientY;
    setViewport((vp) => panViewport(vp, dx, dy));
  }, []);

  const handlePointerUp = useCallback(() => {
    dragStateRef.current.active = false;
    setIsDragging(false);
  }, []);

  return (
    <div
      className={cn(
        "flex flex-col gap-4 rounded-xl border border-slate-800 bg-slate-950 p-4 text-slate-100",
        className,
      )}
    >
      {/* Header & Zoom Controls */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-white">{renderModel.venueName}</h2>
          <p className="text-xs text-slate-400">
            {renderModel.summary.available} available · {renderModel.summary.reserved} held ·{" "}
            {renderModel.summary.sold} sold
            {renderModel.summary.obstructedCount > 0 &&
              ` · ${renderModel.summary.obstructedCount} obstructed-view`}
          </p>
        </div>

        <div className="flex items-center gap-1.5" role="toolbar" aria-label="Seat map controls">
          <button
            type="button"
            onClick={handleZoomOut}
            aria-label="Zoom out"
            className="inline-flex h-8 w-8 items-center justify-center rounded-md border border-slate-700 bg-slate-900 text-slate-200 hover:bg-slate-800"
          >
            <ZoomOut className="h-4 w-4" />
          </button>
          <span
            data-testid="seat-map-zoom-level"
            className="min-w-[3.5rem] text-center text-xs font-mono text-slate-300"
          >
            {Math.round(renderModel.viewport.zoom * 100)}%
          </span>
          <button
            type="button"
            onClick={handleZoomIn}
            aria-label="Zoom in"
            className="inline-flex h-8 w-8 items-center justify-center rounded-md border border-slate-700 bg-slate-900 text-slate-200 hover:bg-slate-800"
          >
            <ZoomIn className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={handleResetView}
            aria-label="Reset view"
            className="inline-flex h-8 items-center gap-1 rounded-md border border-slate-700 bg-slate-900 px-2.5 text-xs text-slate-200 hover:bg-slate-800"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Reset
          </button>
        </div>
      </div>

      {/* Pricing Tier Filter Legend */}
      <div className="flex flex-wrap items-center gap-2" role="group" aria-label="Pricing tiers">
        <button
          type="button"
          onClick={() => setFilterTierId(null)}
          aria-pressed={filterTierId === null}
          className={cn(
            "rounded-full border px-3 py-1 text-xs font-medium transition-colors",
            filterTierId === null
              ? "border-white bg-slate-800 text-white"
              : "border-slate-700 bg-slate-900 text-slate-300 hover:bg-slate-800",
          )}
        >
          All tiers
        </button>
        {mapState.tiers.map((tier) => {
          const active = filterTierId === tier.id;
          return (
            <button
              key={tier.id}
              type="button"
              onClick={() => setFilterTierId(active ? null : tier.id)}
              aria-pressed={active}
              className={cn(
                "inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-medium transition-colors",
                active
                  ? "border-white bg-slate-800 text-white"
                  : "border-slate-700 bg-slate-900 text-slate-300 hover:bg-slate-800",
              )}
            >
              <span
                className="h-2.5 w-2.5 rounded-full"
                style={{ backgroundColor: tier.color }}
                aria-hidden="true"
              />
              <span>{tier.name}</span>
              <span className="text-slate-400">
                {tier.currency} {tier.price.toFixed(2)}
              </span>
            </button>
          );
        })}
      </div>

      {/* Interactive SVG Canvas */}
      <div className="relative overflow-hidden rounded-lg border border-slate-800 bg-slate-900">
        <svg
          data-testid="seat-map-svg"
          viewBox={renderModel.viewBox}
          role="img"
          aria-label={`Interactive seat map for ${renderModel.venueName}`}
          onWheel={handleWheel}
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          onPointerLeave={handlePointerUp}
          className={cn(
            "h-[420px] w-full select-none touch-none",
            isDragging ? "cursor-grabbing" : "cursor-grab",
          )}
        >
          <g data-testid="seat-map-viewport" transform={renderModel.transform}>
            {/* Stage Banner */}
            <rect
              x={renderModel.viewport.width * 0.2}
              y={12}
              width={renderModel.viewport.width * 0.6}
              height={32}
              rx={8}
              fill="#1e293b"
              stroke="#475569"
              strokeWidth={1.5}
            />
            <text
              x={renderModel.viewport.width / 2}
              y={33}
              textAnchor="middle"
              fill="#e2e8f0"
              fontSize={13}
              fontWeight={600}
              letterSpacing={2}
            >
              {renderModel.stageLabel}
            </text>

            {/* Section Labels */}
            {renderModel.sections.map((sec) => (
              <text
                key={sec.section}
                x={sec.x}
                y={sec.y}
                textAnchor="middle"
                fill="#94a3b8"
                fontSize={11}
                fontWeight={600}
              >
                {sec.section}
              </text>
            ))}

            {/* Seats */}
            {renderModel.nodes.map((node) => (
              <g
                key={node.seat.id}
                data-seat-id={node.seat.id}
                data-seat-status={node.effectiveStatus}
                role="button"
                tabIndex={node.interactive ? 0 : -1}
                aria-label={node.ariaLabel}
                aria-disabled={!node.interactive}
                aria-pressed={node.effectiveStatus === "selected"}
                opacity={node.dimmed ? 0.25 : 1}
                onClick={() => handleToggleSeat(node)}
                onMouseEnter={() => setHoveredSeatId(node.seat.id)}
                onMouseLeave={() =>
                  setHoveredSeatId((cur) => (cur === node.seat.id ? null : cur))
                }
                onFocus={() => setHoveredSeatId(node.seat.id)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    handleToggleSeat(node);
                  }
                }}
                className={node.interactive ? "cursor-pointer" : "cursor-not-allowed"}
              >
                <circle
                  cx={node.seat.x}
                  cy={node.seat.y}
                  r={12}
                  fill={node.fill}
                  stroke={node.stroke}
                  strokeWidth={node.effectiveStatus === "selected" ? 2.5 : 1.5}
                />
                <text
                  x={node.seat.x}
                  y={node.seat.y + 3.5}
                  textAnchor="middle"
                  fill="#ffffff"
                  fontSize={8.5}
                  fontWeight={600}
                  pointerEvents="none"
                >
                  {node.label}
                </text>
                {node.hasObstructedWarning && (
                  <circle
                    data-testid={`obstructed-badge-${node.seat.id}`}
                    cx={node.seat.x + 9}
                    cy={node.seat.y - 9}
                    r={4}
                    fill="#f59e0b"
                    stroke="#0f172a"
                    strokeWidth={1}
                  >
                    <title>{node.warningText ?? "Obstructed view"}</title>
                  </circle>
                )}
              </g>
            ))}
          </g>
        </svg>

        {/* Live Seat Inspector Overlay */}
        {hoveredNode && (
          <div
            data-testid="seat-inspector"
            className="pointer-events-none absolute bottom-3 left-3 max-w-xs rounded-lg border border-slate-700 bg-slate-950/95 p-3 text-xs shadow-lg"
          >
            <div className="font-semibold text-white">
              Section {hoveredNode.seat.section} · Row {hoveredNode.seat.row} · Seat{" "}
              {hoveredNode.seat.number}
            </div>
            <div className="mt-0.5 text-slate-300">
              {hoveredNode.tier
                ? `${hoveredNode.tier.name} — ${hoveredNode.tier.currency} ${hoveredNode.tier.price.toFixed(2)}`
                : "Standard"}{" "}
              · <span className="capitalize">{hoveredNode.effectiveStatus}</span>
            </div>
            {hoveredNode.hasObstructedWarning && hoveredNode.warningText && (
              <div className="mt-1.5 flex items-start gap-1.5 text-amber-400">
                <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                <span>{hoveredNode.warningText}</span>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Feedback Error */}
      {feedbackError && (
        <div
          role="alert"
          className="rounded-lg border border-rose-500/40 bg-rose-950/50 px-3 py-2 text-xs text-rose-200"
        >
          {feedbackError}
        </div>
      )}

      {/* Obstructed View Warning Banner for Selected Seats */}
      {obstructedSelectedNodes.length > 0 && (
        <div
          role="alert"
          data-testid="obstructed-view-warning"
          className="flex items-start gap-2 rounded-lg border border-amber-500/50 bg-amber-950/40 px-3 py-2.5 text-xs text-amber-200"
        >
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
          <div>
            <p className="font-semibold text-amber-300">Obstructed-View Warning</p>
            <p className="mt-0.5">
              {obstructedSelectedNodes
                .map((n) => `${n.label} (${n.warningText})`)
                .join("; ")}
            </p>
          </div>
        </div>
      )}

      {/* Selected Seats & Temporary Hold Summary */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-slate-800 bg-slate-900/70 px-3.5 py-2.5 text-xs">
        <div className="flex flex-wrap items-center gap-2">
          <Ticket className="h-4 w-4 text-emerald-400" />
          {selectedNodes.length === 0 ? (
            <span className="text-slate-400">Select an available seat to hold it temporarily.</span>
          ) : (
            selectedNodes.map((node) => (
              <span
                key={node.seat.id}
                className="inline-flex items-center gap-1.5 rounded-md border border-emerald-500/40 bg-emerald-950/40 px-2 py-1 text-emerald-200"
              >
                <span>
                  {node.seat.section} {node.label}
                </span>
                {node.remainingHoldMs !== null && (
                  <span className="inline-flex items-center gap-0.5 font-mono text-[11px] text-amber-300">
                    <Clock className="h-3 w-3" />
                    {formatCountdown(node.remainingHoldMs)}
                  </span>
                )}
              </span>
            ))
          )}
        </div>
        <div className="font-semibold text-white">
          Total: {primaryCurrency} {totalPrice.toFixed(2)}
        </div>
      </div>
    </div>
  );
}
