/**
 * Core data structures and pure functions for the interactive SVG seat
 * selection map with real-time availability, pricing tiers, obstructed-view
 * warnings, and temporary seat reservations (Issue #2300).
 */

export type SeatStatus = "available" | "reserved" | "sold" | "selected";

export interface PricingTier {
  id: string;
  name: string;
  price: number;
  currency: string;
  color: string;
}

export interface Seat {
  id: string;
  section: string;
  row: string;
  number: number;
  x: number;
  y: number;
  tierId: string;
  status: SeatStatus;
  obstructedView?: boolean;
  obstructionReason?: string;
  reservedBy?: string;
  reservationExpiresAt?: number;
}

export interface SeatMapViewport {
  zoom: number;
  panX: number;
  panY: number;
  minZoom: number;
  maxZoom: number;
  width: number;
  height: number;
}

export interface SeatReservation {
  seatId: string;
  holderId: string;
  reservedAt: number;
  expiresAt: number;
  ttlMs: number;
}

export interface SeatMapState {
  eventId: string;
  venueName: string;
  stageLabel?: string;
  width: number;
  height: number;
  tiers: PricingTier[];
  seats: Seat[];
}

export interface RenderSeatMapOptions {
  /** Current timestamp in epoch milliseconds (defaults to `Date.now()`). */
  now?: number;
  /** Currently authenticated buyer/session identifier. */
  currentUserId?: string;
  /** Optional explicit set/list of seat IDs selected by the current user. */
  selectedSeatIds?: ReadonlySet<string> | readonly string[];
  /** Optional pricing tier ID to highlight while dimming other tiers. */
  filterTierId?: string | null;
}

export interface RenderedSeatNode {
  seat: Seat;
  effectiveStatus: SeatStatus;
  tier: PricingTier | null;
  fill: string;
  stroke: string;
  label: string;
  ariaLabel: string;
  interactive: boolean;
  dimmed: boolean;
  hasObstructedWarning: boolean;
  warningText: string | null;
  remainingHoldMs: number | null;
}

export interface SeatAvailabilitySummary {
  total: number;
  available: number;
  reserved: number;
  sold: number;
  selected: number;
  obstructedCount: number;
}

export interface SectionLabelAnchor {
  section: string;
  x: number;
  y: number;
}

export interface RenderedSeatMapModel {
  eventId: string;
  venueName: string;
  stageLabel: string;
  viewBox: string;
  transform: string;
  viewport: SeatMapViewport;
  nodes: RenderedSeatNode[];
  sections: SectionLabelAnchor[];
  summary: SeatAvailabilitySummary;
}

export type ReserveSeatResult =
  | {
      ok: true;
      seats: Seat[];
      reservation: SeatReservation;
    }
  | {
      ok: false;
      seats: Seat[];
      error: string;
    };

export interface ReleaseExpiredResult {
  seats: Seat[];
  releasedSeatIds: string[];
}

/** Default temporary seat hold duration: 5 minutes. */
export const DEFAULT_RESERVATION_TTL_MS = 5 * 60 * 1000;
export const DEFAULT_MIN_ZOOM = 0.5;
export const DEFAULT_MAX_ZOOM = 3.5;

const COLOR_RESERVED_OTHER = "#94a3b8";
const COLOR_RESERVED_SELF = "#f59e0b";
const COLOR_SOLD = "#334155";
const COLOR_SELECTED = "#22c55e";
const COLOR_FALLBACK_AVAILABLE = "#3b82f6";
const COLOR_OBSTRUCTED_STROKE = "#f59e0b";

export function createDefaultViewport(
  width: number,
  height: number,
  minZoom = DEFAULT_MIN_ZOOM,
  maxZoom = DEFAULT_MAX_ZOOM,
): SeatMapViewport {
  return {
    zoom: 1,
    panX: 0,
    panY: 0,
    minZoom,
    maxZoom,
    width: Math.max(1, width),
    height: Math.max(1, height),
  };
}

export function clampViewport(viewport: SeatMapViewport): SeatMapViewport {
  const minZoom = Math.max(0.1, viewport.minZoom);
  const maxZoom = Math.max(minZoom, viewport.maxZoom);
  const zoom = Math.min(maxZoom, Math.max(minZoom, viewport.zoom));
  const width = Math.max(1, viewport.width);
  const height = Math.max(1, viewport.height);

  // Keep the map reachable within reasonable pan bounds relative to canvas size.
  const maxPanX = width * zoom;
  const maxPanY = height * zoom;
  const panX = Math.min(maxPanX, Math.max(-maxPanX, viewport.panX));
  const panY = Math.min(maxPanY, Math.max(-maxPanY, viewport.panY));

  return { zoom, panX, panY, minZoom, maxZoom, width, height };
}

export function zoomViewport(
  viewport: SeatMapViewport,
  delta: number,
): SeatMapViewport {
  return clampViewport({
    ...viewport,
    zoom: Number((viewport.zoom + delta).toFixed(3)),
  });
}

export function panViewport(
  viewport: SeatMapViewport,
  dx: number,
  dy: number,
): SeatMapViewport {
  return clampViewport({
    ...viewport,
    panX: viewport.panX + dx,
    panY: viewport.panY + dy,
  });
}

function isReservationExpired(seat: Seat, now: number): boolean {
  return (
    seat.status === "reserved" &&
    typeof seat.reservationExpiresAt === "number" &&
    seat.reservationExpiresAt <= now
  );
}

/**
 * Release all expired temporary seat reservations, returning an updated seat
 * list along with the IDs of every seat freed back to `"available"`.
 */
export function release_expired_reservation(
  seats: readonly Seat[],
  now: number = Date.now(),
): ReleaseExpiredResult {
  const releasedSeatIds: string[] = [];
  let changed = false;

  const nextSeats = seats.map((seat) => {
    if (!isReservationExpired(seat, now)) {
      return seat;
    }
    changed = true;
    releasedSeatIds.push(seat.id);
    const {
      reservedBy: _removedHolder,
      reservationExpiresAt: _removedExpiry,
      ...rest
    } = seat;
    return {
      ...rest,
      status: "available" as const,
    };
  });

  return {
    seats: changed ? nextSeats : [...seats],
    releasedSeatIds,
  };
}

/**
 * Temporarily reserve a seat for `holderId` for `ttlMs` milliseconds during
 * ticket checkout.
 *
 * * Automatically frees an expired hold on the target seat before checking
 *   availability.
 * * Rejects sold seats or seats actively held by a different user.
 * * Refreshing an active hold owned by the same `holderId` extends its expiry.
 */
export function reserve_seat_temporarily(
  seats: readonly Seat[],
  seatId: string,
  holderId: string,
  ttlMs: number = DEFAULT_RESERVATION_TTL_MS,
  now: number = Date.now(),
): ReserveSeatResult {
  const trimmedHolder = holderId.trim();
  if (!trimmedHolder) {
    return { ok: false, seats: [...seats], error: "holderId must not be empty" };
  }
  if (!Number.isFinite(ttlMs) || ttlMs <= 0) {
    return { ok: false, seats: [...seats], error: "ttlMs must be greater than zero" };
  }

  const { seats: cleanedSeats } = release_expired_reservation(seats, now);
  const idx = cleanedSeats.findIndex((s) => s.id === seatId);
  if (idx === -1) {
    return { ok: false, seats: cleanedSeats, error: `Seat "${seatId}" not found` };
  }

  const target = cleanedSeats[idx];
  if (target.status === "sold") {
    return {
      ok: false,
      seats: cleanedSeats,
      error: `Seat "${seatId}" is already sold`,
    };
  }

  if (
    target.status === "reserved" &&
    target.reservedBy &&
    target.reservedBy !== trimmedHolder
  ) {
    return {
      ok: false,
      seats: cleanedSeats,
      error: `Seat "${seatId}" is currently reserved by another buyer`,
    };
  }

  const expiresAt = now + ttlMs;
  const updatedSeat: Seat = {
    ...target,
    status: "reserved",
    reservedBy: trimmedHolder,
    reservationExpiresAt: expiresAt,
  };

  const nextSeats = cleanedSeats.slice();
  nextSeats[idx] = updatedSeat;

  return {
    ok: true,
    seats: nextSeats,
    reservation: {
      seatId,
      holderId: trimmedHolder,
      reservedAt: now,
      expiresAt,
      ttlMs,
    },
  };
}

/**
 * Build the SVG render model for a zoomable, pannable seat map showing live
 * availability, pricing tiers, and obstructed-view warnings.
 */
export function render_seat_map(
  state: SeatMapState,
  viewport: SeatMapViewport,
  options: RenderSeatMapOptions = {},
): RenderedSeatMapModel {
  const now = options.now ?? Date.now();
  const currentUserId = options.currentUserId;
  const filterTierId = options.filterTierId ?? null;
  const selectedSet: ReadonlySet<string> =
    options.selectedSeatIds instanceof Set
      ? options.selectedSeatIds
      : new Set(options.selectedSeatIds ?? []);

  const clamped = clampViewport(viewport);
  const tierById = new Map<string, PricingTier>();
  for (const tier of state.tiers) {
    tierById.set(tier.id, tier);
  }

  const summary: SeatAvailabilitySummary = {
    total: state.seats.length,
    available: 0,
    reserved: 0,
    sold: 0,
    selected: 0,
    obstructedCount: 0,
  };

  const sectionBuckets = new Map<string, { minX: number; maxX: number; minY: number }>();

  const nodes: RenderedSeatNode[] = state.seats.map((seat) => {
    const tier = tierById.get(seat.tierId) ?? null;
    const expired = isReservationExpired(seat, now);

    let effectiveStatus: SeatStatus = expired ? "available" : seat.status;
    if (
      selectedSet.has(seat.id) &&
      effectiveStatus !== "sold" &&
      !(
        effectiveStatus === "reserved" &&
        seat.reservedBy &&
        currentUserId &&
        seat.reservedBy !== currentUserId
      )
    ) {
      effectiveStatus = "selected";
    }

    const ownedByCurrentUser =
      effectiveStatus === "selected" ||
      (effectiveStatus === "reserved" &&
        Boolean(currentUserId) &&
        seat.reservedBy === currentUserId);

    switch (effectiveStatus) {
      case "available":
        summary.available += 1;
        break;
      case "reserved":
        summary.reserved += 1;
        break;
      case "sold":
        summary.sold += 1;
        break;
      case "selected":
        summary.selected += 1;
        break;
    }

    const hasObstructedWarning = Boolean(seat.obstructedView);
    if (hasObstructedWarning) {
      summary.obstructedCount += 1;
    }

    const warningText = hasObstructedWarning
      ? seat.obstructionReason?.trim() || "Obstructed view: sightline may be partially blocked"
      : null;

    const fill =
      effectiveStatus === "selected"
        ? COLOR_SELECTED
        : effectiveStatus === "sold"
          ? COLOR_SOLD
          : effectiveStatus === "reserved"
            ? ownedByCurrentUser
              ? COLOR_RESERVED_SELF
              : COLOR_RESERVED_OTHER
            : (tier?.color ?? COLOR_FALLBACK_AVAILABLE);

    const stroke =
      effectiveStatus === "selected"
        ? "#ffffff"
        : hasObstructedWarning
          ? COLOR_OBSTRUCTED_STROKE
          : "#0f172a";

    const interactive =
      effectiveStatus === "available" ||
      effectiveStatus === "selected" ||
      ownedByCurrentUser;

    const dimmed = Boolean(filterTierId && seat.tierId !== filterTierId);

    const remainingHoldMs =
      !expired &&
      seat.status === "reserved" &&
      typeof seat.reservationExpiresAt === "number"
        ? Math.max(0, seat.reservationExpiresAt - now)
        : null;

    const priceLabel = tier ? `${tier.currency} ${tier.price.toFixed(2)}` : "Standard";
    const statusLabel =
      effectiveStatus === "reserved" && ownedByCurrentUser
        ? "temporarily reserved by you"
        : effectiveStatus;

    const ariaLabel = [
      `Section ${seat.section}, Row ${seat.row}, Seat ${seat.number}`,
      tier ? `${tier.name} (${priceLabel})` : priceLabel,
      `Status: ${statusLabel}`,
      warningText ? `Warning: ${warningText}` : null,
    ]
      .filter(Boolean)
      .join(". ");

    const bucket = sectionBuckets.get(seat.section);
    if (!bucket) {
      sectionBuckets.set(seat.section, { minX: seat.x, maxX: seat.x, minY: seat.y });
    } else {
      bucket.minX = Math.min(bucket.minX, seat.x);
      bucket.maxX = Math.max(bucket.maxX, seat.x);
      bucket.minY = Math.min(bucket.minY, seat.y);
    }

    return {
      seat,
      effectiveStatus,
      tier,
      fill,
      stroke,
      label: `${seat.row}${seat.number}`,
      ariaLabel,
      interactive,
      dimmed,
      hasObstructedWarning,
      warningText,
      remainingHoldMs,
    };
  });

  const sections: SectionLabelAnchor[] = Array.from(sectionBuckets.entries()).map(
    ([section, b]) => ({
      section,
      x: (b.minX + b.maxX) / 2,
      y: Math.max(18, b.minY - 26),
    }),
  );

  return {
    eventId: state.eventId,
    venueName: state.venueName,
    stageLabel: state.stageLabel?.trim() || "STAGE",
    viewBox: `0 0 ${clamped.width} ${clamped.height}`,
    transform: `translate(${clamped.panX}, ${clamped.panY}) scale(${clamped.zoom})`,
    viewport: clamped,
    nodes,
    sections,
    summary,
  };
}
