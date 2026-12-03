CREATE TABLE accept_preparation_requests (
 command_id TEXT PRIMARY KEY,
 project_id TEXT NOT NULL,
 request_json TEXT NOT NULL CHECK(json_valid(request_json)),
 state_json TEXT NOT NULL CHECK(json_valid(state_json))
);
