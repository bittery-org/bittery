# KDF deployment policy

Bittery supports one persisted password-derivation profile before launch:
PBKDF2-SHA256 with schema version 1 and 600,000 iterations.

Clients accept canonical server profiles from 600,000 through 1,200,000
iterations so a controlled future increase can be processed without accepting
unbounded work factors. Verifier-producing server operations still require the
exact current 600,000-iteration profile.

Known and unknown login responses deliberately expose the same current profile.
Introducing another stored profile requires deterministic decoy profiles or a
different enumeration-resistant negotiation design before deployment.
