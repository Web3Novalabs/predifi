import { act, fireEvent, render, screen } from "@testing-library/react";
import { TicketGiftPanel } from "@/components/gifts/TicketGiftPanel";
import type { TicketGift } from "@/lib/ticketGifts";

const TICKETS = [
  { id: "A1", section: "Orchestra", row: "A", number: 1, eventName: "PrediFi Live" },
  { id: "A2", section: "Orchestra", row: "A", number: 2, eventName: "PrediFi Live" },
];

afterEach(() => {
  jest.useRealTimers();
});

describe("TicketGiftPanel", () => {
  it("wraps tickets with a custom message and completes the unwrap animation", () => {
    jest.useFakeTimers();
    const onGiftCreated = jest.fn();

    render(
      <TicketGiftPanel tickets={TICKETS} onGiftCreated={onGiftCreated} />,
    );

    fireEvent.change(screen.getByLabelText("Recipient name"), {
      target: { value: "Alex" },
    });
    fireEvent.change(screen.getByLabelText("Custom message"), {
      target: { value: "Hope you love the show!" },
    });
    fireEvent.click(screen.getByRole("button", { name: /wrap gift/i }));

    expect(onGiftCreated).toHaveBeenCalledWith(
      expect.objectContaining({
        message: "Hope you love the show!",
        recipientName: "Alex",
        giftWrap: true,
        wrapAnimation: true,
        deliveryStatus: "unscheduled",
      }),
    );
    expect(screen.getByTestId("wrapped-gift")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /unwrap gift/i }));
    expect(screen.queryByTestId("unwrapped-gift")).not.toBeInTheDocument();

    act(() => {
      jest.advanceTimersByTime(1800);
    });

    expect(screen.getByTestId("unwrapped-gift")).toHaveTextContent(
      "Hope you love the show!",
    );
    expect(screen.getByTestId("unwrapped-gift")).toHaveTextContent("A1");
  });

  it("schedules delivery for a selected date and keeps the gift wrapped", () => {
    const onGiftCreated = jest.fn();

    render(
      <TicketGiftPanel tickets={TICKETS} onGiftCreated={onGiftCreated} />,
    );

    fireEvent.change(screen.getByLabelText("Delivery date"), {
      target: { value: "2099-01-01" },
    });
    fireEvent.click(screen.getByRole("button", { name: /schedule gift/i }));

    const gift = onGiftCreated.mock.calls[0]?.[0] as TicketGift;
    expect(gift.deliveryStatus).toBe("scheduled");
    expect(gift.delivery?.scheduledFor).toBe("2099-01-01T23:59:00.000Z");
    expect(screen.getByText(/Scheduled for/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /unwrap gift/i })).toBeDisabled();
  });

  it("keeps a no-wrap gift sealed until its scheduled delivery date", () => {
    const onGiftCreated = jest.fn();

    render(
      <TicketGiftPanel tickets={TICKETS} onGiftCreated={onGiftCreated} />,
    );

    fireEvent.click(
      screen.getByRole("checkbox", { name: /digital gift wrap/i }),
    );
    fireEvent.change(screen.getByLabelText("Delivery date"), {
      target: { value: "2099-01-01" },
    });
    fireEvent.click(screen.getByRole("button", { name: /schedule gift/i }));

    expect(onGiftCreated).toHaveBeenCalledWith(
      expect.objectContaining({ giftWrap: false, deliveryStatus: "scheduled" }),
    );
    expect(screen.queryByTestId("unwrapped-gift")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /reveal gift/i })).toBeDisabled();
  });

  it("reveals immediately when the unwrap animation is disabled", () => {
    const onGiftCreated = jest.fn();

    render(
      <TicketGiftPanel tickets={TICKETS} onGiftCreated={onGiftCreated} />,
    );

    fireEvent.click(
      screen.getByRole("checkbox", { name: /play unwrap animation/i }),
    );
    fireEvent.click(screen.getByRole("button", { name: /wrap gift/i }));

    expect(onGiftCreated).toHaveBeenCalledWith(
      expect.objectContaining({ wrapAnimation: false }),
    );

    fireEvent.click(screen.getByRole("button", { name: /unwrap gift/i }));
    expect(screen.getByTestId("unwrapped-gift")).toBeInTheDocument();
  });
});
