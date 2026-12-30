CREATE TABLE claims (
    id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    policy_number  text        NOT NULL,
    claimant_name  text        NOT NULL,
    claimant_email text        NOT NULL,
    incident_date  date        NOT NULL,
    claim_type     text        NOT NULL,
    description    text,
    total_cents    bigint      NOT NULL,
    items          jsonb       NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX claims_policy_number_idx ON claims (policy_number);
