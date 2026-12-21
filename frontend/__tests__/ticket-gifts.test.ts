import {
  TicketGiftError,
  is_gift_delivery_due,
  schedule_gift_delivery,
  unwrap_gift_animation,
  wrap_ticket_gift,
} from "@/lib/ticketGifts";

const NOW = Date.UTC(2026, 0, 1, 12, 0, 0);

describe("wrap_ticket_gift", () => {
  it("wraps multiple tickets with a trimmed custom message and wrap options", () => {
    const gift = wrap_ticket_gift(["A1", "A2"], {
      message: "  Hope you love the show!  ",
      senderName: " Sam ",
      recipientName: " Alex ",
      recipientEmail: "alex@example.com",
      giftWrap: "festive",
      wrapColor: "#123456",
      wrapAnimation: false,
      now: NOW,
    });

    expect(gift.message).toBe("Hope you love the show!");
    expect(gift.senderName).toBe("Sam");
    expect(gift.recipientName).toBe("Alex");
    expect(gift.recipientEmail).toBe("alex@example.com");
    expect(gift.giftWrap).toBe(true);
    expect(gift.wrapStyle).toBe("festive");
    expect(gift.wrapColor).toBe("#123456");
    expect(gift.wrapAnimation).toBe(false);
    expect(gift.ticketIds).toEqual(["ticket-1", "ticket-2"]);
    expect(gift.tickets.map((ticket) => ticket.label)).toEqual(["A1", "A2"]);
    expect(gift.deliveryStatus).toBe("unscheduled");
    expect(gift.delivery).toBeNull();
    expect(gift.createdAt).toBe("2026-01-01T12:00:00.000Z");
  });

  it("normalizes seat-like ticket objects and preserves unknown metadata", () => {
    const gift = wrap_ticket_gift(
      {
        id: "seat-a1",
        section: "Orchestra",
        row: "A",
        number: 1,
        eventName: "PrediFi Live",
        tierId: "vip",
      },
      { now: NOW },
    );

    expect(gift.tickets[0]).toMatchObject({
      id: "seat-a1",
      label: "Orchestra A1",
      eventName: "PrediFi Live",
      section: "Orchestra",
      row: "A",
      seatNumber: 1,
      metadata: { tierId: "vip" },
    });
  });

  it("supports the customMessage alias and disabling the gift wrap", () => {
    const gift = wrap_ticket_gift("GA-42", {
      customMessage: "For the big game",
      giftWrap: false,
      wrapAnimation: true,
      now: NOW,
    });

    expect(gift.message).toBe("For the big game");
    expect(gift.giftWrap).toBe(false);
    expect(gift.wrapStyle).toBeNull();
    expect(gift.wrapColor).toBeNull();
    expect(gift.wrapAnimation).toBe(false);
  });

  it("supports a positional message plus legacy options", () => {
    const gift = wrap_ticket_gift("A1", "See you there", {
      giftWrap: "minimal",
      now: NOW,
    });

    expect(gift.message).toBe("See you there");
    expect(gift.wrapStyle).toBe("minimal");
  });

  it("rejects empty ticket lists and invalid wrap styles", () => {
    expect(() => wrap_ticket_gift([], { now: NOW })).toThrow(TicketGiftError);
    expect(() =>
      wrap_ticket_gift("A1", {
        giftWrap: "neon" as never,
        now: NOW,
      }),
    ).toThrow(TicketGiftError);
  });
});

describe("schedule_gift_delivery", () => {
  it("schedules a wrapped gift for a UTC date", () => {
    const gift = wrap_ticket_gift("A1", { message: "Happy birthday", now: NOW });
    const scheduled = schedule_gift_delivery(gift, "2027-01-05", { now: NOW });

    expect(scheduled.deliveryStatus).toBe("scheduled");
    expect(scheduled.deliveryDate).toBe("2027-01-05T00:00:00.000Z");
    expect(scheduled.delivery).toEqual({
      scheduledFor: "2027-01-05T00:00:00.000Z",
      scheduledForDate: "2027-01-05",
      status: "scheduled",
      timezone: "UTC",
    });
    expect(scheduled.updatedAt).toBe("2026-01-01T12:00:00.000Z");
  });

  it("applies an optional UTC delivery time", () => {
    const gift = wrap_ticket_gift("A1", { now: NOW });
    const scheduled = schedule_gift_delivery(gift, "2027-01-05", {
      deliveryTime: "18:30",
      now: NOW,
    });

    expect(scheduled.delivery?.scheduledFor).toBe("2027-01-05T18:30:00.000Z");
  });

  it("wraps raw ticket input before scheduling", () => {
    const scheduled = schedule_gift_delivery(
      { id: "A1", section: "Orchestra", row: "A", number: 1 },
      new Date("2027-02-14T09:00:00.000Z"),
      { now: NOW },
    );

    expect(scheduled.tickets[0].label).toBe("Orchestra A1");
    expect(scheduled.deliveryStatus).toBe("scheduled");
  });

  it("rejects past and invalid delivery dates unless explicitly allowed", () => {
    const gift = wrap_ticket_gift("A1", { now: NOW });

    expect(() =>
      schedule_gift_delivery(gift, "2025-12-31", { now: NOW }),
    ).toThrow(TicketGiftError);
    expect(() =>
      schedule_gift_delivery(gift, "not-a-date", { now: NOW }),
    ).toThrow(TicketGiftError);

    const historical = schedule_gift_delivery(gift, "2025-12-31", {
      now: NOW,
      allowPast: true,
    });
    expect(historical.deliveryStatus).toBe("scheduled");
  });

  it("does not mutate the original gift", () => {
    const gift = wrap_ticket_gift("A1", { now: NOW });
    schedule_gift_delivery(gift, "2027-01-05", { now: NOW });

    expect(gift.deliveryStatus).toBe("unscheduled");
    expect(gift.delivery).toBeNull();
  });
});

describe("unwrap_gift_animation", () => {
  it("returns a multi-step unwrap animation for wrapped gifts", () => {
    const gift = wrap_ticket_gift(["A1", "A2"], {
      message: "Open me",
      now: NOW,
    });
    const animation = unwrap_gift_animation(gift, { now: NOW });

    expect(animation.phase).toBe("unwrapping");
    expect(animation.durationMs).toBe(1800);
    expect(animation.duration).toBe(1800);
    expect(animation.steps.map((step) => step.id)).toEqual([
      "spin",
      "lift-lid",
      "release-bow",
      "reveal-content",
    ]);
    expect(animation.ticketCount).toBe(2);
    expect(animation.message).toBe("Open me");
    expect(animation.canStart).toBe(true);
    expect(animation.completesAt).toBe("2026-01-01T12:00:01.800Z");
  });

  it("uses a short single-step animation for reduced motion", () => {
    const gift = wrap_ticket_gift("A1", { now: NOW });
    const animation = unwrap_gift_animation(gift, {
      now: NOW,
      reducedMotion: true,
    });

    expect(animation.durationMs).toBe(300);
    expect(animation.steps).toHaveLength(1);
    expect(animation.steps[0].id).toBe("reveal-content");
  });

  it("returns an instant unwrapped result when animation is disabled", () => {
    const gift = wrap_ticket_gift("A1", {
      giftWrap: true,
      wrapAnimation: false,
      now: NOW,
    });
    const animation = unwrap_gift_animation(gift, { now: NOW });

    expect(animation.phase).toBe("unwrapped");
    expect(animation.durationMs).toBe(0);
    expect(animation.steps).toEqual([]);
    expect(animation.canStart).toBe(true);
  });

  it("reports scheduled gifts as not due until their delivery time", () => {
    const gift = schedule_gift_delivery(
      wrap_ticket_gift("A1", { now: NOW }),
      "2027-01-05",
      { now: NOW },
    );

    const early = unwrap_gift_animation(gift, { now: NOW });
    expect(early.deliveryDue).toBe(false);
    expect(early.canStart).toBe(false);
    expect(is_gift_delivery_due(gift, NOW)).toBe(false);

    const later = unwrap_gift_animation(gift, {
      now: Date.UTC(2027, 0, 5, 0, 0, 1),
    });
    expect(later.deliveryDue).toBe(true);
    expect(later.canStart).toBe(true);
    expect(is_gift_delivery_due(gift, "2027-01-05T00:00:01.000Z")).toBe(true);
  });
});
