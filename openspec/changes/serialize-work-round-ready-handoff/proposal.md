## Why

A WorkRound may miss a durably ended worker Turn when submission returns an error. A Ready request can also start review while the worker still owns execution and let the same worker submit a second request after a continue or failure. The sidebar can mistake an open, playing round for a live Turn. It can also show a new worker as a separate discussion before its round binding reaches the Rail.

## What Changes

- Admit at most one Ready request per worker Session and preserve exact retry identity. Material preparation that needs more worker action does not consume that slot.
- Drive the handoff from committed Turn outcome and released ownership; dispatch one reviewer for the admitted request.
- Interpret late Review settlement independently of worker completion and project activity from the bound role’s actual Turn.

- Commit worker Session admission with its WorkRound binding and let the Rail add rows from the authoritative snapshot.

## Impact

Ready tool, WorkRound coordinator and Change sidebar. Existing Human control, Git write admission, exact Review input, Core Ready and Accept remain authoritative.
