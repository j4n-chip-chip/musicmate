-- T2.9: private share links. A score is only reachable through its secret link.
CREATE TABLE shares (
    id         UUID PRIMARY KEY,
    -- Only the hash of the link's secret is kept.
    token_hash BYTEA NOT NULL UNIQUE,
    owner      UUID NOT NULL REFERENCES users (id),
    title      TEXT NOT NULL,
    musicxml   TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Takedown requests stay after the link is removed (share_id has no foreign key).
CREATE TABLE takedown_requests (
    id         UUID PRIMARY KEY,
    share_id   UUID NOT NULL,
    contact    TEXT NOT NULL,
    reason     TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
