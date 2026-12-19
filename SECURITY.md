# Security Policy

## Supported Versions

The table below lists which versions of PreDiFi currently receive security fixes.

| Version | Supported          |
| ------- | ------------------ |
| `main`  | :white_check_mark: |
| older branches | :x:       |

We recommend always using the latest code from the `main` branch. Fixes are not back-ported to older branches unless a release is explicitly tagged.

## Reporting a Vulnerability

**Please do not open a public GitHub issue for security vulnerabilities.**

To report a vulnerability privately, send an email to:

```
security@predifi.xyz
```

Include the following in your report:

- A clear description of the issue and the potential impact
- The component or file(s) affected (contract, backend, frontend, etc.)
- Steps to reproduce or a proof-of-concept demonstrating the problem (without including live exploit code)
- Any suggested mitigation if you have one

If you are unsure whether an issue qualifies as a security vulnerability, err on the side of caution and email us anyway.

### GitHub Private Security Advisories

As an alternative to email, you can open a [private security advisory](https://github.com/PrediFi/predifi/security/advisories/new) directly on this repository. GitHub keeps advisory drafts confidential until we choose to publish them.

## Response Timeline

| Milestone                             | Target time      |
| ------------------------------------- | ---------------- |
| Acknowledgement of your report        | Within **48 hours** |
| Initial triage and severity assessment | Within **5 business days** |
| Status update (fix in progress / won't fix / needs more info) | Within **10 business days** |
| Patch release or advisory publication  | Depends on severity — critical issues are prioritised |

We will keep you informed at each stage. If you have not received an acknowledgement within 48 hours, please follow up by replying to your original email.

## Disclosure Policy

We follow a **coordinated disclosure** model:

1. Reporter submits a vulnerability privately.
2. We triage, confirm, and develop a fix.
3. We agree on a disclosure date with the reporter (typically 90 days from the initial report, or sooner if a fix is ready).
4. We publish a GitHub Security Advisory and release the patch simultaneously.
5. Credit is given to the reporter unless they prefer to remain anonymous.

We ask that you do not publicly disclose the vulnerability until a patch has been released or the agreed disclosure date has passed.

## Scope

The following are in scope for vulnerability reports:

- Smart contracts in the `contract/` directory
- Backend API in the `backend/` directory
- Frontend application in the `frontend/` directory
- Infrastructure-as-code in the `terraform/` directory

The following are out of scope:

- Third-party dependencies (please report those to the relevant upstream project)
- Issues already publicly known or previously reported
- Theoretical vulnerabilities with no demonstrated impact

## Front-Running and MEV Considerations for Predictions

This section documents the threat model for `place_prediction` and related prediction flows, as requested in issue #2187.

### How `place_prediction` works

`place_prediction` records a user's position (outcome + stake) against a prediction pool. Payouts are determined by the pool's resolved outcome and the relative stake distribution at resolution time — not by the order in which predictions were submitted. The contract does not read an external price feed at prediction time; resolution is a separate, privileged step.

### Concrete front-running vectors and exploitability

| Vector | Description | Exploitability on Soroban |
| --- | --- | --- |
| Copy/oppose pending positions | Observing a pending `place_prediction` and submitting a counter-position before it lands. | **Low.** Stellar has no public mempool in the Ethereum sense; pending transactions are not broadcast to a global pool that arbitrary parties can inspect and reorder. |
| Pool-state manipulation | Inflating one side of the pool to skew payout ratios before others predict. | **Low–Medium.** Any manipulation is visible on-ledger and costs the attacker real stake; payouts are proportional, so skewing the pool also dilutes the attacker's own return. |
| Oracle / price-feed timing | Racing a resolution transaction against a price move. | **Out of scope of `place_prediction`.** Resolution is a separate privileged call; see the resolution flow for its own controls. |
| Transaction-ordering (leader) advantage | A validator/leader choosing ordering within a ledger. | **Low.** Soroban applies transactions in a deterministic order within a ledger close; there is no public auction for ordering, and fee-bump/sequence semantics do not expose a general reordering market. |

### Commit-reveal feasibility on Soroban

A commit-reveal scheme (store `hash(position || nonce)`, reveal within a window) is technically feasible: commitments can be stored as contract data entries keyed by `(user, prediction_id)`, with a reveal window enforced by ledger timestamp. However, it introduces meaningful costs:

- **Storage/gas:** two writes per prediction (commit + reveal) and persistent storage for pending commitments.
- **Liveness:** users who commit but never reveal lose their stake or must be refunded, requiring abort handling.
- **UX:** a two-transaction flow is a significant regression for a prediction market where positions are not secret in the first place.

Given the low exploitability of the vectors above on Stellar/Soroban, commit-reveal is **not currently recommended** as a default. It remains an option if a future feature introduces hidden-information positions.

### MEV implications on Stellar/Soroban

Unlike Ethereum, Stellar does not expose a public mempool where pending transactions can be observed and reordered. Transactions are submitted to validators and included in a ledger close in a deterministic order; fee-bump transactions and sequence numbers affect inclusion and replacement of a user's own transactions, not arbitrary reordering of others'. As a result, the classic MEV front-running profile is substantially reduced. Residual risk is limited to on-ledger pool-state manipulation, which is bounded by the attacker's own capital at stake.

## Legal

We will not take legal action against researchers who act in good faith, make a reasonable effort to avoid privacy violations and service disruption, and follow this policy. We consider responsible security research a valuable contribution to the project.
