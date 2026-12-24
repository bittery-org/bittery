# 142 — Say who is in a Vault and who changed an Item

Status: ready-for-agent
Blocked by: 124 (steps 10 and 11)
Server: done. Each Vault in `bootstrapSync` carries `members` (User, name, email address, role) in the order they joined.
A Sync event of the Vault says that they changed, also for a new name or email address; Core has to keep them.
Core: done. Each Vault in the `Items` observation has `members` (name, email address, role, `isYou`), and each Item
`changedBy`: you, a member by name, or a former member.

Before somebody saves a password, they want to know who will see it: "Für dich, Jonas und 3 weitere". The prototypes say
it at every Vault, in every list to choose from, on the Team page and in the Extension, also without a connection. Today
Core knows the members of a Vault only after asking the Server for that one Vault.

- **The Server** sends the members with each Vault when it sends the Vault: User, name, email address and role. Every
  Member may already read them. It tells every Member of the Vault when somebody comes, goes, gets another role or
  another name.
- **Core** keeps them in the row of the Vault, so they go when the Vault goes, also in Travel mode. The Vault in the
  `Items` observation carries them.
- **An Item** names who changed its content last, and when. The Server stores that already; Core passes the User on, and
  the name comes from the members. Somebody who left is "a former Member".
- "Changed" means the content. Starring an Item is not a change; [145](145-what-i-use.md) takes
  the star out of the Item.

The Server learns nothing new. The Team page counts the Vaults that both people are in; Bittery does not say that this
is everything somebody sees.

**Not part of it:** who looked at an Item. Nobody records that, and it would tell the Server how people work.

## Done when

A Core test adds and removes a Member and sees the names of the Vault change without a new sign-in. A browser test goes
offline and still reads who can see an Item before saving it, with 60 Vaults.
