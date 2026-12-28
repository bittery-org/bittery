# Keep biometric unlock local

Biometric unlock remains available as the one local exception to password Quick Unlock's fresh
online SRP ceremony. The operating-system prompt may release the existing Device-bound wrapped
master unlock key, but it does not create or refresh a Server Session; Server work without a usable
Session requires password Quick Unlock or Full Sign-in. Bittery will not persist a new Auth key or
SRP-password equivalent for biometric login because the Auth key and master unlock key are separate,
the former cannot be reconstructed from the latter, and adding a durable login secret would change
the crypto and storage specification this evolutionary pivot keeps fixed.

## Amended: the master password opens an Account without a connection

Quick unlock still asks the Server first. Only if nobody answers does Core derive the keys from the
master password, the stored Secret Key and the pinned KDF profile, and try them on the encrypted
private key that is stored with the last Session. If that opens, the Account opens in the same way as
with biometrics: with the last known Travel policy and without a new Session. An export asks for the
master password and checks it in the same way, whether there is a connection or not.

- **A refusal is final.** Whatever the Server says about the person, their password or too many
  tries is never answered with the local way.
- **Nothing new is stored.** Somebody with a copy of the Device could already try passwords on this
  private key, and still needs the Secret Key that lies beside it.
- **The old password** still opens the old state on a Device that stays offline after the master
  password was changed elsewhere. That is the price of opening without a connection.
- **Five wrong tries** bring a pause of 30 seconds. It slows down somebody at the keyboard and is no
  protection against a copy of the Device.

## Amended 2026-12-28: the clock cannot be set back

The periodic master password and the end of the Session go by the clock of the Device. So Core stores the
latest time that it has seen there. While the clock is more than five minutes behind it, biometrics open
nothing and the master password is needed. Whoever types it has shown that they may correct the clock, and
the time of that moment counts from then on. A Device whose app nobody has started since does not know that
time has passed.
