# 147 — A device gives up what it should no longer have

Status: ready-for-agent
Blocked by: none
Core and Server: done. An Account that this Device gave up has `useRuntimeSession().waitingReason`: `deviceSignedOut` or
`removedFromTeam`. `unsentChanges` is the number for the question before a Sign out. `enableTravelMode` takes
`stayingVaultIds`, and `useRuntimeTravelMode()` says `isOn` and nothing else. New credentials answer `TRAVEL_MODE_ON` until
the journey is over. Missing are the pages for the two sentences and for that question. A browser that was closed has no
Session any more, so it cannot be told that it was signed out.

"Bittery deletes everything there as soon as it is online" stands at a lost device, and "only these Vaults stay" at
Travel mode. Both have to be true in every client.

**A device that was signed out**

- The Server remembers for an ended Session why it ended, until the Session would have expired. It answers a request with
  this Session with the reason: signed out by its owner, or removed from the Team.
- Core then does a Sign out on this device: keys, cached Items, quick unlock and biometric unlock go, the Account stays
  in the list. It works while locked, because the answer needs no key. Unsent changes are lost, and the question before
  signing a device out says so.
- Whoever signs out here hears before how many changes have not been sent yet, because they are lost as well. Today
  nothing says so.
- Every other end, such as an expired Session or a new master password, keeps the data and asks for the password as
  today. Only the Server of this Account can cause it, and only for this Account.

**Travel mode**

- The policy names the Vaults that **stay**, not those that go. So a Vault that somebody shares with me during the
  journey does not appear, and more than a hundred can go.
- While it is on, the Server leaves the others out of everything it sends, so a new sign-in does not bring them either.
- Different from the prototype, the app shows no banner and no names or number of hidden Vaults, because the person at
  the border reads along. Only the setting itself says that Travel mode is on. Turning it off needs the master
  password, as today.

The Server learns nothing new. What it cannot do: a device that never comes online again keeps its encrypted copy. The
page says that, and what to do if the device was unlocked when it went missing.

## Done when

A test with two devices signs one out while it is locked and offline; it comes back and its database has no Item left. An
expired Session keeps everything. A new sign-in during a journey gets no hidden Vault, not even its name.
