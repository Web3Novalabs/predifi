import { fireEvent, render, screen } from "@testing-library/react";
import { RevenueAnalytics } from "@/components/dashboard/RevenueAnalytics";
import { downloadRevenueExport } from "@/lib/revenue";

jest.mock("@/lib/revenue", () => ({
  ...jest.requireActual("@/lib/revenue"),
  downloadRevenueExport: jest.fn(),
}));
import type { RevenueEntry } from "@/lib/revenue";

const entries: RevenueEntry[] = [
  {
    timestamp: Date.parse("2026-01-05T10:00:00Z") / 1000,
    pool_id: 1,
    pool_name: "BTC above 100k",
    source: "referral",
    amount: 12.5,
  },
  {
    timestamp: Date.parse("2026-01-20T10:00:00Z") / 1000,
    pool_id: 2,
    pool_name: "ETH flips",
    source: "creator_incentive",
    amount: 30,
  },
];

describe("RevenueAnalytics", () => {
  it("shows totals and a per-pool breakdown", () => {
    render(<RevenueAnalytics entries={entries} />);
    expect(screen.getByText(/42\.50 XLM across 2 payouts/)).toBeInTheDocument();
    expect(screen.getByRole("rowheader", { name: "BTC above 100k" })).toBeInTheDocument();
    expect(screen.getByRole("rowheader", { name: "ETH flips" })).toBeInTheDocument();
  });

  it("switches the grouping period", () => {
    render(<RevenueAnalytics entries={entries} defaultPeriod="month" />);
    expect(screen.getByRole("button", { name: "Month" })).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByRole("button", { name: "Week" }));
    expect(screen.getByRole("button", { name: "Week" })).toHaveAttribute("aria-pressed", "true");
  });

  it("exports the current view as CSV", () => {
    render(<RevenueAnalytics entries={entries} />);
    fireEvent.click(screen.getByRole("button", { name: "Export CSV" }));
    expect(downloadRevenueExport).toHaveBeenCalledWith(
      expect.objectContaining({ filename: "revenue-month.csv" }),
    );
  });

  it("shows an empty state and disables export with no data", () => {
    render(<RevenueAnalytics entries={[]} />);
    expect(screen.getByText("No revenue recorded yet.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Export PDF" })).toBeDisabled();
  });
});
