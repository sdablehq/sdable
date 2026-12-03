## Implementation
- [x] Register the two existing command scopes without changing admission logic.
- [x] Verify native scope inventory and direct typed-error conversion.
- [x] Validate OpenSpec and retain proof boundaries.

Verification: `quality/cases/contracts/module-errors.test.ts` and the direct Rust `update_rejection_scopes_preserve_operation_identity_without_panicking` regression passed. Strict OpenSpec validation passed. This proves typed error identity and transport, not updater installation or Human confirmation.
