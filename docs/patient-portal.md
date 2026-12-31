# Patient portal

`/portal` shows patients their own visits, released results and invoices, and lets them write to the
facility.

## Access

The registration desk invites a patient from the page of the patient. The activation code is handed over
in person, works for seven days and is shown once. The patient sets a password with the record number,
the birth date and the code. A forgotten password needs a new code.

## Announcements

_Pesan pasien_ has the announcements that show at the top of the portal, from a first day until a last
day or without end. They are plain text and the same for every patient, so nothing about a patient
belongs in them.

## Messages

A patient writes a question, a complaint or a suggestion. The desk sees those that wait for an answer
first; the answer carries the name of who gave it. A conversation is closed by the staff, and nothing can
be added after that.

- What was written stays as it was written, which the database enforces.
- Opening and answering a conversation is in the audit trail.
- A patient can send twenty messages an hour.
- Nobody is notified: the staff opens _Pesan pasien_ and the patient opens the portal. The form says
  where to go in an emergency.
- A complaint that needs follow-up is recorded in _Mutu dan keselamatan_ by hand.

## Rights

| Permission | Granted at first to |
| --- | --- |
| `portal.access.manage` | administrators and the registration desk |
| `portal.message.answer` | who manages access |
| `portal.announcement.manage` | who manages access |
