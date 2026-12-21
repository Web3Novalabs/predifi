import React from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { BalanceSection } from "@/components/dashboard/BalanceSection";
import { PoolsList } from "@/components/dashboard/PoolsList";
import { StakeInput } from "@/components/ui/stake-input";
import { WalletConnectionControl } from "@/components/WalletConnectionControl";
import {
  WalletContext,
  type WalletConnectionState,
} from "@/lib/context/WalletContext";
import { validateCreatePool } from "@/lib/validations/poolCreation";

jest.mock("@/lib/hooks/usePools", () => ({
  usePools: () => ({
    pools: [
      {
        id: "pool-1",
        name: "BTC above $100k",
        category: "Crypto",
        status: "active",
        odds_yes: 62,
        odds_no: 38,
        total_stake: "1200",
      },
      {
        id: "pool-2",
        name: "ETH ETF approved",
        category: "Finance",
        status: "active",
        odds_yes: 41,
        odds_no: 59,
        total_stake: "800",
      },
    ],
    total: 2,
    isLoading: false,
    isError: false,
    refresh: jest.fn(),
  }),
}));

jest.mock("@/lib/hooks/useTags", () => ({
  useTags: () => ({ tags: ["Crypto", "Finance"] }),
}));

function renderWithWallet(overrides: Partial<WalletConnectionState> = {}) {
  const state: WalletConnectionState = {
    address: null,
    status: "disconnected",
    error: null,
    isBusy: false,
    chain: "Stellar",
    walletType: null,
    isInjected: true,
    connect: jest.fn().mockResolvedValue(undefined),
    disconnect: jest.fn().mockResolvedValue(undefined),
    retry: jest.fn().mockResolvedValue(undefined),
    clearError: jest.fn(),
    ...overrides,
  };

  return {
    state,
    ...render(
      <WalletContext.Provider value={state}>
        <WalletConnectionControl />
      </WalletContext.Provider>,
    ),
  };
}

describe("Critical user flows", () => {
  it("connects a wallet from the connection control", async () => {
    const { state } = renderWithWallet();

    fireEvent.click(screen.getByRole("button", { name: /connect wallet/i }));

    await waitFor(() => {
      expect(state.connect).toHaveBeenCalledTimes(1);
    });
  });

  it("browses pools and filters by search query", () => {
    render(<PoolsList />);

    expect(screen.getByText("Active Pools")).toBeInTheDocument();
    expect(screen.getByText("BTC above $100k")).toBeInTheDocument();
    expect(screen.getByText("ETH ETF approved")).toBeInTheDocument();

    fireEvent.change(screen.getByPlaceholderText("Search pools…"), {
      target: { value: "btc" },
    });

    expect(screen.getByText("BTC above $100k")).toBeInTheDocument();
    expect(screen.queryByText("ETH ETF approved")).not.toBeInTheDocument();
  });

  it("supports prediction placement amount entry with sanitized stake input", () => {
    const handleChange = jest.fn();
    render(
      <StakeInput
        label="Stake amount"
        value=""
        onChange={handleChange}
        token="USDC"
      />,
    );

    const input = screen.getByLabelText("Stake amount");
    fireEvent.change(input, { target: { value: "00abc12.34567890" } });

    // Sanitized to 7 decimal places and leading zeros removed.
    expect(handleChange).toHaveBeenLastCalledWith("12.3456789", 12.3456789);
    expect(screen.getByText("USDC")).toBeInTheDocument();
  });

  it("runs the claim flow and shows claimed rewards optimistically", async () => {
    const onClaim = jest.fn().mockResolvedValue(undefined);

    render(<BalanceSection balance={250} rewards={42} onClaim={onClaim} />);

    fireEvent.click(screen.getByRole("button", { name: /claim/i }));

    await waitFor(() => {
      expect(onClaim).toHaveBeenCalledTimes(1);
    });
    // Rewards are optimistically set to 0 after a successful claim.
    await waitFor(() => {
      expect(screen.getByText("$0.00")).toBeInTheDocument();
    });
  });
});

describe("Form validation edge cases", () => {
  const base = {
    name: "Will BTC close above $100k?",
    description: "A valid market description with enough detail.",
    category: "Crypto",
    outcomes: ["Yes", "No"],
    minStake: "5",
    maxStake: "500",
    closeTime: new Date(Date.now() + 3600 * 1000 * 24).toISOString().slice(0, 16),
    token: "XLM",
    termsAccepted: true,
  };

  it("flags missing required fields", () => {
    const errors = validateCreatePool({
      ...base,
      name: "",
      description: "",
      category: "",
      closeTime: "",
      token: "",
      termsAccepted: false,
    });

    expect(errors.name).toBeTruthy();
    expect(errors.description).toBeTruthy();
    expect(errors.category).toBeTruthy();
    expect(errors.closeTime).toBeTruthy();
    expect(errors.token).toBeTruthy();
    expect(errors.termsAccepted).toBeTruthy();
  });

  it("rejects non-positive and inverted stake ranges", () => {
    const nonPositive = validateCreatePool({ ...base, minStake: "0", maxStake: "-1" });
    expect(nonPositive.minStake).toBeTruthy();
    expect(nonPositive.maxStake).toBeTruthy();

    const inverted = validateCreatePool({ ...base, minStake: "100", maxStake: "10" });
    expect(inverted.maxStake).toMatch(/greater than or equal/i);
  });

  it("rejects invalid close times and duplicate outcomes", () => {
    const past = validateCreatePool({
      ...base,
      closeTime: new Date(Date.now() - 60_000).toISOString().slice(0, 16),
      outcomes: ["Yes", "yes", ""],
    });

    expect(past.closeTime).toMatch(/future/i);
    expect(past.outcomeErrors?.[1]).toMatch(/unique/i);
    expect(past.outcomeErrors?.[2]).toMatch(/required/i);
  });
});
