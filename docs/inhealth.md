# Mandiri Inhealth

Members of Mandiri Inhealth come with a card; the insurer guarantees a visit with a letter, the SJP.

## Connecting

_Inhealth_ keeps the address, the code of the facility and the token that Inhealth gives
(`integration.inhealth.manage`). The token is kept encrypted and never shown. Then give polyclinics,
doctors and tariffs their Inhealth code there. A tariff can have a price agreed with the insurer.

## Letters

With Inhealth on, a visit that is not for BPJS shows _Mandiri Inhealth_ to whoever may issue letters
(`inhealth.letter.manage`). Checking the card shows the product, class and company, and the primary care
facility. The letter is made at Inhealth first and recorded here with its number, one for a visit.

The referral, the diagnoses, the polyclinic and the note can be changed later. The card, the kind of care
and the class can't: delete the letter with a reason and make another.

## The bill

The bill of a letter is what the visit was charged, with the code of each tariff and the agreed price when
there is one. A visit the patient was admitted from is billed with the stay. It is worked out when it is
opened, so finish the record first. It is printed or saved as CSV for the claim. Nothing of it is sent
to Inhealth, and the receivable is made at the cashier as for other insurers.

What has no code yet is marked, because the insurer won't take it. Drugs have none.

## Before production

This was not tried with a real account, only against a mock server. Check a member and one letter at
Inhealth's test address first.
