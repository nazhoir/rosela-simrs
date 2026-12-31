# Equipment and maintenance

The register of equipment, instrument sets, furniture, vehicles and buildings, and the work done on
them.

- Every piece has the number of its label, what is known about it, its state (`good`,
  `minor_damage`, `broken`) and its status (`in_use`, `stored`, `lent`, `retired`).
- Place and status only change by a movement: `move`, `lend`, `return`, `retire`. Movements are
  never changed, so the history is complete. Moved without a unit, a piece is in store.
- Work is `repair`, `maintenance`, `calibration` or `sterilization`, numbered PK-YYYY-NNNNNN. It is
  about a registered piece or, for a leaking roof, about what the request names. Finished work says
  who did it, what it cost and the result, and can change the state of the piece.
- Finished maintenance and calibration set the next date from the months of the piece. Finished
  sterilization of an instrument set (CSSD) sets the day until which it is sterile.

Buying equipment goes through [supplies and purchasing](supplies.md) (`asset`); each piece is then
registered here with its own number.

## Permissions

Everyone may ask for work (`asset.work.request`) and follows their own requests. `asset.asset.read`
reads the register and all work, `asset.asset.manage` registers and moves, `asset.work.manage` does
the work. The role `technician` does the work, `logistics_officer` keeps the register.
