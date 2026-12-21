/**
 * Ticket gifting helpers.
 *
 * Pure, dependency-free operations for wrapping purchased tickets with a
 * personal message, optional digital wrap styling/animation, and scheduled
 * delivery. The module deliberately keeps delivery persistence outside the
 * domain so a host application can send the resulting `TicketGift` to its
 * backend, email provider, or notification system.
 */

export type GiftDateInput = string | number | Date;

export type GiftWrapStyle = "classic" | "festive" | "minimal" | "custom";

export const GIFT_WRAP_STYLES: readonly GiftWrapStyle[] = [
  "classic",
  "festive",
  "minimal",
  "custom",
];

export type GiftDeliveryStatus =
  | "unscheduled"
  | "scheduled"
  | "delivered"
  | "cancelled"
  | "failed";

export type GiftAnimationPhase =
  | "idle"
  | "wrapping"
  | "wrapped"
  | "unwrapping"
  | "unwrapped";

export interface TicketGiftTicket {
  id: string;
  label: string;
  eventName?: string;
  eventDate?: string;
  section?: string;
  row?: string;
  seatNumber?: string | number;
  holderName?: string;
  price?: number;
  currency?: string;
  metadata?: Record<string, unknown>;
}

export interface TicketGiftTicketInputObject {
  id?: string;
  label?: string;
  name?: string;
  title?: string;
  eventName?: string;
  eventDate?: GiftDateInput;
  section?: string;
  row?: string;
  seat?: string | number;
  seatNumber?: string | number;
  number?: string | number;
  holderName?: string;
  recipientName?: string;
  price?: number;
  currency?: string;
  [key: string]: unknown;
}

export type TicketGiftTicketInput = string | TicketGiftTicketInputObject;
export type TicketGiftInput =
  | TicketGiftTicketInput
  | readonly TicketGiftTicketInput[];

export interface TicketGiftDelivery {
  /** ISO-8601 timestamp at which the gift should be delivered. */
  scheduledFor: string;
  /** UTC calendar date (`YYYY-MM-DD`) containing `scheduledFor`. */
  scheduledForDate: string;
  status: Exclude<GiftDeliveryStatus, "unscheduled">;
  timezone: "UTC";
}

export interface TicketGift {
  id: string;
  tickets: TicketGiftTicket[];
  ticketIds: string[];
  message: string;
  senderName?: string;
  recipientName?: string;
  recipientEmail?: string;
  giftWrap: boolean;
  wrapStyle: GiftWrapStyle | null;
  wrapColor: string | null;
  wrapAnimation: boolean;
  /** ISO-8601 scheduled delivery timestamp, or null when unscheduled. */
  deliveryDate: string | null;
  deliveryStatus: GiftDeliveryStatus;
  delivery: TicketGiftDelivery | null;
  createdAt: string;
  updatedAt: string;
}

export interface WrapTicketGiftOptions {
  message?: string;
  /** Alias for `message`, matching the product wording "custom message". */
  customMessage?: string;
  senderName?: string;
  recipientName?: string;
  recipientEmail?: string;
  /** Boolean enables/disables wrapping; a style string also selects the style. */
  giftWrap?: boolean | GiftWrapStyle;
  wrapAnimation?: boolean;
  /** Aliases for `wrapAnimation`. */
  giftWrapAnimation?: boolean;
  animation?: boolean;
  wrapStyle?: GiftWrapStyle;
  wrapColor?: string;
  /** Convenience option that schedules the gift immediately after wrapping. */
  deliveryDate?: GiftDateInput;
  deliveryTime?: string;
  id?: string;
  now?: GiftDateInput;
  allowPastDelivery?: boolean;
}

export interface ScheduleGiftDeliveryOptions {
  /** Reference time used for future-date validation. Defaults to `Date.now()`. */
  now?: GiftDateInput;
  /** Optional UTC `HH:mm` or `HH:mm:ss` time applied to the delivery date. */
  deliveryTime?: string;
  allowPast?: boolean;
  /** Alias for `allowPast`. */
  allowPastDelivery?: boolean;
}

export interface UnwrapGiftAnimationOptions {
  /** Total animation duration in milliseconds. Defaults to 1800ms. */
  durationMs?: number;
  /** Use a short crossfade instead of the full unwrap choreography. */
  reducedMotion?: boolean;
  now?: GiftDateInput;
}

export interface UnwrapGiftAnimationStep {
  id: "spin" | "lift-lid" | "release-bow" | "reveal-content";
  label: string;
  delayMs: number;
  durationMs: number;
}

export interface UnwrapGiftAnimation {
  id: string;
  giftId: string;
  phase: GiftAnimationPhase;
  durationMs: number;
  /** Same value as `durationMs`; retained for callers that use `duration`. */
  duration: number;
  durationSeconds: number;
  reducedMotion: boolean;
  steps: UnwrapGiftAnimationStep[];
  message: string;
  ticketCount: number;
  ticketIds: string[];
  startedAt: string;
  completesAt: string;
  deliveryStatus: GiftDeliveryStatus;
  scheduledFor: string | null;
  scheduledForDate: string | null;
  deliveryDue: boolean;
  canStart: boolean;
  classes: {
    container: string;
    lid: string;
    bow: string;
    reveal: string;
    sparkle: string;
  };
}

export const DEFAULT_GIFT_WRAP_COLOR = "#7c3aed";
export const DEFAULT_UNWRAP_DURATION_MS = 1800;
export const MAX_UNWRAP_DURATION_MS = 10_000;

export class TicketGiftError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "TicketGiftError";
  }
}

const DATE_ONLY_PATTERN = /^(\d{4})-(\d{2})-(\d{2})$/;
const NAIVE_DATE_TIME_PATTERN =
  /^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(?::\d{2}(?:\.\d{1,3})?)?$/;
const DELIVERY_TIME_PATTERN = /^([01]\d|2[0-3]):([0-5]\d)(?::([0-5]\d))?$/;

const RECOGNIZED_TICKET_KEYS = new Set([
  "id",
  "label",
  "name",
  "title",
  "eventName",
  "eventDate",
  "section",
  "row",
  "seat",
  "seatNumber",
  "number",
  "holderName",
  "recipientName",
  "price",
  "currency",
]);

function firstDefined<T>(...values: Array<T | null | undefined>): T | undefined {
  return values.find((value) => value !== null && value !== undefined);
}

function firstNonEmptyString(
  ...values: Array<string | null | undefined>
): string | undefined {
  for (const value of values) {
    if (typeof value === "string" && value.trim().length > 0) {
      return value.trim();
    }
  }
  return undefined;
}

function parseGiftDateInput(value: GiftDateInput): Date | null {
  if (value instanceof Date) {
    return Number.isNaN(value.getTime()) ? null : new Date(value.getTime());
  }

  if (typeof value === "number") {
    if (!Number.isFinite(value)) return null;
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? null : date;
  }

  if (typeof value !== "string") return null;
  const trimmed = value.trim();
  if (!trimmed) return null;

  const dateOnly = DATE_ONLY_PATTERN.exec(trimmed);
  if (dateOnly) {
    const year = Number(dateOnly[1]);
    const month = Number(dateOnly[2]);
    const day = Number(dateOnly[3]);
    const timestamp = Date.UTC(year, month - 1, day);
    const parsed = new Date(timestamp);
    const valid =
      parsed.getUTCFullYear() === year &&
      parsed.getUTCMonth() === month - 1 &&
      parsed.getUTCDate() === day;
    return valid ? parsed : null;
  }

  // Naive ISO-like date-times are interpreted as UTC so scheduling behaves the
  // same for every user and test runner regardless of the host timezone.
  const normalized = NAIVE_DATE_TIME_PATTERN.test(trimmed)
    ? `${trimmed.replace(" ", "T")}Z`
    : trimmed;
  const parsed = new Date(normalized);
  return Number.isNaN(parsed.getTime()) ? null : parsed;
}

function requireGiftDate(value: GiftDateInput, label: string): Date {
  const parsed = parseGiftDateInput(value);
  if (!parsed) {
    throw new TicketGiftError(`${label} must be a valid date`);
  }
  return parsed;
}

function toIsoString(date: Date): string {
  return date.toISOString();
}

function optionalIsoString(value: GiftDateInput | undefined): string | undefined {
  if (value === undefined) return undefined;
  const parsed = parseGiftDateInput(value);
  return parsed ? toIsoString(parsed) : undefined;
}

function normalizeSeatNumber(value: unknown): string | number | undefined {
  if (typeof value === "string" && value.trim()) return value.trim();
  if (typeof value === "number" && Number.isFinite(value)) return value;
  return undefined;
}

function normalizeTicket(
  input: TicketGiftTicketInput,
  index: number,
): TicketGiftTicket {
  if (typeof input === "string") {
    const label = input.trim();
    if (!label) {
      throw new TicketGiftError(`Ticket at index ${index} must not be empty`);
    }
    return { id: `ticket-${index + 1}`, label };
  }

  if (!input || typeof input !== "object") {
    throw new TicketGiftError(`Ticket at index ${index} is invalid`);
  }

  const raw = input as TicketGiftTicketInputObject;
  const section = firstNonEmptyString(raw.section);
  const row = firstNonEmptyString(raw.row);
  const seatNumber = normalizeSeatNumber(
    firstDefined(raw.seatNumber, raw.seat, raw.number),
  );
  const rowAndSeat = [row, seatNumber]
    .filter((part) => part !== undefined && part !== "")
    .join("");
  const seatLabel = [section, rowAndSeat || undefined]
    .filter((part): part is string => Boolean(part))
    .join(" ");

  const label =
    firstNonEmptyString(raw.label, raw.name, raw.title) ??
    (seatLabel || undefined) ??
    firstNonEmptyString(raw.eventName) ??
    `Ticket ${index + 1}`;

  const id = firstNonEmptyString(raw.id) ?? `ticket-${index + 1}`;
  const eventDate = optionalIsoString(raw.eventDate);
  const price =
    typeof raw.price === "number" && Number.isFinite(raw.price)
      ? raw.price
      : undefined;

  const metadata = Object.fromEntries(
    Object.entries(raw).filter(
      ([key, value]) =>
        !RECOGNIZED_TICKET_KEYS.has(key) && value !== undefined,
    ),
  );

  return {
    id,
    label,
    ...(firstNonEmptyString(raw.eventName)
      ? { eventName: firstNonEmptyString(raw.eventName) }
      : {}),
    ...(eventDate ? { eventDate } : {}),
    ...(section ? { section } : {}),
    ...(row ? { row } : {}),
    ...(seatNumber !== undefined ? { seatNumber } : {}),
    ...(firstNonEmptyString(raw.holderName)
      ? { holderName: firstNonEmptyString(raw.holderName) }
      : {}),
    ...(price !== undefined ? { price } : {}),
    ...(firstNonEmptyString(raw.currency)
      ? { currency: firstNonEmptyString(raw.currency)!.toUpperCase() }
      : {}),
    ...(Object.keys(metadata).length > 0 ? { metadata } : {}),
  };
}

function normalizeTickets(input: TicketGiftInput): TicketGiftTicket[] {
  const list = Array.isArray(input) ? input : [input];
  if (list.length === 0) {
    throw new TicketGiftError("At least one ticket is required");
  }
  return list.map((ticket, index) => normalizeTicket(ticket, index));
}

function normalizeWrapStyle(value: GiftWrapStyle | undefined, label: string): GiftWrapStyle {
  if (value === undefined) return "classic";
  if (!GIFT_WRAP_STYLES.includes(value)) {
    throw new TicketGiftError(`${label} must be one of: ${GIFT_WRAP_STYLES.join(", ")}`);
  }
  return value;
}

function isTicketGift(value: unknown): value is TicketGift {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<TicketGift>;
  return (
    Array.isArray(candidate.tickets) &&
    typeof candidate.message === "string" &&
    typeof candidate.giftWrap === "boolean" &&
    typeof candidate.deliveryStatus === "string"
  );
}

function cloneTicket(ticket: TicketGiftTicket): TicketGiftTicket {
  return {
    ...ticket,
    ...(ticket.metadata ? { metadata: { ...ticket.metadata } } : {}),
  };
}

function cloneGift(gift: TicketGift): TicketGift {
  return {
    ...gift,
    tickets: gift.tickets.map(cloneTicket),
    ticketIds: [...gift.ticketIds],
    ...(gift.delivery ? { delivery: { ...gift.delivery } } : {}),
  };
}

function resolveWrapOptions(options: WrapTicketGiftOptions) {
  const giftWrapOption = options.giftWrap;
  const wrapEnabled =
    typeof giftWrapOption === "string"
      ? true
      : giftWrapOption !== false;

  const styleFromOption =
    typeof giftWrapOption === "string"
      ? normalizeWrapStyle(giftWrapOption, "giftWrap")
      : undefined;
  const wrapStyle = wrapEnabled
    ? normalizeWrapStyle(options.wrapStyle ?? styleFromOption, "wrapStyle")
    : null;
  const wrapColor = wrapEnabled
    ? (options.wrapColor?.trim() || DEFAULT_GIFT_WRAP_COLOR)
    : null;
  const wrapAnimation = wrapEnabled
    ? (options.wrapAnimation ??
      options.giftWrapAnimation ??
      options.animation ??
      true)
    : false;

  return { wrapEnabled, wrapStyle, wrapColor, wrapAnimation };
}

function createGiftId(now: Date): string {
  const random =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : Math.random().toString(36).slice(2, 10);
  return `gift-${now.getTime().toString(36)}-${random}`;
}

/**
 * Wrap one or more tickets as a gift with an optional personal message and
 * digital wrap treatment.
 *
 * `tickets` may be a single ticket or an array. Ticket inputs can be simple
 * strings (used as both ID and label), objects with `id`/`label`/seat fields,
 * or existing seat-map objects; unrecognized fields are preserved under
 * `metadata`.
 */
export function wrap_ticket_gift(
  tickets: TicketGiftInput,
  options: WrapTicketGiftOptions | string = {},
  legacyOptions: WrapTicketGiftOptions = {},
): TicketGift {
  const normalizedOptions: WrapTicketGiftOptions =
    typeof options === "string"
      ? { ...legacyOptions, message: options }
      : { ...options };

  const now = requireGiftDate(normalizedOptions.now ?? Date.now(), "now");
  const normalizedTickets = normalizeTickets(tickets);
  const { wrapEnabled, wrapStyle, wrapColor, wrapAnimation } =
    resolveWrapOptions(normalizedOptions);
  const message = firstNonEmptyString(
    normalizedOptions.message,
    normalizedOptions.customMessage,
  ) ?? "";

  const gift: TicketGift = {
    id: firstNonEmptyString(normalizedOptions.id) ?? createGiftId(now),
    tickets: normalizedTickets,
    ticketIds: normalizedTickets.map((ticket) => ticket.id),
    message,
    ...(firstNonEmptyString(normalizedOptions.senderName)
      ? { senderName: firstNonEmptyString(normalizedOptions.senderName) }
      : {}),
    ...(firstNonEmptyString(normalizedOptions.recipientName)
      ? { recipientName: firstNonEmptyString(normalizedOptions.recipientName) }
      : {}),
    ...(firstNonEmptyString(normalizedOptions.recipientEmail)
      ? { recipientEmail: firstNonEmptyString(normalizedOptions.recipientEmail) }
      : {}),
    giftWrap: wrapEnabled,
    wrapStyle,
    wrapColor,
    wrapAnimation,
    deliveryDate: null,
    deliveryStatus: "unscheduled",
    delivery: null,
    createdAt: toIsoString(now),
    updatedAt: toIsoString(now),
  };

  if (normalizedOptions.deliveryDate !== undefined) {
    return schedule_gift_delivery(gift, normalizedOptions.deliveryDate, {
      now,
      deliveryTime: normalizedOptions.deliveryTime,
      allowPast: normalizedOptions.allowPastDelivery,
    });
  }

  return gift;
}

function applyDeliveryTime(date: Date, deliveryTime: string): Date {
  const match = DELIVERY_TIME_PATTERN.exec(deliveryTime.trim());
  if (!match) {
    throw new TicketGiftError(
      "deliveryTime must be a valid UTC time in HH:mm or HH:mm:ss format",
    );
  }

  return new Date(
    Date.UTC(
      date.getUTCFullYear(),
      date.getUTCMonth(),
      date.getUTCDate(),
      Number(match[1]),
      Number(match[2]),
      Number(match[3] ?? 0),
    ),
  );
}

/**
 * Schedule delivery of a wrapped gift for a specific date.
 *
 * Accepts either an existing `TicketGift` or raw ticket input (which is first
 * wrapped with default options). Date-only strings such as `2026-12-25` are
 * interpreted as UTC midnight unless `deliveryTime` (or a time string passed
 * as `options`) supplies a UTC time. Scheduling in the past is rejected unless
 * `allowPast`/`allowPastDelivery` is true.
 */
export function schedule_gift_delivery(
  gift: TicketGift | TicketGiftInput,
  deliveryDate: GiftDateInput,
  options: ScheduleGiftDeliveryOptions | string = {},
): TicketGift {
  const normalizedOptions: ScheduleGiftDeliveryOptions =
    typeof options === "string" ? { deliveryTime: options } : options;
  const now = requireGiftDate(normalizedOptions.now ?? Date.now(), "now");
  const allowPast =
    normalizedOptions.allowPast ?? normalizedOptions.allowPastDelivery ?? false;
  const base = isTicketGift(gift)
    ? cloneGift(gift)
    : wrap_ticket_gift(gift, { now });

  if (base.deliveryStatus === "delivered" || base.deliveryStatus === "cancelled") {
    throw new TicketGiftError(
      `Cannot schedule a gift with delivery status "${base.deliveryStatus}"`,
    );
  }

  let scheduledFor = requireGiftDate(deliveryDate, "deliveryDate");
  if (normalizedOptions.deliveryTime !== undefined) {
    scheduledFor = applyDeliveryTime(scheduledFor, normalizedOptions.deliveryTime);
  }

  if (!allowPast && scheduledFor.getTime() <= now.getTime()) {
    throw new TicketGiftError("deliveryDate must be in the future");
  }

  const scheduledForIso = toIsoString(scheduledFor);
  return {
    ...base,
    deliveryDate: scheduledForIso,
    deliveryStatus: "scheduled",
    delivery: {
      scheduledFor: scheduledForIso,
      scheduledForDate: scheduledForIso.slice(0, 10),
      status: "scheduled",
      timezone: "UTC",
    },
    updatedAt: toIsoString(now),
  };
}

/** Return true when a gift has no schedule or its scheduled time has arrived. */
export function is_gift_delivery_due(
  gift: TicketGift,
  now: GiftDateInput = Date.now(),
): boolean {
  const reference = parseGiftDateInput(now);
  if (!reference) return false;
  const scheduledFor = gift.delivery?.scheduledFor ?? gift.deliveryDate;
  if (!scheduledFor) return true;
  const scheduled = parseGiftDateInput(scheduledFor);
  if (!scheduled) return false;
  return scheduled.getTime() <= reference.getTime();
}

function buildAnimationSteps(
  durationMs: number,
  reducedMotion: boolean,
): UnwrapGiftAnimationStep[] {
  if (reducedMotion) {
    return [
      {
        id: "reveal-content",
        label: "Reveal gift contents",
        delayMs: 0,
        durationMs,
      },
    ];
  }

  return [
    {
      id: "spin",
      label: "Spin the gift",
      delayMs: 0,
      durationMs: Math.round(durationMs * 0.25),
    },
    {
      id: "lift-lid",
      label: "Lift the lid",
      delayMs: Math.round(durationMs * 0.2),
      durationMs: Math.round(durationMs * 0.3),
    },
    {
      id: "release-bow",
      label: "Release the bow",
      delayMs: Math.round(durationMs * 0.35),
      durationMs: Math.round(durationMs * 0.3),
    },
    {
      id: "reveal-content",
      label: "Reveal ticket and message",
      delayMs: Math.round(durationMs * 0.55),
      durationMs: Math.round(durationMs * 0.45),
    },
  ];
}

/**
 * Build the digital unwrap animation descriptor for a wrapped gift.
 *
 * The function is pure: it does not mutate the gift or advance delivery state.
 * `options` may be an options object or a number shorthand for `durationMs`.
 * Components can use `durationMs`, `steps`, and `classes` to drive CSS
 * animation, while `deliveryDue`/`canStart` communicate whether a scheduled
 * gift may be opened yet.
 */
export function unwrap_gift_animation(
  gift: TicketGift | TicketGiftInput,
  options: UnwrapGiftAnimationOptions | number = {},
): UnwrapGiftAnimation {
  const normalizedOptions: UnwrapGiftAnimationOptions =
    typeof options === "number" ? { durationMs: options } : options;
  const now = requireGiftDate(normalizedOptions.now ?? Date.now(), "now");
  const base = isTicketGift(gift) ? gift : wrap_ticket_gift(gift, { now });
  const requestedDuration =
    normalizedOptions.durationMs ?? DEFAULT_UNWRAP_DURATION_MS;
  if (
    !Number.isFinite(requestedDuration) ||
    requestedDuration <= 0 ||
    requestedDuration > MAX_UNWRAP_DURATION_MS
  ) {
    throw new TicketGiftError(
      `durationMs must be greater than 0 and at most ${MAX_UNWRAP_DURATION_MS}`,
    );
  }

  const reducedMotion = normalizedOptions.reducedMotion ?? false;
  const durationMs = reducedMotion
    ? Math.min(requestedDuration, 300)
    : requestedDuration;
  const hasAnimation = base.giftWrap && base.wrapAnimation;
  const deliveryDue = is_gift_delivery_due(base, now);
  const scheduledFor = base.delivery?.scheduledFor ?? base.deliveryDate;
  const scheduledForDate = base.delivery?.scheduledForDate ?? null;

  return {
    id: `unwrap-${base.id}`,
    giftId: base.id,
    phase: hasAnimation ? "unwrapping" : "unwrapped",
    durationMs: hasAnimation ? durationMs : 0,
    duration: hasAnimation ? durationMs : 0,
    durationSeconds: hasAnimation ? durationMs / 1000 : 0,
    reducedMotion,
    steps: hasAnimation ? buildAnimationSteps(durationMs, reducedMotion) : [],
    message: base.message,
    ticketCount: base.tickets.length,
    ticketIds: [...base.ticketIds],
    startedAt: toIsoString(now),
    completesAt: toIsoString(new Date(now.getTime() + (hasAnimation ? durationMs : 0))),
    deliveryStatus: base.deliveryStatus,
    scheduledFor,
    scheduledForDate,
    deliveryDue,
    canStart: base.deliveryStatus !== "cancelled" && deliveryDue,
    classes: {
      container: "gift-unwrap",
      lid: "gift-lid",
      bow: "gift-bow",
      reveal: "gift-reveal",
      sparkle: "gift-sparkle",
    },
  };
}
