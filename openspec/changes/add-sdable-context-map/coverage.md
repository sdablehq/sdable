# Coverage

Status: Proposed. Implementation evidence is pending.

| Scenario | Owner / path | Minimum proof |
| --- | --- | --- |
| Map contains unsupported or contradictory facts | shared Sdable context validator | one invalid identity/relationship/path rejection |
| Explicit context boundaries remain representable | shared Sdable context validator | reciprocal cycle and zero-aggregate context accepted; retirement accepted; fake aggregate, negative revision and self-relation rejected |
| Accepted map is read and validated | shared Sdable context validator | model/revision/entries validate and canonical digest is stable |
| Coverage gaps and decision references remain explicit | shared Sdable context validator + Catalog inventory | unresolved key reported; missing/symlink/escape decision ref rejected |
| New Project selects v2 governance | Project governance setup | schema v2 activates only after empty revision-1 map validates |
| Existing Project upgrades to v2 | Project governance setup | explicit upgrade preserves v1 Changes and repairs inert map before activation |
| Governance mode follows model identity | compatibility/model boundary | external model-v2 follows Context Map rules; non-v2 modes read without it |
| v2 Change is created | shared Change material + ActionStore owner | native schema + Wave 4 pin + immutable Action anchor + draft landing agree |
| Proposal edits remain distinct from binding edits | landing proposal + ActionStore anchor guard | landing completion remains proposal; material base validation and Action receipt immutability are checked by their respective owners |
| Confirmed Draft revision starts without a materialization Action | startup and Change Authority | validate the approved material, bind the Attempt, and reject a stale revision |
| Landing remains draft or contradictory | shared landing validator | invalid kind/mutation/evidence/behaviorSpec containment rejected; ordinary read retained |
| Accepted map advanced after landing base | shared transition validator | stale base rejected without automatic rebase |
| Complete landing supplies classification and evidence | landing proposal + shared validator | kind/evidence valid; mixed has behavior Spec and mutation |
| Agent or Host validates a proposed landing | Core + Host read/validation adapter | Host returns Core result and no map write; OpenSpec is not semantic oracle |
| Approved Definition materializes a v2 Change | shared Change material owner | sidecars survive fixed projection/retry and participate in conflict/recovery |
| Structural Change is accepted | Accept shared material seam | archived Change + revision+1 map in one accepted commit |
| Behavioral Change is accepted | Accept shared material seam | accepted commit retains exact map content/revision |
| Accept conflicts or is interrupted | Accept shared material seam | source map unchanged; replay applies once/recognizes result/fails stale |
| Existing v1 Change is read or used | compatibility boundary | v1 pin behavior remains unchanged without map/landing |
| Context Map path escapes or is a link | shared path/containment owner | symlink/escape rejected before map read/write |

## Evidence Boundary

- The contract stage is verified by OpenSpec strict validation and an
  independent contract CR.
- Implementation tests prove only the minimum success, rejection and replay
  paths above; they do not claim broad Context Map population or architecture
  completeness.
- Wave 6 refactors and real packaged-app/UI acceptance are outside this Change.
