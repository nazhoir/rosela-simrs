# Blood bank

Page _Bank darah_ (`/blood`), schema `blood`. For a hospital that collects blood itself, and as well for one
that only keeps a small stock from an outside blood centre.

## From donor to bag

1. A component list comes first: name, kind, how many days it keeps, price of a bag. Nothing is seeded,
   because prices and products differ.
2. A donor is registered once. A donor can be barred until a day, or until someone lifts it.
3. A donation records weight, haemoglobin and blood pressure. These limits are checked, after the Indonesian
   regulation on transfusion standards (Permenkes 91/2015):

   | Criterion              | Limit                              |
   | ---------------------- | ---------------------------------- |
   | Age                    | 17 years or more                   |
   | Since the last one     | 60 days or more                    |
   | Weight                 | 45 kg for 350 mL, 55 kg for 450 mL |
   | Haemoglobin            | 12.5 to 17 g/dL                    |
   | Systolic and diastolic | 90 to 160 and 60 to 100 mmHg       |

   Someone who misses one is refused, unless a doctor allows it. Who and why is then kept with the donation.
   The questionnaire and the consent stay on paper.

4. HIV, HBsAg, HCV and syphilis must all be negative before blood can go into stock; the database checks this
   too. Malaria is for endemic areas. One reactive test rejects the donation and bars the donor. The donor
   list then only says "Uji saring reaktif", not which test.
5. A cleared donation is made into bags, at most as many as the bag has parts. Each expires after the days
   of its component, counted from the donation.

Bags from outside are taken in with the name of the blood centre and the number and dates on the bag.

## Handing out

- The recipient is a visit here, or a name for a patient of another facility.
- The cross-match and who received the blood are required.
- Bags that are expired or gone are refused. Red cells, plasma and whole blood of a group that does not fit
  are refused too, unless a doctor ordered it, which is kept with the hand-out. The rules are in
  `rosela_domain::blood::compatible`.
- For a visit the price goes on the invoice as an extra charge. A visit that is paid has to be reopened by
  the cashier first.
- A hand-out that is taken back returns the bags to the stock, or discards them, and removes the charge while
  the invoice is unpaid.

What happens at the bedside is the clinical form _Monitoring transfusi_. Consumables of the blood bank go
through the stock pages like those of any unit.

## Rights and reports

`blood.stock.read` shows the stock and what was handed out, `blood.bank.manage` does everything else. Report
data: _Donasi darah_, _Kantong darah_, _Darah diserahkan_.
