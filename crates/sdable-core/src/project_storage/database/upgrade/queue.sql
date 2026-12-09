CREATE TABLE IF NOT EXISTS orchestration_queue_entries (
 project_id TEXT NOT NULL,
 object_kind TEXT NOT NULL CHECK(object_kind IN ('change','initiative')),
 object_id TEXT NOT NULL,
 position INTEGER NOT NULL CHECK(position >= 0),
 state TEXT NOT NULL CHECK(state IN ('waiting','removed')),
 PRIMARY KEY(project_id,object_kind,object_id),
 CHECK((state='waiting' AND position > 0) OR (state='removed' AND position = 0))
);
CREATE UNIQUE INDEX IF NOT EXISTS orchestration_queue_position
 ON orchestration_queue_entries(project_id,position) WHERE state='waiting';
