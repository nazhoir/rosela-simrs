# Attendance by card and by attendance machine

Beside clocking in through their own account, staff can clock in with a card at a station, or at an attendance
machine (fingerprint, face, card or PIN). Page _Alat presensi_ (`/clock-devices`), permission `hr.clock.manage`.

## What is kept, and what is not

- A scan is a number or a card, a time and the place. Nothing else.
- **Fingerprints, faces and photos are never stored.** They stay in the machine, which recognises people by
  itself. Machines that send them anyway get an answer and the data is thrown away as it comes in, unread and not
  in any log. There is no function to copy them from one machine to another either; enrol people on each machine.
- Codes on cards are random and say nothing about the person. Reporting tools cannot read them.

## How scans become attendance

- Every scan is kept. The attendance of a day is worked out from all scans of that day: in at the first, out at
  the last. So it does not matter when they arrive, or that a machine sends them twice.
- A scan goes to the rostered shift whose start or end is nearest, from 4 hours before the start until 10 hours
  after the end. Night shifts count for the day they began.
- On a day with a shift that is nowhere near, a scan counts for nothing and is listed under _Hanya yang belum
  terhitung_, for HR to look at.
- Without a roster the calendar day counts. Someone who came after 14:00 and leaves within 16 hours is still on
  the day before.
- Scans within 5 minutes of the clock-in are the same one again.
- Times that HR corrected stay as they are. Times from the web or the phone are only widened.
- A forgotten clock-out no longer stops the next day. After 24 hours it is for HR to correct.

## Cards and the station

1. Under _Kartu dan nomor pegawai_, make a card for each employee and print it (CODE128, size of a bank card).
2. Under _Perangkat_, add a device of the kind _Presensi kartu pegawai_ and type its code on the kiosk app.
3. A USB barcode scanner on that computer needs no setup.

A new card ends the old one at once. A barcode can be photographed, so put the station where someone sees it. Use
a machine that recognises people where that is not enough.

## Machines that send by themselves

Many machines have a menu called _ADMS_, _Cloud server_ or _Push_. They call these addresses over plain HTTP:

| Address                                        | What Rosela does                                         |
| ---------------------------------------------- | -------------------------------------------------------- |
| `GET /iclock/cdata`                            | Gives settings: attendance records only, the time zone   |
| `POST /iclock/cdata?table=ATTLOG`              | Keeps the records and answers how many lines it got      |
| `POST /iclock/cdata` with any other table      | Answers and throws the data away                         |
| `GET /iclock/getrequest`, `POST …/devicecmd`   | Answers. Rosela never sends a command                    |

Steps:

1. Register the machine with its serial number. Nothing is accepted from a machine that is not registered.
2. Let the machine reach the API. The Caddyfile does not pass `/iclock` on, so this is a choice. Add a site on a
   port that only the internal network reaches, and publish that port when Caddy runs in Docker:

   ```caddyfile
   http://:8085 {
   	handle /iclock/* {
   		reverse_proxy {$ROSELA_API:api:8080}
   	}
   	respond 404
   }
   ```

3. In the machine, set the address of the server and that port.
4. Give each employee the number they have in the machine. Scans under a number nobody has are kept and count as
   soon as it has an owner.

**How far to trust it.** In this format a machine says who it is with its serial number alone, and nothing is
encrypted. Anyone on that network who knows the number could send false records. Give the address or network the
machine sends from, keep the port off the internet, and put the machines on a network of their own.

## Machines that do not

Copy the attendance log to a USB stick (usually `attlog.dat`) and use _Baca file_. A text file with a number, a day
(`2027-01-31`) and a time on each line works as well, separated by tabs, spaces, commas or semicolons.

## Not tried

The exchange was written from public descriptions of the format and tested with made-up requests. No machine was
at hand. Before relying on it, try one: does it connect, does a scan show within a minute, is the time right, does
a scan made while the network was down arrive later. Machines that only answer on port 4370 to the maker's own
software cannot be connected; use the file.
