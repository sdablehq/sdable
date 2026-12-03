CREATE TABLE IF NOT EXISTS change_prepared (
 change_id TEXT PRIMARY KEY REFERENCES changes(id) ON DELETE CASCADE,
 marked INTEGER NOT NULL CHECK(marked IN (0,1)),
 operation_id TEXT NOT NULL,
 revision INTEGER NOT NULL CHECK(revision >= 1)
);
CREATE TABLE IF NOT EXISTS orchestration_projects (
 project_id TEXT PRIMARY KEY,
 record_json TEXT NOT NULL CHECK(json_valid(record_json))
);
CREATE TABLE IF NOT EXISTS orchestration_subscriptions (
 id TEXT PRIMARY KEY,
 project_id TEXT NOT NULL,
 change_id TEXT NOT NULL,
 source_key TEXT NOT NULL,
 active INTEGER NOT NULL CHECK(active IN (0,1)),
 record_json TEXT NOT NULL CHECK(json_valid(record_json)),
 UNIQUE(project_id,change_id,source_key)
);
CREATE UNIQUE INDEX IF NOT EXISTS orchestration_active_subscription
 ON orchestration_subscriptions(project_id,change_id)
 WHERE active=1 AND json_extract(record_json,'$.handedOver')=0;
CREATE TABLE IF NOT EXISTS orchestration_operations (
 id TEXT PRIMARY KEY,
 subscription_id TEXT NOT NULL REFERENCES orchestration_subscriptions(id),
 record_json TEXT NOT NULL CHECK(json_valid(record_json))
);

CREATE TABLE IF NOT EXISTS change_prepared_commands (
 id TEXT PRIMARY KEY, project_id TEXT NOT NULL, payload TEXT NOT NULL, result_json TEXT NOT NULL CHECK(json_valid(result_json))
);
CREATE TABLE IF NOT EXISTS orchestration_authorizations (
 id TEXT PRIMARY KEY, project_id TEXT NOT NULL, record_json TEXT NOT NULL CHECK(json_valid(record_json))
);
