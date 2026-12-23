CREATE TABLE terminal_capture_registrations (
    attempt_id TEXT NOT NULL CHECK(length(attempt_id)>0),
    request_key TEXT NOT NULL CHECK(length(request_key)>0),
    workspace_id TEXT NOT NULL CHECK(length(workspace_id)>0),
    capture_id TEXT NOT NULL CHECK(length(capture_id)>0),
    ready INTEGER NOT NULL CHECK(ready IN (0,1)),
    PRIMARY KEY(attempt_id, request_key)
) STRICT;
CREATE UNIQUE INDEX terminal_capture_registrations_capture
    ON terminal_capture_registrations(attempt_id, capture_id);
