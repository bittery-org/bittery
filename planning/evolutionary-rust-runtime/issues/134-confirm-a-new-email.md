# 134 — Confirm a new email address

Status: ready-for-agent
Blocked by: 115

Signup confirms the email address with a code. Changing it does not, so after a typing error the code for
Account recovery goes to somebody else or to nobody.

- The new address gets a code, and the change needs it. The old address gets a short notice.
- The answer does not say whether another Account uses the address.
- A self-hosted Server without mail keeps the change without a code, as at signup.

## Done when

A browser test changes the address with a right and a wrong code, and recovery works with the new one.
