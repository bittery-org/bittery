# 146 — Open Bittery without a connection

Status: ready-for-agent
Blocked by: none
Core: done. `quickUnlock` opens without a connection by itself. `useRuntimeSession().offline` is set while the Server does not
answer, with `completeAt` for the sentence, or `null` if this Device never had everything. A pause answers `RATE_LIMITED`
with the seconds, with and without a connection. `exportVaults` takes the master password, and both export pages ask for it.
`quickUnlockAccounts` sends a password only to the Server of an Account that it fits on this Device. The sentence itself is
missing on the pages.

In the train the password for the hotel is on the device, but the master password does not open it: Quick unlock always
signs in at the Server. The prototype opens and says "Offline. You see the state of 10:12".

- **Quick unlock** asks the Server first, as today. Only when there is no connection does Core derive the keys from the
  master password, the stored Secret Key and the pinned KDF profile and try them on the stored private key that
  Biometric unlock uses too. If that opens, it goes on in the same way: with the last known Travel policy and without a
  new Session. A device without a stored private key needs the Server.
- A refusal by the Server is never answered with the local way. The first request that needs a Session asks for the
  master password again if the old one has ended.
- This is a second local unlock, so **ADR 0015 and "Quick unlock" in `CONTEXT.md` are amended first.** No key, format or
  stored value is new. Somebody with a copy of the device can already try passwords on this private key, and still needs
  the Secret Key that lies beside it.
- **How fresh:** Core says when it was last complete and whether the Server can be reached. Every client shows the same
  sentence.
- **A pause:** when the Server limits the tries, Core passes on how many seconds are left. Without a connection there is
  a pause of 30 seconds after five wrong tries. It is a brake for somebody at the keyboard, nothing more.
- **Export asks for the master password.** Core checks it in the same local way before it hands out an export, not the
  page.

**Limits:** after a change of the master password elsewhere, the old one still opens the old state on a device that stays
offline. In a browser this helps only a tab that is already open, because the page itself comes from the Server.

## Done when

Core tests unlock without a connection, refuse a wrong password, refuse when the Server refused, and keep a hidden Vault
hidden. An export without the right password hands out nothing.
