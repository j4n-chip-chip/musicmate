-- T2.2: accounts, login codes, sessions, who owns which upload and job, and monthly scan use.
CREATE TABLE users (
    id         UUID PRIMARY KEY,
    -- Students have no email: their teacher makes their account.
    email      TEXT UNIQUE,
    name       TEXT NOT NULL DEFAULT '',
    role       TEXT NOT NULL CHECK (role IN ('adult', 'teacher', 'student')),
    teacher_id UUID REFERENCES users (id),
    plan       TEXT NOT NULL DEFAULT 'free' CHECK (plan IN ('free', 'plus')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((role = 'student') = (teacher_id IS NOT NULL)),
    CHECK ((role = 'student') = (email IS NULL))
);

-- Only hashes of codes and tokens are kept, never the codes themselves.
CREATE TABLE login_codes (
    code_hash  BYTEA PRIMARY KEY,
    user_id    UUID NOT NULL REFERENCES users (id),
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE sessions (
    token_hash BYTEA PRIMARY KEY,
    user_id    UUID NOT NULL REFERENCES users (id),
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE uploads (
    key        TEXT PRIMARY KEY,
    owner      UUID NOT NULL REFERENCES users (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE jobs ADD COLUMN owner UUID REFERENCES users (id);

CREATE TABLE usage (
    user_id UUID NOT NULL REFERENCES users (id),
    month   TEXT NOT NULL, -- like 2026-12
    pages   INT NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, month)
);
