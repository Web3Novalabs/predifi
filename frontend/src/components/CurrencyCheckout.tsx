/**
 * Currency Checkout Component
 * 
 * React component for handling multi-currency checkout flows.
 * Displays exchange rates, allows currency selection, and locks rates
 * during the checkout process.
 */

"use client";

import React, { useState, useEffect, useCallback } from "react";
import {
  fetchLiveExchangeRate,
  convertCheckoutCurrency,
  lockExchangeRate,
  initiateCheckoutSession,
  formatExchangeRate,
  formatCurrencyAmount,
  isLockedRateValid,
  getLockedRateTimeRemaining,
  CheckoutSession,
  ExchangeRate,
  ConversionResult,
  SUPPORTED_FIAT_CURRENCIES,
  SUPPORTED_SETTLEMENT_CURRENCIES,
} from "@/services/currencyConversion";
import { Contract } from "@stellar/js-sdk";

interface CurrencyCheckoutProps {
  contract: Contract;
  buyerAddress: string;
  organizerAddress: string;
  poolId: string;
  onCheckoutComplete?: (session: CheckoutSession) => void;
}

interface CheckoutUIState {
  step: "currency_select" | "amount_entry" | "review" | "confirming";
  buyerCurrency: string;
  organizerCurrency: string;
  buyerAmount: bigint | null;
  conversionResult: ConversionResult | null;
  checkoutSession: CheckoutSession | null;
  loading: boolean;
  error: string | null;
  rateRefreshTime: number; // seconds until rate expires
}

/**
 * CurrencyCheckout Component
 * 
 * Flow:
 * 1. User selects buyer currency (fiat) and organizer currency (crypto)
 * 2. User enters payment amount
 * 3. System converts amount and shows preview
 * 4. User confirms and locks rate
 * 5. Transaction proceeds with locked rate
 */
export function CurrencyCheckout({
  contract,
  buyerAddress,
  organizerAddress,
  poolId,
  onCheckoutComplete,
}: CurrencyCheckoutProps): JSX.Element {
  const [state, setState] = useState<CheckoutUIState>({
    step: "currency_select",
    buyerCurrency: "USD",
    organizerCurrency: "USDC",
    buyerAmount: null,
    conversionResult: null,
    checkoutSession: null,
    loading: false,
    error: null,
    rateRefreshTime: 0,
  });

  // Timer for rate refresh countdown
  useEffect(() => {
    if (!state.conversionResult) return;

    const interval = setInterval(() => {
      setState((prev) => ({
        ...prev,
        rateRefreshTime: Math.max(0, prev.rateRefreshTime - 1),
      }));
    }, 1000);

    return () => clearInterval(interval);
  }, [state.conversionResult]);

  /**
   * Refresh the exchange rate
   */
  const refreshExchangeRate = useCallback(async () => {
    if (!state.buyerAmount) return;

    setState((prev) => ({ ...prev, loading: true, error: null }));

    try {
      const rate = await fetchLiveExchangeRate(
        contract,
        state.buyerCurrency,
        state.organizerCurrency
      );

      const result = await convertCheckoutCurrency(
        contract,
        state.buyerAmount,
        state.buyerCurrency,
        state.organizerCurrency
      );

      setState((prev) => ({
        ...prev,
        conversionResult: result,
        rateRefreshTime: 60, // Reset to 60 seconds
        loading: false,
      }));
    } catch (err) {
      setState((prev) => ({
        ...prev,
        error: `Failed to fetch exchange rate: ${err}`,
        loading: false,
      }));
    }
  }, [
    contract,
    state.buyerAmount,
    state.buyerCurrency,
    state.organizerCurrency,
  ]);

  /**
   * Handle currency selection
   */
  const handleSelectCurrencies = useCallback(
    async (buyerCurr: string, organizerCurr: string) => {
      setState((prev) => ({
        ...prev,
        buyerCurrency: buyerCurr,
        organizerCurrency: organizerCurr,
        step: "amount_entry",
        conversionResult: null,
      }));
    },
    []
  );

  /**
   * Handle amount entry and conversion preview
   */
  const handleAmountChange = useCallback(
    async (amountStr: string) => {
      if (!amountStr || amountStr === ".") {
        setState((prev) => ({
          ...prev,
          buyerAmount: null,
          conversionResult: null,
        }));
        return;
      }

      try {
        // Parse amount to base units (8 decimals)
        const parts = amountStr.split(".");
        const wholePart = BigInt(parts[0] || 0);
        const fractionalPart = parts[1] ? parts[1].padEnd(8, "0") : "00000000";
        const amount =
          wholePart * BigInt(100_000_000) + BigInt(fractionalPart);

        setState((prev) => ({
          ...prev,
          buyerAmount: amount,
          loading: true,
          error: null,
        }));

        // Fetch rate and convert
        const result = await convertCheckoutCurrency(
          contract,
          amount,
          state.buyerCurrency,
          state.organizerCurrency
        );

        setState((prev) => ({
          ...prev,
          conversionResult: result,
          rateRefreshTime: 60,
          loading: false,
        }));
      } catch (err) {
        setState((prev) => ({
          ...prev,
          error: `Conversion failed: ${err}`,
          loading: false,
        }));
      }
    },
    [contract, state.buyerCurrency, state.organizerCurrency]
  );

  /**
   * Move to review step
   */
  const handleReview = useCallback(() => {
    setState((prev) => ({
      ...prev,
      step: "review",
    }));
  }, []);

  /**
   * Confirm and lock rate
   */
  const handleConfirmCheckout = useCallback(async () => {
    setState((prev) => ({
      ...prev,
      step: "confirming",
      loading: true,
      error: null,
    }));

    try {
      const session = await initiateCheckoutSession(
        contract,
        buyerAddress,
        state.buyerCurrency,
        state.buyerAmount!,
        organizerAddress,
        state.organizerCurrency
      );

      setState((prev) => ({
        ...prev,
        checkoutSession: session,
        loading: false,
      }));

      onCheckoutComplete?.(session);
    } catch (err) {
      setState((prev) => ({
        ...prev,
        error: `Checkout failed: ${err}`,
        loading: false,
        step: "review",
      }));
    }
  }, [
    contract,
    buyerAddress,
    organizerAddress,
    state.buyerCurrency,
    state.buyerAmount,
    state.organizerCurrency,
    onCheckoutComplete,
  ]);

  /**
   * Reset to currency selection
   */
  const handleReset = useCallback(() => {
    setState((prev) => ({
      ...prev,
      step: "currency_select",
      buyerAmount: null,
      conversionResult: null,
      error: null,
    }));
  }, []);

  // Render based on current step
  switch (state.step) {
    case "currency_select":
      return (
        <CurrencySelection
          onSelect={handleSelectCurrencies}
          disabled={state.loading}
        />
      );

    case "amount_entry":
      return (
        <AmountEntry
          buyerCurrency={state.buyerCurrency}
          organizerCurrency={state.organizerCurrency}
          conversionResult={state.conversionResult}
          loading={state.loading}
          error={state.error}
          rateRefreshTime={state.rateRefreshTime}
          onAmountChange={handleAmountChange}
          onRefreshRate={refreshExchangeRate}
          onReview={handleReview}
          onBack={handleReset}
        />
      );

    case "review":
      return (
        <CheckoutReview
          buyerCurrency={state.buyerCurrency}
          organizerCurrency={state.organizerCurrency}
          conversionResult={state.conversionResult}
          loading={state.loading}
          error={state.error}
          onConfirm={handleConfirmCheckout}
          onEdit={() => setState((prev) => ({ ...prev, step: "amount_entry" }))}
        />
      );

    case "confirming":
      return (
        <CheckoutConfirming
          session={state.checkoutSession}
          error={state.error}
        />
      );

    default:
      return <div>Unknown step</div>;
  }
}

// ═══════════════════════════════════════════════════════════════════════════
// SUB-COMPONENTS
// ═══════════════════════════════════════════════════════════════════════════

interface CurrencySelectionProps {
  onSelect: (buyerCurr: string, organizerCurr: string) => void;
  disabled: boolean;
}

function CurrencySelection({ onSelect, disabled }: CurrencySelectionProps) {
  const [selectedBuyer, setSelectedBuyer] = useState("USD");
  const [selectedOrganizer, setSelectedOrganizer] = useState("USDC");

  return (
    <div className="currency-selection">
      <h2>Select Currencies</h2>

      <div className="currency-group">
        <label>How you want to pay:</label>
        <select
          value={selectedBuyer}
          onChange={(e) => setSelectedBuyer(e.target.value)}
          disabled={disabled}
        >
          {SUPPORTED_FIAT_CURRENCIES.map((curr) => (
            <option key={curr.code} value={curr.code}>
              {curr.symbol} {curr.label}
            </option>
          ))}
        </select>
      </div>

      <div className="currency-group">
        <label>Organizer receives:</label>
        <select
          value={selectedOrganizer}
          onChange={(e) => setSelectedOrganizer(e.target.value)}
          disabled={disabled}
        >
          {SUPPORTED_SETTLEMENT_CURRENCIES.map((curr) => (
            <option key={curr.code} value={curr.code}>
              {curr.code} - {curr.label}
            </option>
          ))}
        </select>
      </div>

      <button
        onClick={() => onSelect(selectedBuyer, selectedOrganizer)}
        disabled={disabled}
      >
        Continue
      </button>
    </div>
  );
}

interface AmountEntryProps {
  buyerCurrency: string;
  organizerCurrency: string;
  conversionResult: ConversionResult | null;
  loading: boolean;
  error: string | null;
  rateRefreshTime: number;
  onAmountChange: (amount: string) => void;
  onRefreshRate: () => void;
  onReview: () => void;
  onBack: () => void;
}

function AmountEntry({
  buyerCurrency,
  organizerCurrency,
  conversionResult,
  loading,
  error,
  rateRefreshTime,
  onAmountChange,
  onRefreshRate,
  onReview,
  onBack,
}: AmountEntryProps) {
  return (
    <div className="amount-entry">
      <h2>Enter Amount</h2>

      <div className="amount-input-group">
        <label>Amount to pay ({buyerCurrency}):</label>
        <input
          type="number"
          placeholder="0.00"
          step="0.01"
          onChange={(e) => onAmountChange(e.target.value)}
          disabled={loading}
        />
      </div>

      {conversionResult && (
        <div className="conversion-preview">
          <div className="rate-info">
            <p>
              <strong>Exchange Rate:</strong> 1 {buyerCurrency} ={" "}
              {formatExchangeRate(conversionResult.rate)} {organizerCurrency}
            </p>
            <p className="rate-timestamp">
              Rate refreshes in {rateRefreshTime}s
            </p>
          </div>

          <div className="conversion-summary">
            <div className="side buyer-side">
              <p className="label">You Pay</p>
              <p className="amount">
                {formatCurrencyAmount(conversionResult.sourceAmount)}{" "}
                {buyerCurrency}
              </p>
            </div>

            <div className="arrow">→</div>

            <div className="side organizer-side">
              <p className="label">Organizer Receives</p>
              <p className="amount">
                {formatCurrencyAmount(conversionResult.targetAmount)}{" "}
                {organizerCurrency}
              </p>
            </div>
          </div>

          {rateRefreshTime < 30 && (
            <button onClick={onRefreshRate} className="btn-secondary">
              Refresh Rate
            </button>
          )}
        </div>
      )}

      {error && <div className="error">{error}</div>}

      <div className="button-group">
        <button onClick={onBack} disabled={loading}>
          Back
        </button>
        <button
          onClick={onReview}
          disabled={loading || !conversionResult}
          className="btn-primary"
        >
          {loading ? "Loading..." : "Review Order"}
        </button>
      </div>
    </div>
  );
}

interface CheckoutReviewProps {
  buyerCurrency: string;
  organizerCurrency: string;
  conversionResult: ConversionResult | null;
  loading: boolean;
  error: string | null;
  onConfirm: () => void;
  onEdit: () => void;
}

function CheckoutReview({
  buyerCurrency,
  organizerCurrency,
  conversionResult,
  loading,
  error,
  onConfirm,
  onEdit,
}: CheckoutReviewProps) {
  if (!conversionResult) return <div>No conversion data</div>;

  return (
    <div className="checkout-review">
      <h2>Confirm Your Order</h2>

      <div className="review-details">
        <div className="detail-row">
          <span>You Pay:</span>
          <strong>
            {formatCurrencyAmount(conversionResult.sourceAmount)}{" "}
            {buyerCurrency}
          </strong>
        </div>

        <div className="detail-row">
          <span>Exchange Rate:</span>
          <strong>
            1 {buyerCurrency} = {formatExchangeRate(conversionResult.rate)}{" "}
            {organizerCurrency}
          </strong>
        </div>

        <div className="detail-row highlight">
          <span>Organizer Receives:</span>
          <strong>
            {formatCurrencyAmount(conversionResult.targetAmount)}{" "}
            {organizerCurrency}
          </strong>
        </div>
      </div>

      <div className="terms">
        <p>
          This rate will be locked for 30 minutes once you confirm. After that,
          a new rate will be fetched.
        </p>
      </div>

      {error && <div className="error">{error}</div>}

      <div className="button-group">
        <button onClick={onEdit} disabled={loading}>
          Edit
        </button>
        <button
          onClick={onConfirm}
          disabled={loading}
          className="btn-primary"
        >
          {loading ? "Confirming..." : "Lock Rate & Proceed"}
        </button>
      </div>
    </div>
  );
}

interface CheckoutConfirmingProps {
  session: CheckoutSession | null;
  error: string | null;
}

function CheckoutConfirming({ session, error }: CheckoutConfirmingProps) {
  if (error) {
    return (
      <div className="checkout-error">
        <h2>Checkout Failed</h2>
        <p>{error}</p>
      </div>
    );
  }

  if (!session) {
    return (
      <div className="checkout-confirming">
        <h2>Confirming...</h2>
        <p>Please wait while we lock your exchange rate.</p>
      </div>
    );
  }

  const timeRemaining = getLockedRateTimeRemaining(session.lockedRate);
  const isValid = isLockedRateValid(session.lockedRate);

  return (
    <div className="checkout-success">
      <h2>Rate Locked!</h2>

      <div className="session-details">
        <p>
          <strong>Session ID:</strong> {session.sessionId}
        </p>
        <p>
          <strong>Rate Valid For:</strong> {timeRemaining} seconds
        </p>
        {!isValid && (
          <p className="warning">⚠️ Rate lock has expired. Please restart.</p>
        )}
      </div>

      <div className="transaction-summary">
        <p>
          Buyer pays <strong>{formatCurrencyAmount(session.buyerAmount)}</strong>{" "}
          {session.buyerCurrency}
        </p>
        <p>
          Organizer receives{" "}
          <strong>
            {formatCurrencyAmount(
              (session.buyerAmount *
                session.lockedRate.exchangeRate.rate) /
                BigInt(100_000_000)
            )}
          </strong>{" "}
          {session.organizerCurrency}
        </p>
      </div>

      <button className="btn-primary" onClick={() => window.location.reload()}>
        Proceed to Payment
      </button>
    </div>
  );
}

export default CurrencyCheckout;
