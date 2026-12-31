# The library

A small library for staff, patients and visitors: what it has, who borrows and what is owed for it.

## The collection

A title is a book, a journal, a disc, a video, research done at the facility, an e-book or something else. Authors, publishers and
categories are typed and offered again the next time, so there are no lists to fill in first.

A title that is lent has copies. Each has an inventory number, which is what the label or its barcode
says, where it came from, its price, its place and its condition. An e-book has no copies but a file, a
PDF or a picture, up to the size of other scanned documents. Research may have both. Rosela checks what kind of file it is, not
for viruses. Whoever puts an e-book there answers for the right to share it.

## Members and loans

A member has a number, a kind (employee, patient or public) and, when the facility wants, a last day.
Members are kept apart from the lists of employees and patients: being a member says nothing in a
medical record.

The facility sets how many days a loan lasts, how many a member may have at once and what a day of
being late costs. Until then it is seven days, three loans and no fine. A copy is lent to one member at a
time; a lost one is not lent. A loan can be kept longer while it is not late.

When a copy comes back, the days after the day it was due make a fine at the rate of the day it was
lent. For a copy that is damaged or lost the librarian types an amount; for a lost one the price is
proposed. The copy keeps that condition until someone changes it.

## Fines

A fine is paid in cash, by EDC or by transfer, or let off with a reason. Paid fines count in the shift of
whoever took the money and are journalised on the posting rule `receivable.service` (income from
services outside a visit). A fine that is not paid is only written down; it is not a receivable.

## Rights and reports

`library.title.read` searches the collection and opens e-books, and roles that work at the facility have
it. `library.loan.manage` runs the library, and only it sees who borrowed what. The pivot dataset
`library_loans` counts loans, what is late and fines.
