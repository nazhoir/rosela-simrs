# Sisrute and SIRS Online

Two services of the Ministry of Health beside SATUSEHAT. Each has its own address, code and password,
set on _Layanan Kemenkes_ (`integration.kemkes.manage`). The password is kept encrypted and never shown.

## Referrals through Sisrute

An outgoing referral is recorded on _Rujukan_ first. With Sisrute on, _Kirim ke Sisrute_ opens a form
that starts with what the record holds: the last vital signs, the last signed note, allergies, the
doctor of the visit. Sisrute has codes of its own for facilities, diagnoses and reasons, so those are
picked again from its lists. What was sent stays with the referral (`integration.sisrute_referral`), and
it can be taken back there while the one here stays.

_Masuk dari Sisrute_ shows what other facilities send here on a day, with the patient's condition. A
patient with the same NIK is linked to their record. An answer (the patient can come, or not and why)
goes out at once. Nothing of an incoming referral is stored here; reading the list is in the audit trail.

Sisrute wants the NIK of the doctor and of the officer. It comes from the list of employees when it is
there, and is typed otherwise.

## Beds at SIRS Online

Give each room its kind of bed at SIRS Online. From then on a change of one of its beds (an admission, a
move, cleaning done, a bed out of use) reports the room again through the outbox, with the counts as
they are at that moment. A room without a kind, or out of use, is taken out there. A bed that is being
cleaned counts as taken, because no patient can have it yet.

Rosela finds its entries by the room's code at the end of the name, such as `Melati 1 (ML1)`, and
touches no others. Entries typed by hand for the same rooms have to be removed there once, or the beds
count twice.

The queue for a bed is always reported as 0: Rosela keeps no such list per room.

## Before production

Neither service was tried with a real account. The requests follow the ministry's
[bridging document of SIRS Online, version 3](https://sirs.kemkes.go.id/fo/downloads/bridging_rs_online_versi3_27012026.pdf);
it shows no answers for beds, so a status other than 200 is taken as a refusal. Send one room and one
referral first, and compare them with what the ministry's own site shows.
