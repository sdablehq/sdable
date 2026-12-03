CREATE INDEX IF NOT EXISTS changes_project_time ON changes(project_id, COALESCE(-stage_entered_at_ms,1), id);
CREATE INDEX IF NOT EXISTS changes_project_stage_time ON changes(project_id, stage, COALESCE(-stage_entered_at_ms,1), id);
CREATE INDEX IF NOT EXISTS changes_project_active_time ON changes(project_id, (stage NOT IN ('Done','Cancelled')), COALESCE(-stage_entered_at_ms,1), id);
CREATE INDEX IF NOT EXISTS changes_project_created ON changes(project_id, created_at_ms DESC, id ASC);
