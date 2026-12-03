# Scenario coverage

Update cancellation or uncertain-install restart is rejected: `quality/cases/contracts/module-errors.test.ts` inventories native command scopes; `crates/sdable-core/src/error/tests.rs::update_rejection_scopes_preserve_operation_identity_without_panicking` exercises real error conversion. This proves identity/transport, not a native updater installation or Human confirmation.
