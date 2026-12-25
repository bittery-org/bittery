-- The SHA-256 of a value that only the Recovery Key gives. A recovery has to bring that value.
ALTER TABLE "user" ADD COLUMN recovery_key_proof_hash TEXT;
