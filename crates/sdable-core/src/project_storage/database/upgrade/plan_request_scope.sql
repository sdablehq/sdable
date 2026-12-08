ALTER TABLE definition_plan_project_receipts ADD COLUMN initiative_request TEXT
    CHECK (initiative_request IS NULL OR json_type(initiative_request) = 'null'
        OR (json_type(initiative_request) = 'array' AND json_array_length(initiative_request) = 2
            AND json_type(initiative_request,'$[0]') IS 'text'
            AND json_type(initiative_request,'$[1]') IS 'array'));
