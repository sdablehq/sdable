# Register missing update error identities

## Why
The existing cancellation and uncertain-install restart commands reference unregistered error scopes. Their rejection paths panic while building CommandError. Test-workbench integration reproduced the missing registrations in the pre-existing baseline.

## What Changes
Register the two operations in the existing shared error Catalog and add a direct conversion regression; preserve all update admission rules.

## Impact
Affected Spec: error-reporting. Existing app-update Current and add-macos-app-update delta continue to own confirmation and restart behavior. No Current promotion or Human acceptance is inferred.
