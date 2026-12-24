-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The registry keeps only what installations chose to send. No IP address,
-- no exact time of contact (days only), no patient data of any kind.
-- Installations silent for 12 months are deleted with everything they sent.

CREATE SCHEMA IF NOT EXISTS registry;

CREATE TABLE registry.installation (
    installation_id uuid PRIMARY KEY,
    rosela_version  text NOT NULL,
    os              text,
    first_seen      date NOT NULL DEFAULT current_date,
    last_seen       date NOT NULL DEFAULT current_date
);

CREATE TABLE registry.facility (
    installation_id uuid NOT NULL REFERENCES registry.installation (installation_id) ON DELETE CASCADE,
    facility_ref    uuid NOT NULL,
    name            text NOT NULL,
    kind            text NOT NULL,
    regency         text,
    province        text,
    contact_email   text,
    public_listing  boolean NOT NULL,
    updated_on      date NOT NULL DEFAULT current_date,
    PRIMARY KEY (installation_id, facility_ref)
);

CREATE TABLE registry.monthly_stats (
    installation_id      uuid NOT NULL REFERENCES registry.installation (installation_id) ON DELETE CASCADE,
    facility_ref         uuid NOT NULL,
    month                text NOT NULL CHECK (month ~ '^\d{4}-\d{2}$'),
    rosela_version       text NOT NULL,
    enabled_modules      text[] NOT NULL,
    active_users_range   text NOT NULL,
    monthly_visits_range text NOT NULL,
    bed_count_range      text NOT NULL,
    PRIMARY KEY (installation_id, facility_ref, month)
);
