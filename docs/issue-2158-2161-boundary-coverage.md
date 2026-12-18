# Pool lifecycle boundary coverage

Lifecycle boundary tests should exercise invalid transition ordering as well as
the happy path: referrer self/cycle rejection, max-stake zero and overflow
inputs, description length and Unicode limits, and ready/close calls repeated
or made before their timestamps. Every rejected transition must leave the pool
and referral counters unchanged.

The tests use the in-memory Soroban harness so authorization and ledger-time
boundaries remain deterministic without installing external services.
