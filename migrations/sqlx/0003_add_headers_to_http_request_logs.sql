-- sqlx migration: add headers column to http_request_logs
ALTER TABLE http_request_logs ADD COLUMN IF NOT EXISTS headers JSON;
