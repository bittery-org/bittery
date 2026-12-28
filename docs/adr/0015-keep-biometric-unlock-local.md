# Keep biometric unlock local

Biometric unlock remains available as the one local exception to password Quick Unlock's fresh
online SRP ceremony. The operating-system prompt may release the existing Device-bound wrapped
master unlock key, but it does not create or refresh a Server Session; Server work without a usable
Session requires password Quick Unlock or Full Sign-in. Bittery will not persist a new Auth key or
SRP-password equivalent for biometric login because the Auth key and master unlock key are separate,
the former cannot be reconstructed from the latter, and adding a durable login secret would change
the crypto and storage specification this evolutionary pivot keeps fixed.

## Amended on 2026-12-28: only the prompt releases the key

The Device key that opens the wrapped master unlock key is stored only as a key of the system has sealed it, and the system uses that key
only after its own prompt. On Desktop the prompt was a yes or no before, and both keys lay side by side.

- **Every host binds the key.** `BiometricPort` has `seal` and `open`, and no answer without a key. A system that cannot bind one gets no
  biometric unlock: a Mac without a Secure Enclave, Windows without Windows Hello, and Linux.
- **macOS** makes a P-256 key in the Secure Enclave for each Account, with `biometryCurrentSet`, and seals with the same ECIES as iOS. The
  key is not in the Keychain, because that takes an app with a certificate of Apple. The Enclave hands it out wrapped, and it lies among the
  sealed secrets.
- **Windows Hello only signs.** Its signature over a labelled challenge with the Account and a random salt becomes the seed of an X25519
  key pair, and HPKE (RFC 9180) seals for the public half. So a password that was just typed is sealed again without a prompt. The key is
  accepted only if the signature is a valid one after PKCS#1 v1.5, because a message has exactly one of those. Turning it on asks twice,
  for the new key and for its first signature.
- **Approving a browser** opens the same key, so a yes of the system alone proves nobody there either.
- **Every Account has a prompt of its own,** also when several are unlocked together.
- **Windows does not say** when somebody adds a finger or a face, and takes the PIN as well. Only a Windows Hello that was set up anew ends
  the key there.

## Amended: the master password opens an Account without a connection

Amended on 2026-12-28: when that is, and what a refusal ends.

Quick unlock still asks the Server first. Only if the Server says nothing about the password does Core derive the keys from the
master password, the stored Secret Key and the pinned KDF profile, and try them on the encrypted
private key that is stored with the last Session. If that opens, the Account opens in the same way as
with biometrics: with the last known Travel policy and without a new Session. An export asks for the
master password and checks it in the same way, whether there is a connection or not.

- **The Server says nothing about the password** when nobody answers, when it wants the secret part of
  its address (ADR 0018), when it does not go by this address (ADR 0021), when its TLS key is not the
  paired one, and when it has not answered after ten seconds.
- **A refusal is final.** Whatever the Server says about the person, their password or too many
  tries is never answered with the local way. After a refused password Core still asks whether the
  Account was deleted. If nobody answers that, the password stays refused.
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
