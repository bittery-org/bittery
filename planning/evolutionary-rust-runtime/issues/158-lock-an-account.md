# 158 — Lock the Account of somebody who left

Status: ready-for-agent
Blocked by: 143, 147

Whoever is removed from a Team loses its Vaults and every Session, and keeps an Account on the Server with their own
Vaults. They can sign in again. For a company that is one door too many.

- **Removing somebody asks one more thing:** "Also lock the Account on this Server". It is off, and one sentence says what
  it means: this person can no longer sign in, not even to their own private entries, and nothing is deleted.
- **A locked Account** has no Sessions and gets none. The Server says why only after the password was proved, so nobody
  learns from outside who is locked. Recovery and share links of this person end as well. Devices clear themselves with
  [147](147-what-a-device-gives-up.md), like those of somebody who was removed.
- **Unlocking:** the page of the Team lists locked Accounts at the end, with the date and who did it. One click unlocks. It
  brings back the Account and its own Vaults, not the Team.
- **Who may do it:** the owner and admins, under the same rules as removing. Only for an Account that was made with an
  Invitation of this Team, which the Server remembers from now on. Nobody can lock an Account that was there before.
- Both steps are in the activity log of the Team.

The Server learns nothing new, and Core only gets one more reason for a refused sign-in.

## Done when

A browser test removes and locks somebody, who then cannot sign in and reads why, and can again after unlocking, with their
own Items. A Server test refuses to lock the owner, oneself, somebody of another Team and an Account that Team did not make.
