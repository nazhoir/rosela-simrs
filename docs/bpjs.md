# BPJS VClaim

Rosela-SIMRS talks to BPJS Kesehatan VClaim 2.0 so that JKN patients can be served: the
registration desk checks the participant, picks the referral and issues the SEP (Surat
Eligibilitas Peserta) of the visit; a doctor issues a control letter (surat kontrol) for the next
visit; the cashier settles the visit with its SEP instead of taking money.

## Connecting a facility

1. Get the VClaim credentials from BPJS: the consumer id (cons id), the secret key, the user key,
   the gateway address for development and for production, and the TrustMark documentation.
2. In Rosela, open **BPJS VClaim** (Administrasi) and fill in the environment, the VClaim address,
   the cons id, the facility's PPK code, the secret key and the user key. The secret key and the
   user key are encrypted with the installation's data key and are never shown again; leave them
   empty to keep them.
3. Fill in the BPJS polyclinic code (kode poli, for example `INT`, `JAN`, `IGD`) of each polyclinic
   and emergency unit, and the BPJS doctor code (kode DPJP) of each doctor.
4. Turn it on, and test in the BPJS development environment first.

## How it works

- **Participant.** The desk checks a card number (13 digits) or a NIK for the visit date. Rosela
  shows the name, the status (AKTIF or not), the class, the kind of participant and the primary
  care facility, as BPJS gives them.
- **Referrals.** Referrals from primary care and from other hospitals are listed with their
  validity (90 days from the referral date); an expired one cannot be chosen.
- **SEP.** A visit registered with payer BPJS gets its SEP from a referral, from a control letter
  issued here (the SEP then carries the letter and the referral of the visit that issued it), or,
  in the emergency department, without a referral. Rosela checks the participant is active before
  asking for the SEP, and sends the polyclinic code of the visit's unit, the doctor's DPJP code,
  the initial diagnosis (ICD-10), the class the participant is entitled to and the medical record
  number. A SEP can be deleted with a reason, at BPJS and here.
- **Control letters.** On a visit with a SEP, a doctor or the desk issues a control letter for a
  later day, polyclinic and doctor (VClaim RencanaKontrol). The next visit's SEP can use it.
- **Cashier.** A BPJS visit is settled with the method "Dijamin BPJS (SEP)" and only when it has a
  SEP; cash and EDC are refused for it, and that method is refused for a self-paying visit. The
  invoice lines stay as the basis of the claim.
- **Errors.** When BPJS refuses a request, its own message is shown to the operator.

VClaim is called directly while the patient waits, not through the outbox.

## Before production

The request signature (HMAC-SHA256 of `cons_id&timestamp` with the secret key), the decryption of
answers (AES-256-CBC with a key derived from the cons id, secret and timestamp, then LZ-String) and
the VClaim 2.0 field names follow how bridging libraries in use describe them. They were checked
only against a mock server in the tests. Check them against the TrustMark documentation and the
VClaim catalogue BPJS gives the facility, in the development environment, before production.

Not done yet: SEP for inpatients, updating a SEP, the claim to INA-CBG (E-Klaim), Aplicares and
PRB (back-referral) letters.
