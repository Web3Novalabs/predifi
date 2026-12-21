"use client";

/**
 * TicketGiftPanel
 *
 * User-facing gift composer for ticket checkout or ticket wallet views. It
 * wraps tickets with a custom message, optional digital wrap/unwrap animation,
 * and optional scheduled delivery, then exposes the resulting `TicketGift` to
 * the host through `onGiftCreated`.
 */

import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  CalendarClock,
  Gift,
  Mail,
  Send,
  Sparkles,
  Ticket,
  User,
} from "lucide-react";
import {
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
  Checkbox,
  Input,
} from "@/components/ui";
import { formatUtcDateTime } from "@/lib/date";
import { cn } from "@/lib/utils";
import {
  is_gift_delivery_due,
  schedule_gift_delivery,
  unwrap_gift_animation,
  wrap_ticket_gift,
  type TicketGift,
  type TicketGiftTicketInput,
} from "@/lib/ticketGifts";

export {
  is_gift_delivery_due,
  schedule_gift_delivery,
  unwrap_gift_animation,
  wrap_ticket_gift,
};
export { TicketGiftError } from "@/lib/ticketGifts";
export type {
  GiftAnimationPhase,
  GiftDeliveryStatus,
  GiftWrapStyle,
  TicketGift,
  TicketGiftDelivery,
  TicketGiftInput,
  TicketGiftTicket,
  TicketGiftTicketInput,
  UnwrapGiftAnimation,
  UnwrapGiftAnimationOptions,
  UnwrapGiftAnimationStep,
  WrapTicketGiftOptions,
  ScheduleGiftDeliveryOptions,
} from "@/lib/ticketGifts";

export interface TicketGiftPanelProps {
  /** Tickets to include in the gift. Strings or ticket/seat-like objects. */
  tickets: readonly TicketGiftTicketInput[];
  /** Called after a valid gift has been wrapped and optionally scheduled. */
  onGiftCreated?: (gift: TicketGift) => void;
  defaultMessage?: string;
  defaultSenderName?: string;
  defaultRecipientName?: string;
  /** Initial `YYYY-MM-DD` value for the optional delivery date input. */
  defaultDeliveryDate?: string;
  className?: string;
}

type GiftPanelPhase = "compose" | "wrapped" | "unwrapping" | "unwrapped";

function ticketInputLabel(ticket: TicketGiftTicketInput, index: number): string {
  if (typeof ticket === "string") {
    return ticket.trim() || `Ticket ${index + 1}`;
  }

  const raw = ticket as Record<string, unknown>;
  const direct = [raw.label, raw.name, raw.title, raw.eventName, raw.id]
    .find((value): value is string => typeof value === "string" && value.trim().length > 0);
  if (direct) return direct.trim();

  const seatParts = [raw.section, raw.row, raw.seatNumber ?? raw.seat ?? raw.number]
    .filter((value) => value !== undefined && value !== null && value !== "")
    .map(String);
  if (seatParts.length > 0) return seatParts.join(" ");

  return `Ticket ${index + 1}`;
}

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || !window.matchMedia) return false;
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function WrappedGiftPreview({
  gift,
  phase,
  deliveryDue,
  onUnwrap,
}: {
  gift: TicketGift;
  phase: Exclude<GiftPanelPhase, "compose" | "unwrapped">;
  deliveryDue: boolean;
  onUnwrap: () => void;
}) {
  const unwrapping = phase === "unwrapping";
  const scheduledLabel = gift.delivery?.scheduledFor
    ? formatUtcDateTime(gift.delivery.scheduledFor)
    : null;

  if (!gift.giftWrap) {
    return (
      <div className="flex flex-col items-center gap-5">
        <div className="flex h-64 w-64 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-slate-700 bg-slate-900/60 p-6 text-center">
          <Gift className="h-10 w-10 text-slate-500" />
          <div className="text-sm font-medium text-slate-300">Gift delivery</div>
          <div className="text-xs text-slate-500">
            {gift.tickets.length === 1 ? "1 ticket" : `${gift.tickets.length} tickets`}
            {gift.message ? " · Message attached" : ""}
          </div>
        </div>

        {scheduledLabel && (
          <div className="inline-flex items-center gap-2 rounded-full border border-sky-500/30 bg-sky-500/10 px-3 py-1.5 text-xs font-medium text-sky-200">
            <CalendarClock className="h-3.5 w-3.5" />
            Scheduled for {scheduledLabel} UTC
          </div>
        )}

        {phase === "wrapped" && (
          <div className="flex flex-col items-center gap-2 text-center">
            <Button type="button" onClick={onUnwrap} disabled={!deliveryDue}>
              <Gift className="h-4 w-4" />
              Reveal gift
            </Button>
            {!deliveryDue && (
              <p className="text-xs text-slate-400">
                This gift stays sealed until its scheduled delivery time.
              </p>
            )}
          </div>
        )}
      </div>
    );
  }

  return (
    <div className="flex flex-col items-center gap-5">
      <div
        key={gift.id}
        data-testid="wrapped-gift"
        className={cn(
          "relative h-64 w-64",
          phase === "wrapped" && "animate-gift-wrap-in",
        )}
      >
        {unwrapping && (
          <div className="absolute inset-x-7 top-9 z-40 animate-gift-reveal rounded-xl border border-slate-200 bg-white p-4 text-slate-900 shadow-2xl">
            <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wide text-slate-500">
              <Ticket className="h-4 w-4 text-primary" />
              {gift.tickets.length === 1 ? "Ticket revealed" : `${gift.tickets.length} tickets revealed`}
            </div>
            <div className="mt-3 space-y-1.5">
              {gift.tickets.slice(0, 3).map((ticket) => (
                <div key={ticket.id} className="truncate text-sm font-medium">
                  {ticket.label}
                </div>
              ))}
              {gift.tickets.length > 3 && (
                <div className="text-xs text-slate-500">
                  +{gift.tickets.length - 3} more
                </div>
              )}
            </div>
          </div>
        )}

        <div
          className={cn(
            "absolute inset-0",
            phase === "wrapped" && "animate-gift-bob",
          )}
        >
          <div className="absolute bottom-5 left-5 z-10 h-28 w-48 rounded-xl border border-violet-300/60 bg-gradient-to-br from-violet-500 via-fuchsia-500 to-rose-500 shadow-xl">
            <div className="absolute inset-2 rounded-lg border border-white/30" />
            <div className="absolute inset-x-8 top-1/2 h-px -translate-y-1/2 bg-white/35" />
          </div>

          <div
            className={cn(
              "absolute bottom-[7.4rem] left-[1.15rem] z-20 h-7 w-[11.7rem] rounded-md border border-fuchsia-200/70 bg-gradient-to-r from-fuchsia-400 to-rose-400 shadow-md",
              unwrapping && "animate-gift-lid-open",
            )}
          >
            <div className="absolute inset-x-0 top-1/2 h-px -translate-y-1/2 bg-white/50" />
          </div>

          <div
            className={cn(
              "absolute left-[calc(50%_-_2rem)] top-8 z-30 flex items-start",
              unwrapping && "animate-gift-bow-drop",
            )}
          >
            <div className="h-8 w-12 -rotate-12 rounded-l-full border border-rose-200 bg-gradient-to-br from-rose-300 to-pink-400 shadow-sm" />
            <div className="-ml-5 h-5 w-5 rounded-full bg-rose-300 shadow-inner" />
            <div className="h-8 w-12 rotate-12 rounded-r-full border border-rose-200 bg-gradient-to-bl from-pink-400 to-rose-300 shadow-sm" />
          </div>
        </div>

        {unwrapping && (
          <>
            <Sparkles className="absolute left-8 top-16 z-50 h-5 w-5 animate-gift-sparkle text-amber-300" />
            <Sparkles
              className="absolute right-7 top-20 z-50 h-4 w-4 animate-gift-sparkle text-cyan-200"
              style={{ animationDelay: "950ms" }}
            />
            <Sparkles
              className="absolute bottom-24 left-1/2 z-50 h-4 w-4 -translate-x-1/2 animate-gift-sparkle text-fuchsia-200"
              style={{ animationDelay: "1050ms" }}
            />
          </>
        )}
      </div>

      {scheduledLabel && (
        <div className="inline-flex items-center gap-2 rounded-full border border-sky-500/30 bg-sky-500/10 px-3 py-1.5 text-xs font-medium text-sky-200">
          <CalendarClock className="h-3.5 w-3.5" />
          Scheduled for {scheduledLabel} UTC
        </div>
      )}

      {phase === "wrapped" && (
        <div className="flex flex-col items-center gap-2 text-center">
          <Button type="button" onClick={onUnwrap} disabled={!deliveryDue}>
            <Gift className="h-4 w-4" />
            Unwrap gift
          </Button>
          {!deliveryDue && (
            <p className="text-xs text-slate-400">
              This gift stays wrapped until its scheduled delivery time.
            </p>
          )}
        </div>
      )}

      {unwrapping && (
        <p className="text-sm font-medium text-slate-300" aria-live="polite">
          Unwrapping your gift…
        </p>
      )}
    </div>
  );
}

function UnwrappedGift({
  gift,
  delivered = false,
}: {
  gift: TicketGift;
  delivered?: boolean;
}) {
  return (
    <div className="space-y-5" data-testid="unwrapped-gift">
      <div className="flex items-center gap-2">
        <Ticket className="h-5 w-5 text-emerald-400" />
        <h3 className="text-base font-semibold text-white">
          {gift.tickets.length === 1 ? "Ticket gift" : `${gift.tickets.length} ticket gifts`}
        </h3>
      </div>

      <ul className="space-y-2">
        {gift.tickets.map((ticket) => (
          <li
            key={ticket.id}
            className="rounded-lg border border-slate-800 bg-slate-900/70 px-3 py-2 text-sm text-slate-200"
          >
            <div className="font-medium text-white">{ticket.label}</div>
            <div className="mt-0.5 text-xs text-slate-400">
              {[ticket.eventName, ticket.section, ticket.row, ticket.seatNumber]
                .filter((part) => part !== undefined && part !== "")
                .join(" · ") || "Ticket"}
            </div>
          </li>
        ))}
      </ul>

      {gift.message && (
        <figure className="rounded-lg border border-amber-500/30 bg-amber-950/30 p-3">
          <blockquote className="text-sm italic text-amber-100">
            “{gift.message}”
          </blockquote>
          <figcaption className="mt-2 text-xs text-amber-200/80">
            {gift.senderName ? `From ${gift.senderName}` : "From your PrediFi friend"}
            {gift.recipientName ? ` · To ${gift.recipientName}` : ""}
          </figcaption>
        </figure>
      )}

      <dl className="grid gap-2 text-xs text-slate-400 sm:grid-cols-2">
        {gift.recipientEmail && (
          <div className="flex items-center gap-2">
            <Mail className="h-3.5 w-3.5" />
            <span>{gift.recipientEmail}</span>
          </div>
        )}
        {gift.delivery?.scheduledFor && (
          <div className="flex items-center gap-2">
            <CalendarClock className="h-3.5 w-3.5" />
            <span>{formatUtcDateTime(gift.delivery.scheduledFor)} UTC</span>
          </div>
        )}
        <div className="flex items-center gap-2">
          <User className="h-3.5 w-3.5" />
          <span>Delivery: {delivered ? "delivered" : gift.deliveryStatus}</span>
        </div>
      </dl>
    </div>
  );
}

export function TicketGiftPanel({
  tickets,
  onGiftCreated,
  defaultMessage = "",
  defaultSenderName = "",
  defaultRecipientName = "",
  defaultDeliveryDate = "",
  className,
}: TicketGiftPanelProps) {
  const [message, setMessage] = useState(defaultMessage);
  const [senderName, setSenderName] = useState(defaultSenderName);
  const [recipientName, setRecipientName] = useState(defaultRecipientName);
  const [recipientEmail, setRecipientEmail] = useState("");
  const [deliveryDate, setDeliveryDate] = useState(defaultDeliveryDate);
  const [giftWrap, setGiftWrap] = useState(true);
  const [wrapAnimation, setWrapAnimation] = useState(true);
  const [gift, setGift] = useState<TicketGift | null>(null);
  const [phase, setPhase] = useState<GiftPanelPhase>("compose");
  const [error, setError] = useState<string | null>(null);
  const [, setDeliveryTick] = useState(0);
  const unwrapTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const minimumDeliveryDate = useMemo(
    () => new Date().toISOString().slice(0, 10),
    [],
  );

  const ticketSummaries = useMemo(
    () => tickets.map((ticket, index) => ticketInputLabel(ticket, index)),
    [tickets],
  );

  useEffect(() => {
    return () => {
      if (unwrapTimeoutRef.current) {
        clearTimeout(unwrapTimeoutRef.current);
      }
    };
  }, []);

  useEffect(() => {
    const scheduledFor = gift?.delivery?.scheduledFor ?? gift?.deliveryDate;
    if (!scheduledFor) return;

    const scheduledTime = Date.parse(scheduledFor);
    if (!Number.isFinite(scheduledTime)) return;

    const delay = scheduledTime - Date.now();
    // setTimeout cannot represent delays beyond ~24.8 days; longer schedules
    // remain gated by is_gift_delivery_due until the next render.
    if (delay <= 0 || delay > 2_147_483_647) return;

    const timeout = setTimeout(() => {
      setDeliveryTick((tick) => tick + 1);
    }, delay);
    return () => clearTimeout(timeout);
  }, [gift]);

  const handleCreateGift = () => {
    setError(null);
    try {
      let nextGift = wrap_ticket_gift(tickets, {
        message,
        senderName,
        recipientName,
        recipientEmail,
        giftWrap,
        wrapAnimation,
      });

      if (deliveryDate) {
        // The date input represents the recipient's calendar day. Schedule at
        // 23:59 UTC so the gift remains deliverable throughout that date.
        nextGift = schedule_gift_delivery(nextGift, deliveryDate, {
          deliveryTime: "23:59",
        });
      }

      setGift(nextGift);
      setPhase(
        nextGift.giftWrap || !is_gift_delivery_due(nextGift)
          ? "wrapped"
          : "unwrapped",
      );
      onGiftCreated?.(nextGift);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unable to create gift");
    }
  };

  const handleUnwrap = () => {
    if (!gift || phase === "unwrapping" || phase === "unwrapped") return;
    setError(null);

    const animation = unwrap_gift_animation(gift, {
      reducedMotion: prefersReducedMotion(),
    });

    if (!animation.canStart) {
      setError("This gift cannot be unwrapped yet.");
      return;
    }

    if (animation.durationMs === 0) {
      setPhase("unwrapped");
      return;
    }

    setPhase("unwrapping");
    unwrapTimeoutRef.current = setTimeout(() => {
      setPhase("unwrapped");
      unwrapTimeoutRef.current = null;
    }, animation.durationMs);
  };

  const handleCreateAnother = () => {
    if (unwrapTimeoutRef.current) {
      clearTimeout(unwrapTimeoutRef.current);
      unwrapTimeoutRef.current = null;
    }
    setGift(null);
    setPhase("compose");
    setError(null);
  };

  const deliveryDue = gift ? is_gift_delivery_due(gift) : true;

  return (
    <div className={cn("grid gap-6 lg:grid-cols-[minmax(0,1fr)_360px]", className)}>
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Gift className="h-5 w-5 text-primary" />
            Gift tickets
          </CardTitle>
          <CardDescription>
            Add a personal message, choose digital wrapping, and optionally
            schedule delivery for a specific date.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-3 text-sm">
            <div className="text-xs font-medium uppercase tracking-wide text-slate-400">
              {tickets.length === 1 ? "Ticket" : `${tickets.length} tickets`} in this gift
            </div>
            <div className="mt-2 flex flex-wrap gap-1.5">
              {ticketSummaries.map((label, index) => (
                <span
                  key={`${label}-${index}`}
                  className="rounded-full border border-slate-700 bg-slate-950 px-2.5 py-1 text-xs text-slate-300"
                >
                  {label}
                </span>
              ))}
            </div>
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <Input
              label="Recipient name"
              value={recipientName}
              onChange={(event) => setRecipientName(event.target.value)}
              placeholder="Alex Rivera"
              autoComplete="off"
            />
            <Input
              label="Recipient email"
              type="email"
              value={recipientEmail}
              onChange={(event) => setRecipientEmail(event.target.value)}
              placeholder="alex@example.com"
              autoComplete="off"
            />
            <Input
              label="Your name"
              value={senderName}
              onChange={(event) => setSenderName(event.target.value)}
              placeholder="Sam Chen"
              autoComplete="off"
            />
            <Input
              label="Delivery date"
              type="date"
              min={minimumDeliveryDate}
              value={deliveryDate}
              onChange={(event) => setDeliveryDate(event.target.value)}
              helperText="Optional. Delivered by 23:59 UTC on the selected date."
            />
          </div>

          <div className="space-y-2">
            <label htmlFor="gift-message" className="text-sm font-medium">
              Custom message
            </label>
            <textarea
              id="gift-message"
              value={message}
              onChange={(event) => setMessage(event.target.value)}
              rows={4}
              maxLength={500}
              placeholder="Hope you love this show as much as I do!"
              className="w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm ring-offset-background placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2"
            />
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <Checkbox
              label="Digital gift wrap"
              checked={giftWrap}
              onCheckedChange={(checked) => setGiftWrap(checked === true)}
              helperText="Show the ticket inside an animated gift box."
            />
            <Checkbox
              label="Play unwrap animation"
              checked={wrapAnimation}
              onCheckedChange={(checked) => setWrapAnimation(checked === true)}
              disabled={!giftWrap}
              helperText="Recipient sees the lid, bow, and reveal sequence."
            />
          </div>

          {error && (
            <div
              role="alert"
              className="rounded-lg border border-destructive/40 bg-destructive/10 px-3 py-2 text-sm text-destructive"
            >
              {error}
            </div>
          )}

          <div className="flex flex-wrap items-center gap-3">
            <Button type="button" onClick={handleCreateGift} disabled={tickets.length === 0}>
              <Send className="h-4 w-4" />
              {deliveryDate ? "Schedule gift" : "Wrap gift"}
            </Button>
            {phase !== "compose" && (
              <Button type="button" variant="secondary" onClick={handleCreateAnother}>
                Create another
              </Button>
            )}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Preview</CardTitle>
          <CardDescription>
            This is what the recipient sees before and after unwrapping.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {!gift || phase === "compose" ? (
            <div className="flex min-h-72 flex-col items-center justify-center rounded-lg border border-dashed border-slate-800 p-6 text-center text-sm text-slate-400">
              <Gift className="mb-3 h-8 w-8 text-slate-600" />
              Fill in the gift details to preview the wrapped ticket.
            </div>
          ) : phase === "unwrapped" ? (
            <UnwrappedGift
              gift={gift}
              delivered={gift.deliveryStatus === "scheduled" && deliveryDue}
            />
          ) : (
            <WrappedGiftPreview
              gift={gift}
              phase={phase}
              deliveryDue={deliveryDue}
              onUnwrap={handleUnwrap}
            />
          )}
        </CardContent>
      </Card>
    </div>
  );
}
