# 160 — Administrators see sign-ins, also the failed ones

Status: ready-for-agent
Blocked by: 143
Done, with the page. The actions are `sign_in`, `sign_in_failed`, `recovery_code_accepted`, `recovery_code_failed`,
`recovery_verification_locked` and `password_reset_via_recovery`, all in the group `auth`. `metadataJson` of a failed one
has `tries`. Tries from one address with less than an hour between them are one line. Quick unlock is a sign-in for the
Server, so a device that is still signed in writes nothing when it unlocks; a wrong password there does count. Of an
event older than a year only `account_deleted` stays, because the ID of a deleted User may not be used again. The other
events have no address and no browser yet: the Server never wrote them down.

Whoever runs a Team looks into the activity first for one thing: did somebody try to get in? Today the Server writes down
no sign-in at all, and calls a refused change a success.

- **Every sign-in** of a Member is an event: succeeded or failed, with address and browser like the others. Recovery with
  a code counts too. Unlocking a device is none, because the Server does not see it.
- **Many tries are one line.** Failed tries for one Account from one address within an hour raise a number and the time of
  the last one, instead of adding rows. So nobody can fill the log or the database from outside.
- **Unknown email addresses** belong to no Team and appear nowhere in the app. They go to the log of the Server, without
  the address that was typed.
- **It must not tell strangers anything.** Today a sign-in with an unknown address looks like one with a wrong password, in
  its answer and in its time. Write the event so that this stays true.
- **Refused is refused:** the events ending in `_rejected` and a blocked recovery have the result "failed", so the filter
  finds them.
- **`teamMemberAccess`** says for each open link for whom it is, like the list of a person's own links.
- **An end:** events go after a year, with the job that cleans up already. Today they stay for ever.

The Server learns nothing new, it only keeps what it sees.

The page is there and leaves this out until then: the filter "Konto und Geräte" becomes "Anmeldungen", and the sentence
under "Fehlgeschlagen" goes.

## Done when

A Server test signs in once and fails thirty times from one address: the administrator reads two lines, one with the number
30. Another test shows that an unknown address and a wrong password cannot be told apart by the answer or by what is
written before it. A Member who is no administrator reads none of it.
