-- sqlx migration: create rate_limit_controls
CREATE TABLE IF NOT EXISTS rate_limit_controls (
    id BIGINT PRIMARY KEY,
    domain VARCHAR(255) NOT NULL UNIQUE,
    blocked_at TIMESTAMP WITH TIME ZONE NOT NULL,
    wait_time_minutes INTEGER DEFAULT 15,
    unblock_at TIMESTAMP WITH TIME ZONE NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT now(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_rate_limit_controls_unblock_at ON rate_limit_controls(unblock_at);
