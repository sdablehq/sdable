ALTER TABLE definition_plan_project_receipts ADD COLUMN raw_payload_digest TEXT
    CHECK (raw_payload_digest IS NULL OR
        (length(raw_payload_digest) = 64 AND raw_payload_digest NOT GLOB '*[^0-9a-f]*'));
