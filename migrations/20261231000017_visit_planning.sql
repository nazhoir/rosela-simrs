-- SPDX-License-Identifier: AGPL-3.0-or-later
-- What surrounds a visit: appointments for a later day, referrals from and to
-- other facilities, consultations between staff, and scanned documents.

-- ----- appointments ---------------------------------------------------------

CREATE TABLE visit.appointment (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    -- Someone who was never here has no patient record until they come.
    patient_id       uuid REFERENCES patient.patient (id),
    full_name        text NOT NULL,
    phone            text,
    unit_id          uuid NOT NULL REFERENCES core.unit (id),
    schedule_id      uuid REFERENCES core.practice_schedule (id),
    practitioner_id  uuid REFERENCES core.employee (id),
    day              date NOT NULL,
    payer            text NOT NULL CHECK (payer IN ('self_pay', 'bpjs')),
    note             text,
    status           text NOT NULL DEFAULT 'booked' CHECK (status IN ('booked', 'arrived', 'cancelled')),
    visit_id         uuid UNIQUE REFERENCES visit.visit (id),
    cancelled_reason text,
    created_at       timestamptz NOT NULL DEFAULT now(),
    created_by       uuid NOT NULL REFERENCES iam.user_account (id),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CHECK ((status = 'arrived') = (visit_id IS NOT NULL)),
    CHECK ((status = 'cancelled') = (cancelled_reason IS NOT NULL))
);
CREATE INDEX appointment_day ON visit.appointment (facility_id, day);
CREATE INDEX appointment_schedule ON visit.appointment (schedule_id, day) WHERE status = 'booked';
CREATE UNIQUE INDEX appointment_once ON visit.appointment (patient_id, unit_id, day)
    WHERE status = 'booked';

-- ----- referrals ------------------------------------------------------------

CREATE TABLE visit.referral (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    visit_id       uuid NOT NULL REFERENCES visit.visit (id),
    direction      text NOT NULL CHECK (direction IN ('in', 'out')),
    -- Ours when the patient leaves, that of the other facility when they come.
    number         text,
    referred_on    date NOT NULL,
    other_facility text NOT NULL,
    other_address  text,
    other_doctor   text,
    kind           text NOT NULL
        CHECK (kind IN ('surgical', 'non_surgical', 'obstetric', 'child', 'other')),
    diagnosis      text NOT NULL,
    reason         text,
    transport      text CHECK (transport IN ('own', 'our_ambulance', 'other_ambulance')),
    recorded_at    timestamptz NOT NULL DEFAULT now(),
    recorded_by    uuid NOT NULL REFERENCES iam.user_account (id),
    voided_at      timestamptz,
    voided_by      uuid REFERENCES iam.user_account (id),
    void_reason    text,
    CHECK (direction = 'in' OR number IS NOT NULL),
    CHECK ((voided_at IS NULL) = (void_reason IS NULL))
);
CREATE INDEX referral_day ON visit.referral (facility_id, referred_on);
CREATE INDEX referral_visit ON visit.referral (visit_id);
-- A patient comes with one referral.
CREATE UNIQUE INDEX referral_in_once ON visit.referral (visit_id)
    WHERE direction = 'in' AND voided_at IS NULL;

-- ----- consultations --------------------------------------------------------

CREATE TABLE emr.consultation (
    id                uuid PRIMARY KEY,
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    visit_id          uuid NOT NULL REFERENCES visit.visit (id),
    -- Between doctors, or a nurse reporting to a doctor (SBAR).
    kind              text NOT NULL CHECK (kind IN ('medical', 'nursing')),
    purpose           text NOT NULL
        CHECK (purpose IN ('opinion', 'evaluation', 'joint_care', 'take_over', 'perioperative',
                           'report')),
    practitioner_id   uuid NOT NULL REFERENCES core.employee (id),
    urgent            boolean NOT NULL DEFAULT false,
    -- The question; for a nurse, the situation.
    question          text NOT NULL,
    background        text,
    assessment        text,
    recommendation    text,
    status            text NOT NULL DEFAULT 'requested'
        CHECK (status IN ('requested', 'answered', 'cancelled')),
    requested_at      timestamptz NOT NULL DEFAULT now(),
    requested_by      uuid NOT NULL REFERENCES iam.user_account (id),
    requested_by_name text NOT NULL,
    answer            text,
    answer_diagnosis  text,
    answered_at       timestamptz,
    answered_by       uuid REFERENCES iam.user_account (id),
    answered_by_name  text,
    cancelled_reason  text,
    CHECK ((status = 'answered') = (answer IS NOT NULL AND answered_at IS NOT NULL)),
    CHECK ((status = 'cancelled') = (cancelled_reason IS NOT NULL))
);
CREATE INDEX consultation_visit ON emr.consultation (visit_id);
CREATE INDEX consultation_open ON emr.consultation (facility_id, practitioner_id)
    WHERE status = 'requested';
CREATE INDEX consultation_day ON emr.consultation (facility_id, requested_at);

-- An answer belongs to the record: it is not changed afterwards.
CREATE FUNCTION emr.keep_answered_consultation() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.status <> 'requested' THEN
        RAISE EXCEPTION 'consultation % is closed', OLD.id;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER keep_answered_consultation BEFORE UPDATE ON emr.consultation
    FOR EACH ROW EXECUTE FUNCTION emr.keep_answered_consultation();

-- ----- scanned documents ----------------------------------------------------

CREATE TABLE emr.file (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    patient_id     uuid NOT NULL REFERENCES patient.patient (id),
    visit_id       uuid REFERENCES visit.visit (id),
    category       text NOT NULL
        CHECK (category IN ('identity', 'guarantee', 'referral', 'consent', 'result', 'letter',
                            'record', 'photo', 'other')),
    title          text NOT NULL,
    media_type     text NOT NULL
        CHECK (media_type IN ('application/pdf', 'image/jpeg', 'image/png', 'image/webp')),
    size           integer NOT NULL CHECK (size > 0),
    sha256         text NOT NULL CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    uploaded_at    timestamptz NOT NULL DEFAULT now(),
    uploaded_by    uuid NOT NULL REFERENCES iam.user_account (id),
    removed_at     timestamptz,
    removed_by     uuid REFERENCES iam.user_account (id),
    removed_reason text,
    CHECK ((removed_at IS NULL) = (removed_reason IS NULL))
);
CREATE INDEX file_patient ON emr.file (patient_id, uploaded_at DESC);
CREATE INDEX file_visit ON emr.file (visit_id) WHERE visit_id IS NOT NULL;
-- The same document twice for one patient is one document.
CREATE UNIQUE INDEX file_once ON emr.file (patient_id, sha256) WHERE removed_at IS NULL;

-- Apart from the list, which is read far more often.
CREATE TABLE emr.file_content (
    file_id     uuid PRIMARY KEY REFERENCES emr.file (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    content     bytea NOT NULL
);
-- Scans are compressed already.
ALTER TABLE emr.file_content ALTER COLUMN content SET STORAGE EXTERNAL;

-- ----- rights ---------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('visit.referral.manage', 'Record referrals from and to other facilities'),
    ('emr.consultation.request', 'Ask a doctor for a consultation or report to one'),
    ('emr.consultation.answer', 'Answer consultations'),
    ('emr.file.manage', 'Add and remove scanned documents of patients');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('visit.visit.manage', 'visit.referral.manage'),
             ('emr.note.write', 'visit.referral.manage'),
             ('emr.note.write', 'emr.consultation.request'),
             ('emr.diagnosis.write', 'emr.consultation.answer'),
             ('visit.visit.manage', 'emr.file.manage'),
             ('emr.note.write', 'emr.file.manage')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['visit.appointment', 'visit.referral', 'emr.consultation', 'emr.file',
                             'emr.file_content'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

REVOKE UPDATE ON emr.file_content FROM rosela_emr;
REVOKE ALL ON emr.file_content FROM rosela_readonly;
