# 149 — The name, the Emergency Kit and what is set

Status: ready-for-agent
Blocked by: 124 (steps 10 and 11)
Server: done. Core calls `changeName` (`PATCH /users/me`) and, after a right answer, `recordKitCheck`
(`PUT /users/me/kit-check`). `me` answers `passwordChangedAt`, `recoveryKeyCreatedAt` and `kitCheckedAt`.
Core: done. `changeName`, `checkEmergencyKit`, the dates in `readCurrentUser`, `prepareEmergencyKit` for a new sheet, and
`writeEmergencyKit` and `readEmergencyKit` for its text, both without an Account. The web server allows its own page the
camera.

Small things around the Account that the settings and the sign-in of the prototype need.

- **Name:** a person can change their own name. It has 1 to 100 characters without control characters. Others see it
  with the next Sync.
- **Dates:** the Server stores when the master password was changed and when the Recovery Key was made, and says so to
  its owner only.
- **"Do you really have it?"** The person types the last five characters of the Secret Key, and Core compares them. A
  right answer stores a date at the Account, and a new key removes it. So every device says "missing", "made in March" or
  "checked today". Bittery cannot see whether somebody printed the file, so it does not claim that.
- **A new kit** makes a new Recovery Key and shows the same Secret Key. Other devices stay signed in. The page says that
  the old Recovery Key no longer works, not that the old sheet is worthless. A new Secret Key stays a choice of its own.
- **The kit can be read back.** The sheet gets a QR code with the address of the Server, the email address and both keys;
  the PDF carries the same text in its metadata. Sign-in and recovery take it from the camera, from the file, or typed.
  Core writes and reads this text, so that the native apps use the same one. Nothing is uploaded, and only the key that
  was asked for is used. The web server has to allow its own page the camera.

The Server learns two dates and that somebody has checked their kit. The code tells nobody more than the printed keys do.

**Left out:** the place of a device, such as "Göttingen". It would need a database of addresses and is often wrong. The
list shows browser, system and time. The first sign-up has no code by email, because a new Server cannot send mail yet.

## Done when

A browser test makes a kit, checks it, signs in on a second device with the PDF, and recovers with it. A Server test
shows that nobody can change another person's name.
