-- sqlx migration: create http_request_logs
CREATE TABLE IF NOT EXISTS http_request_logs (
    id BIGINT PRIMARY KEY,
    url TEXT NOT NULL,
    method VARCHAR(10) NOT NULL,
    payload JSON,
    headers JSON,
    response JSON,
    status_code INTEGER,
    response_time DOUBLE PRECISION,
    error_message TEXT,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT now(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_http_request_logs_url ON http_request_logs(url);
CREATE INDEX IF NOT EXISTS idx_http_request_logs_method ON http_request_logs(method);
CREATE INDEX IF NOT EXISTS idx_http_request_logs_status_code ON http_request_logs(status_code);
CREATE INDEX IF NOT EXISTS idx_http_request_logs_created_at ON http_request_logs(created_at);
