# 134 — Confirm a new email address

Status: ready-for-agent
Blocked by: none

Nothing confirms a new email address, so after a typing error the code for Account recovery goes to somebody
else or to nobody. (Signup does not confirm one either: the first person types it, and everybody else gets the
address of the Invitation.)

- The new address gets a code, and the change needs it. The old address gets a short notice.
- The answer does not say whether another Account uses the address.
- A Server without mail keeps the change without a code.

## Done when

A browser test changes the address with a right and a wrong code, and recovery works with the new one.
