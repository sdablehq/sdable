ALTER TABLE turns ADD COLUMN provider_duration_ms INTEGER CHECK(provider_duration_ms IS NULL OR provider_duration_ms >= 0);
