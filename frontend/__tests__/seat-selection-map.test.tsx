import { render, screen, fireEvent } from "@testing-library/react";
import {
  SeatSelectionMap,
  render_seat_map,
  reserve_seat_temporarily,
  release_expired_reservation,
} from "@/components/seats/SeatSelectionMap";
import { createDefaultViewport, type Seat, type SeatMapState } from "@/lib/seatMap";

const SAMPLE_STATE: SeatMapState = {
  eventId: "evt-2300",
  venueName: "PrediFi Arena",
  stageLabel: "MAIN STAGE",
  width: 600,
  height: 400,
  tiers: [
    { id: "vip", name: "VIP", price: 150, currency: "USD", color: "#8b5cf6" },
    { id: "ga", name: "Standard", price: 75, currency: "USD", color: "#3b82f6" },
  ],
  seats: [
    {
      id: "A1",
      section: "Orchestra",
      row: "A",
      number: 1,
      x: 150,
      y: 120,
      tierId: "vip",
      status: "available",
    },
    {
      id: "A2",
      section: "Orchestra",
      row: "A",
      number: 2,
      x: 200,
      y: 120,
      tierId: "vip",
      status: "available",
      obstructedView: true,
      obstructionReason: "Stage lighting rig partially blocks left view",
    },
    {
      id: "B1",
      section: "Balcony",
      row: "B",
      number: 1,
      x: 150,
      y: 220,
      tierId: "ga",
      status: "sold",
    },
    {
      id: "B2",
      section: "Balcony",
      row: "B",
      number: 2,
      x: 200,
      y: 220,
      tierId: "ga",
      status: "reserved",
      reservedBy: "other-buyer",
      reservationExpiresAt: 10_000,
    },
  ],
};

describe("seatMap core functions (#2300)", () => {
  it("render_seat_map produces SVG model with pricing tiers, availability, and obstructed warnings", () => {
    const vp = createDefaultViewport(600, 400);
    const model = render_seat_map(SAMPLE_STATE, vp, {
      now: 5_000,
      currentUserId: "buyer-1",
    });

    expect(model.viewBox).toBe("0 0 600 400");
    expect(model.transform).toBe("translate(0, 0) scale(1)");
    expect(model.summary).toEqual({
      total: 4,
      available: 2,
      reserved: 1,
      sold: 1,
      selected: 0,
      obstructedCount: 1,
    });

    const obstructed = model.nodes.find((n) => n.seat.id === "A2");
    expect(obstructed?.hasObstructedWarning).toBe(true);
    expect(obstructed?.warningText).toContain("Stage lighting rig");
  });

  it("reserve_seat_temporarily holds available seats and rejects conflicts or sold seats", () => {
    const now = 5_000;
    const ok = reserve_seat_temporarily(SAMPLE_STATE.seats, "A1", "buyer-1", 60_000, now);
    expect(ok.ok).toBe(true);
    if (!ok.ok) return;
    expect(ok.reservation.expiresAt).toBe(65_000);

    // Different buyer cannot steal an active reservation
    const conflict = reserve_seat_temporarily(ok.seats, "A1", "buyer-2", 60_000, now + 10_000);
    expect(conflict.ok).toBe(false);

    // Sold seat cannot be reserved
    const sold = reserve_seat_temporarily(ok.seats, "B1", "buyer-1", 60_000, now);
    expect(sold.ok).toBe(false);
  });

  it("release_expired_reservation frees expired holds while preserving active ones", () => {
    const seats: Seat[] = [
      ...SAMPLE_STATE.seats.slice(0, 3),
      {
        ...SAMPLE_STATE.seats[3],
        status: "reserved",
        reservedBy: "other-buyer",
        reservationExpiresAt: 10_000,
      },
    ];

    const stillActive = release_expired_reservation(seats, 9_999);
    expect(stillActive.releasedSeatIds).toEqual([]);

    const expired = release_expired_reservation(seats, 10_000);
    expect(expired.releasedSeatIds).toEqual(["B2"]);
    const b2 = expired.seats.find((s) => s.id === "B2");
    expect(b2?.status).toBe("available");
    expect(b2?.reservedBy).toBeUndefined();
    expect(b2?.reservationExpiresAt).toBeUndefined();
  });
});

describe("SeatSelectionMap component (#2300)", () => {
  it("supports zooming, selecting an obstructed-view seat, and showing its warning", () => {
    render(
      <SeatSelectionMap mapState={SAMPLE_STATE} currentUserId="buyer-1" />,
    );

    expect(screen.getByTestId("seat-map-zoom-level")).toHaveTextContent("100%");
    fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    expect(screen.getByTestId("seat-map-zoom-level")).toHaveTextContent("125%");

    const obstructedSeat = screen.getByRole("button", { name: /Row A, Seat 2/i });
    fireEvent.click(obstructedSeat);

    expect(screen.getByTestId("obstructed-view-warning")).toHaveTextContent(
      /Stage lighting rig/i,
    );
    expect(screen.getByText(/Total: USD 150\.00/)).toBeInTheDocument();
  });
});
