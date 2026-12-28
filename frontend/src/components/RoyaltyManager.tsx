/**
 * Royalty Manager Component
 * 
 * React component for configuring and managing ticket revenue
 * distribution across multiple artist wallets.
 */

"use client";

import React, { useState, useCallback, useEffect } from "react";
import {
  setRoyaltySplits,
  distributeRoyalties,
  queryRoyaltyLedger,
  queryRecipientRoyalties,
  queryEntityRoyaltyStats,
  RoyaltySplitRecipient,
  RoyaltyDistributionRecord,
  calculateRecipientShare,
  validateRoyaltySplits,
  formatPercentage,
  formatAmount,
  ROYALTY_PRESETS,
} from "@/services/royaltyDistribution";
import { Contract } from "@stellar/js-sdk";

interface RoyaltyManagerProps {
  contract: Contract;
  entityId: string;
  entityType: string;
  adminAddress: string;
  tokenAddress: string;
  onConfigured?: (recipients: RoyaltySplitRecipient[]) => void;
  onDistributed?: (records: RoyaltyDistributionRecord[]) => void;
}

type ManagerStep = "configure" | "distribute" | "review" | "confirming";

interface ManagerState {
  step: ManagerStep;
  recipients: RoyaltySplitRecipient[];
  distributionAmount: bigint | null;
  validationError: string | null;
  loading: boolean;
  error: string | null;
  distributionRecords: RoyaltyDistributionRecord[] | null;
  ledgerRecords: RoyaltyDistributionRecord[];
  ledgerLoading: boolean;
}

/**
 * RoyaltyManager Component
 * 
 * Provides UI for:
 * - Configuring royalty splits
 * - Setting up recipients with percentages
 * - Distributing revenue
 * - Viewing distribution history
 */
export function RoyaltyManager({
  contract,
  entityId,
  entityType,
  adminAddress,
  tokenAddress,
  onConfigured,
  onDistributed,
}: RoyaltyManagerProps): JSX.Element {
  const [state, setState] = useState<ManagerState>({
    step: "configure",
    recipients: [],
    distributionAmount: null,
    validationError: null,
    loading: false,
    error: null,
    distributionRecords: null,
    ledgerRecords: [],
    ledgerLoading: false,
  });

  /**
   * Add a new recipient to the configuration
   */
  const handleAddRecipient = useCallback(() => {
    setState((prev) => ({
      ...prev,
      recipients: [
        ...prev.recipients,
        { address: "", percentageBps: 0 },
      ],
      validationError: null,
    }));
  }, []);

  /**
   * Remove a recipient from the configuration
   */
  const handleRemoveRecipient = useCallback((index: number) => {
    setState((prev) => ({
      ...prev,
      recipients: prev.recipients.filter((_, i) => i !== index),
      validationError: null,
    }));
  }, []);

  /**
   * Update a recipient's details
   */
  const handleUpdateRecipient = useCallback(
    (index: number, field: keyof RoyaltySplitRecipient, value: any) => {
      setState((prev) => {
        const updated = [...prev.recipients];
        if (field === "percentageBps") {
          updated[index].percentageBps = parseInt(value) || 0;
        } else {
          updated[index][field] = value;
        }
        return {
          ...prev,
          recipients: updated,
          validationError: null,
        };
      });
    },
    []
  );

  /**
   * Validate and save royalty configuration
   */
  const handleSaveConfiguration = useCallback(async () => {
    // Validate
    const error = validateRoyaltySplits(state.recipients);
    if (error) {
      setState((prev) => ({ ...prev, validationError: error }));
      return;
    }

    setState((prev) => ({ ...prev, loading: true, error: null }));

    try {
      await setRoyaltySplits(
        contract,
        entityId,
        entityType,
        state.recipients,
        adminAddress
      );

      setState((prev) => ({
        ...prev,
        loading: false,
        step: "distribute",
      }));

      onConfigured?.(state.recipients);
    } catch (err) {
      setState((prev) => ({
        ...prev,
        loading: false,
        error: `Failed to save configuration: ${err}`,
      }));
    }
  }, [
    contract,
    entityId,
    entityType,
    state.recipients,
    adminAddress,
    onConfigured,
  ]);

  /**
   * Handle distribution amount change
   */
  const handleDistributionAmountChange = useCallback((amountStr: string) => {
    if (!amountStr) {
      setState((prev) => ({ ...prev, distributionAmount: null }));
      return;
    }

    try {
      const amount = BigInt(amountStr);
      setState((prev) => ({
        ...prev,
        distributionAmount: amount,
        validationError: null,
      }));
    } catch (err) {
      setState((prev) => ({
        ...prev,
        validationError: "Invalid amount format",
      }));
    }
  }, []);

  /**
   * Preview distribution
   */
  const handlePreviewDistribution = useCallback(() => {
    if (!state.distributionAmount || state.distributionAmount <= 0n) {
      setState((prev) => ({
        ...prev,
        validationError: "Please enter a valid distribution amount",
      }));
      return;
    }

    setState((prev) => ({ ...prev, step: "review" }));
  }, [state.distributionAmount]);

  /**
   * Execute distribution
   */
  const handleConfirmDistribution = useCallback(async () => {
    if (!state.distributionAmount) return;

    setState((prev) => ({ ...prev, step: "confirming", loading: true, error: null }));

    try {
      const records = await distributeRoyalties(
        contract,
        entityId,
        state.distributionAmount,
        tokenAddress,
        adminAddress
      );

      setState((prev) => ({
        ...prev,
        loading: false,
        distributionRecords: records,
        step: "confirming",
      }));

      // Refresh ledger
      await loadLedger();

      onDistributed?.(records);
    } catch (err) {
      setState((prev) => ({
        ...prev,
        loading: false,
        error: `Distribution failed: ${err}`,
        step: "review",
      }));
    }
  }, [contract, entityId, state.distributionAmount, tokenAddress, adminAddress, onDistributed]);

  /**
   * Load distribution ledger
   */
  const loadLedger = useCallback(async () => {
    setState((prev) => ({ ...prev, ledgerLoading: true }));

    try {
      const records = await queryRoyaltyLedger(contract, entityId, 0, 50);
      setState((prev) => ({
        ...prev,
        ledgerRecords: records,
        ledgerLoading: false,
      }));
    } catch (err) {
      setState((prev) => ({
        ...prev,
        ledgerLoading: false,
        error: `Failed to load ledger: ${err}`,
      }));
    }
  }, [contract, entityId]);

  /**
   * Load ledger on mount and when entity changes
   */
  useEffect(() => {
    loadLedger();
  }, [loadLedger]);

  /**
   * Reset to configuration step
   */
  const handleReset = useCallback(() => {
    setState((prev) => ({
      ...prev,
      step: "configure",
      distributionAmount: null,
      validationError: null,
      error: null,
      distributionRecords: null,
    }));
  }, []);

  /**
   * Apply a preset configuration
   */
  const handleApplyPreset = useCallback(
    (preset: RoyaltySplitRecipient[]) => {
      setState((prev) => ({
        ...prev,
        recipients: preset,
        validationError: null,
      }));
    },
    []
  );

  // Render based on current step
  switch (state.step) {
    case "configure":
      return (
        <RoyaltyConfiguration
          recipients={state.recipients}
          onAddRecipient={handleAddRecipient}
          onRemoveRecipient={handleRemoveRecipient}
          onUpdateRecipient={handleUpdateRecipient}
          onSave={handleSaveConfiguration}
          onApplyPreset={handleApplyPreset}
          loading={state.loading}
          error={state.error}
          validationError={state.validationError}
        />
      );

    case "distribute":
      return (
        <DistributionSetup
          recipients={state.recipients}
          onAmountChange={handleDistributionAmountChange}
          onPreview={handlePreviewDistribution}
          onReset={handleReset}
          loading={state.loading}
          error={state.error}
          validationError={state.validationError}
          amount={state.distributionAmount}
        />
      );

    case "review":
      return (
        <DistributionReview
          recipients={state.recipients}
          amount={state.distributionAmount!}
          onConfirm={handleConfirmDistribution}
          onEdit={() => setState((prev) => ({ ...prev, step: "distribute" }))}
          loading={state.loading}
          error={state.error}
        />
      );

    case "confirming":
      return (
        <DistributionConfirming
          records={state.distributionRecords}
          error={state.error}
        />
      );
  }
}

// ═══════════════════════════════════════════════════════════════════════════
// SUB-COMPONENTS
// ═══════════════════════════════════════════════════════════════════════════

interface RoyaltyConfigurationProps {
  recipients: RoyaltySplitRecipient[];
  onAddRecipient: () => void;
  onRemoveRecipient: (index: number) => void;
  onUpdateRecipient: (
    index: number,
    field: keyof RoyaltySplitRecipient,
    value: any
  ) => void;
  onSave: () => void;
  onApplyPreset: (preset: RoyaltySplitRecipient[]) => void;
  loading: boolean;
  error: string | null;
  validationError: string | null;
}

function RoyaltyConfiguration({
  recipients,
  onAddRecipient,
  onRemoveRecipient,
  onUpdateRecipient,
  onSave,
  onApplyPreset,
  loading,
  error,
  validationError,
}: RoyaltyConfigurationProps) {
  const totalBps = recipients.reduce((sum, r) => sum + r.percentageBps, 0);

  return (
    <div className="royalty-configuration">
      <h2>Configure Royalty Splits</h2>

      {error && <div className="error-message">{error}</div>}
      {validationError && <div className="error-message">{validationError}</div>}

      <div className="presets">
        <h3>Quick Presets</h3>
        <button
          onClick={() =>
            onApplyPreset(ROYALTY_PRESETS.PRODUCER_ARTIST("producer_addr", "artist_addr"))
          }
        >
          Producer/Artist (20/80)
        </button>
        <button
          onClick={() =>
            onApplyPreset(
              ROYALTY_PRESETS.LABEL_PRODUCER_ARTIST(
                "label_addr",
                "producer_addr",
                "artist_addr"
              )
            )
          }
        >
          Label/Producer/Artist (10/20/70)
        </button>
      </div>

      <div className="recipients-list">
        <h3>Recipients</h3>
        {recipients.map((recipient, index) => (
          <div key={index} className="recipient-row">
            <input
              type="text"
              placeholder="Stellar address"
              value={recipient.address}
              onChange={(e) => onUpdateRecipient(index, "address", e.target.value)}
              disabled={loading}
            />
            <input
              type="number"
              placeholder="Percentage"
              value={recipient.percentageBps / 100 || ""}
              onChange={(e) =>
                onUpdateRecipient(index, "percentageBps", (parseFloat(e.target.value) || 0) * 100)
              }
              disabled={loading}
              min="0.01"
              max="100"
              step="0.01"
            />
            <span>{formatPercentage(recipient.percentageBps)}</span>
            <button onClick={() => onRemoveRecipient(index)} disabled={loading}>
              Remove
            </button>
          </div>
        ))}
      </div>

      <div className="total-bps">
        <p>
          Total: {formatPercentage(totalBps)}
          {totalBps !== 10000 && <span className="warning"> ⚠️ Must equal 100%</span>}
        </p>
      </div>

      <div className="actions">
        <button onClick={onAddRecipient} disabled={loading}>
          Add Recipient
        </button>
        <button onClick={onSave} disabled={loading || totalBps !== 10000} className="primary">
          {loading ? "Saving..." : "Save Configuration"}
        </button>
      </div>
    </div>
  );
}

interface DistributionSetupProps {
  recipients: RoyaltySplitRecipient[];
  onAmountChange: (amount: string) => void;
  onPreview: () => void;
  onReset: () => void;
  loading: boolean;
  error: string | null;
  validationError: string | null;
  amount: bigint | null;
}

function DistributionSetup({
  recipients,
  onAmountChange,
  onPreview,
  onReset,
  loading,
  error,
  validationError,
  amount,
}: DistributionSetupProps) {
  return (
    <div className="distribution-setup">
      <h2>Distribute Revenue</h2>

      {error && <div className="error-message">{error}</div>}
      {validationError && <div className="error-message">{validationError}</div>}

      <div className="amount-input">
        <label>Amount to distribute:</label>
        <input
          type="text"
          placeholder="0"
          onChange={(e) => onAmountChange(e.target.value)}
          disabled={loading}
        />
      </div>

      <div className="recipients-preview">
        <h3>Recipients will receive:</h3>
        {recipients.map((recipient, index) => (
          <div key={index} className="recipient-preview">
            <span>{recipient.address.substring(0, 10)}...</span>
            <span>{formatPercentage(recipient.percentageBps)}</span>
            {amount && (
              <span className="amount">
                {formatAmount(calculateRecipientShare(amount, recipient.percentageBps))}
              </span>
            )}
          </div>
        ))}
      </div>

      <div className="actions">
        <button onClick={onReset} disabled={loading}>
          Back
        </button>
        <button onClick={onPreview} disabled={loading || !amount} className="primary">
          Preview Distribution
        </button>
      </div>
    </div>
  );
}

interface DistributionReviewProps {
  recipients: RoyaltySplitRecipient[];
  amount: bigint;
  onConfirm: () => void;
  onEdit: () => void;
  loading: boolean;
  error: string | null;
}

function DistributionReview({
  recipients,
  amount,
  onConfirm,
  onEdit,
  loading,
  error,
}: DistributionReviewProps) {
  return (
    <div className="distribution-review">
      <h2>Review Distribution</h2>

      {error && <div className="error-message">{error}</div>}

      <div className="summary">
        <h3>Total Amount: {formatAmount(amount)}</h3>
      </div>

      <table className="distribution-table">
        <thead>
          <tr>
            <th>Recipient</th>
            <th>Percentage</th>
            <th>Amount</th>
          </tr>
        </thead>
        <tbody>
          {recipients.map((recipient, index) => (
            <tr key={index}>
              <td>{recipient.address}</td>
              <td>{formatPercentage(recipient.percentageBps)}</td>
              <td>{formatAmount(calculateRecipientShare(amount, recipient.percentageBps))}</td>
            </tr>
          ))}
        </tbody>
      </table>

      <div className="actions">
        <button onClick={onEdit} disabled={loading}>
          Edit
        </button>
        <button onClick={onConfirm} disabled={loading} className="primary">
          {loading ? "Distributing..." : "Confirm & Distribute"}
        </button>
      </div>
    </div>
  );
}

interface DistributionConfirmingProps {
  records: RoyaltyDistributionRecord[] | null;
  error: string | null;
}

function DistributionConfirming({ records, error }: DistributionConfirmingProps) {
  if (error) {
    return (
      <div className="distribution-error">
        <h2>Distribution Failed</h2>
        <p>{error}</p>
      </div>
    );
  }

  if (!records) {
    return (
      <div className="distribution-confirming">
        <h2>Distributing...</h2>
        <p>Please wait while your distribution is being processed.</p>
      </div>
    );
  }

  return (
    <div className="distribution-success">
      <h2>Distribution Complete!</h2>
      <p>Successfully distributed to {records.length} recipients</p>

      <table className="records-table">
        <thead>
          <tr>
            <th>Recipient</th>
            <th>Amount</th>
            <th>Percentage</th>
          </tr>
        </thead>
        <tbody>
          {records.map((record, index) => (
            <tr key={index}>
              <td>{record.recipient}</td>
              <td>{formatAmount(record.recipientAmount)}</td>
              <td>{formatPercentage(record.percentageBps)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export default RoyaltyManager;
