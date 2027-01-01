# Files of employees and payroll

## The file

_Kepegawaian_ holds what is kept of an employee besides the name: position, unit, division, kind of employment, education, tax status, the professional registration (STR) and the licence (SIP) with the day they end, occupational risk and the role in an emergency. New employees are still added on the page _Pegawai_.

- **Career:** positions, education, raises, training, scientific work, awards and warnings. An entry made by mistake can be taken out with a reason; the row stays in the database.
- **Papers:** scans in PDF, JPEG, PNG or WebP of at most 10 MB, kept in the database like those of patients. The facility lists which kinds everyone should have, and the list of employees shows how many are missing. Files are not checked for viruses.
- **Head counts:** _Rekap_ counts the active employees by unit, division, position, education, tax status and so on.

The list warns 60 days before a registration or a licence ends. Opening a file or a paper is written to the audit log.

## Payroll

1. Fill in what an employee gets every month under _Komponen gaji_ in their file: earnings and deductions, by name.
2. _Penggajian_ makes a payroll for a month in draft, with a payslip for every active employee who has pay items. The name keeps apart two payrolls of one month, such as salaries and a holiday allowance.
3. While it is a draft each payslip can change, and someone can be taken out by removing every line.
4. Paying notes the day, the method and the account. Rosela does not transfer any money.

From then on the payslips are closed, also in the database. A mistake is voided, which reverses the journal, and the month can be made again.

An employee whose account is linked to their record sees their own paid payslips on the page for attendance.

### What it does not do

Income tax (PPh 21), BPJS contributions and overtime are not worked out. They are typed in as lines, by whoever knows the rules that hold for the facility.

### The books

| Posting rule       | Side   | What                                                        |
| ------------------ | ------ | ----------------------------------------------------------- |
| `salary.expense`   | debit  | everything earned                                           |
| payment method     | credit | what is paid out                                            |
| `salary.deduction` | credit | what was kept back, until it is handed over by another entry |

The basic chart of accounts has both. A facility that made its chart before this version sets the two rules under _Keuangan_; until then the journal waits in the list of what could not be posted. Salaries paid in cash without naming an account count in the shift of whoever pays them, as medical fees do.

## Permissions

| Permission            | Allows                                              |
| --------------------- | --------------------------------------------------- |
| `hr.personnel.read`   | reading the files                                   |
| `hr.personnel.manage` | changing them                                       |
| `hr.payroll.manage`   | pay items, payrolls and paying them                 |

Roles that plan the roster get the first two, roles that pay medical fees and the role for HR get the third. The read-only database role cannot see any of these tables.
