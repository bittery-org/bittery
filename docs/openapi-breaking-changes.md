# Approved OpenAPI breaking changes

These changes belong to the coordinated staged Vault-key-rotation cutover. The product clients,
server and generated contract ship together, so the superseded rotation protocol is not retained.
Each line below is intentionally scoped to one oasdiff error; unrelated breaking changes remain
blocked by CI.

- Auth operation IDs changed from their implicit snake_case Rust handler names to explicit camelCase names; HTTP paths, methods, payloads, and security requirements are unchanged

- POST /api/v1/items/{itemId}/attachment-uploads removed the required property `publicUrl` from the response with the `200` status
- POST /api/v1/items/{itemId}/attachments added the new required request property `attachmentId`
- POST /api/v1/items/{itemId}/attachments added the new required request property `attachmentKeyAlgorithm`
- POST /api/v1/items/{itemId}/attachments added the new required request property `attachmentKeyIv`
- POST /api/v1/items/{itemId}/attachments added the new required request property `encryptedAttachmentKey`
- POST /api/v1/items/{itemId}/attachments added the new required request property `envelopeVersion`
- POST /api/v1/teams/{teamId}/leave api path removed without deprecation
- GET /api/v1/teams/{teamId}/leave-rotation-data api path removed without deprecation
- DELETE /api/v1/teams/{teamId}/members/{userId} api path removed without deprecation
- GET /api/v1/teams/{teamId}/members/{userId}/removal-rotation-data api path removed without deprecation
- DELETE /api/v1/vaults/{vaultId}/members/{userId} api removed without deprecation
- GET /api/v1/vaults/{vaultId}/members/{userId}/removal-rotation-data api path removed without deprecation

## Rust Client Core

Routes and fields that are gone since Clients read through Sync and write through Operations. The
Clients ship with the Server, so the old contract is not kept.

- GET /api/v1/items api path removed without deprecation
- GET /api/v1/items/trashed api path removed without deprecation
- DELETE /api/v1/items/{itemId} removed the required property `success` from the response with the `200` status
- PATCH /api/v1/items/{itemId} removed the required property `success` from the response with the `200` status
- PATCH /api/v1/items/{itemId} removed the required property `version` from the response with the `200` status
- PATCH /api/v1/items/{itemId}/favorite removed the required property `success` from the response with the `200` status
- POST /api/v1/items/{itemId}/moves removed the required property `success` from the response with the `200` status
- POST /api/v1/items/{itemId}/moves removed the required property `version` from the response with the `200` status
- DELETE /api/v1/items/{itemId}/permanent removed the required property `success` from the response with the `200` status
- POST /api/v1/items/{itemId}/restore removed the required property `success` from the response with the `200` status
- POST /api/v1/items/{itemId}/share-links removed the success response with the status `201`
- PATCH /api/v1/teams/{teamId} removed the request property `imageKey`
- POST /api/v1/teams/{teamId}/image-uploads api path removed without deprecation
- POST /api/v1/teams/{teamId}/leave-rotation-plans api path removed without deprecation
- POST /api/v1/teams/{teamId}/leave-rotation-plans/finalize api path removed without deprecation
- POST /api/v1/teams/{teamId}/members/{userId}/removal-rotation-plans api path removed without deprecation
- POST /api/v1/teams/{teamId}/members/{userId}/removal-rotation-plans/finalize api path removed without deprecation
- DELETE /api/v1/users/me removed the required property `success` from the response with the `200` status
- DELETE /api/v1/vault-key-rotation-plans/{planId} api path removed without deprecation
- GET /api/v1/vault-stats api path removed without deprecation
- PATCH /api/v1/vaults/{vaultId} removed the request property `imageKey`
- PUT /api/v1/vaults/{vaultId} removed the request property `imageKey`
- PUT /api/v1/vaults/{vaultId} removed the required property `vaultId` from the response with the `200` status
- POST /api/v1/vaults/{vaultId}/image-uploads api path removed without deprecation
- POST /api/v1/vaults/{vaultId}/item-imports removed the required property `importedCount` from the response with the `200` status
- POST /api/v1/vaults/{vaultId}/item-imports removed the required property `itemIds` from the response with the `200` status
- POST /api/v1/vaults/{vaultId}/item-imports removed the required property `success` from the response with the `200` status
- GET /api/v1/vaults/{vaultId}/items/trashed api path removed without deprecation
- PUT /api/v1/vaults/{vaultId}/items/{itemId} removed the required property `id` from the response with the `200` status
- PUT /api/v1/vaults/{vaultId}/items/{itemId} removed the required property `itemId` from the response with the `200` status
- POST /api/v1/vaults/{vaultId}/members/{userId}/removal-rotation-plans api path removed without deprecation
- POST /api/v1/vaults/{vaultId}/members/{userId}/removal-rotation-plans/finalize api path removed without deprecation
- POST /api/v1/vaults/{vaultId}/type-conversions removed the request property `personalEncryptedVaultKey`
- POST /api/v1/vaults/{vaultId}/type-conversions removed the required property `newType` from the response with the `200` status
- POST /api/v1/vaults/{vaultId}/type-conversions removed the required property `previousType` from the response with the `200` status
- POST /api/v1/vaults/{vaultId}/type-conversions removed the required property `vaultId` from the response with the `200` status

## Work that is sent once, under the current Vault key

Every write names its Operation and the key it is sealed under, and answers with the outcome of the
Operation.

- PATCH /api/v1/attachments/{attachmentId} added the new required request property `vaultId`
- PATCH /api/v1/attachments/{attachmentId} added the new required request property `vaultKeyVersion`
- POST /api/v1/auth/recovery-sessions/reset-password added the new required request property `encryptedVaultKeys/items/vaultKeyVersion`
- DELETE /api/v1/items/{itemId} the `header` request parameter `Idempotency-Key` became not nullable
- DELETE /api/v1/items/{itemId} the `header` request parameter `Idempotency-Key` became required
- DELETE /api/v1/items/{itemId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- DELETE /api/v1/items/{itemId} the response's body `type` changed from `object` to `any` for status `200`
- PATCH /api/v1/items/{itemId} added the new required request property `vaultId`
- PATCH /api/v1/items/{itemId} added the new required request property `vaultKeyVersion`
- PATCH /api/v1/items/{itemId} the `header` request parameter `Idempotency-Key` became not nullable
- PATCH /api/v1/items/{itemId} the `header` request parameter `Idempotency-Key` became required
- PATCH /api/v1/items/{itemId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- PATCH /api/v1/items/{itemId} the response's body `type` changed from `object` to `any` for status `200`
- POST /api/v1/items/{itemId}/attachment-uploads added the new required request property `vaultId`
- POST /api/v1/items/{itemId}/attachment-uploads added the new required request property `vaultKeyVersion`
- POST /api/v1/items/{itemId}/attachments added the new required request property `vaultId`
- POST /api/v1/items/{itemId}/attachments added the new required request property `vaultKeyVersion`
- PATCH /api/v1/items/{itemId}/favorite the `header` request parameter `Idempotency-Key` became not nullable
- PATCH /api/v1/items/{itemId}/favorite the `header` request parameter `Idempotency-Key` became required
- PATCH /api/v1/items/{itemId}/favorite added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- PATCH /api/v1/items/{itemId}/favorite the response's body `type` changed from `object` to `any` for status `200`
- POST /api/v1/items/{itemId}/moves added the new required request property `attachments`
- POST /api/v1/items/{itemId}/moves added the new required request property `targetVaultKeyVersion`
- POST /api/v1/items/{itemId}/moves the `header` request parameter `Idempotency-Key` became not nullable
- POST /api/v1/items/{itemId}/moves the `header` request parameter `Idempotency-Key` became required
- POST /api/v1/items/{itemId}/moves added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/items/{itemId}/moves the response's body `type` changed from `object` to `any` for status `200`
- DELETE /api/v1/items/{itemId}/permanent the `header` request parameter `Idempotency-Key` became not nullable
- DELETE /api/v1/items/{itemId}/permanent the `header` request parameter `Idempotency-Key` became required
- DELETE /api/v1/items/{itemId}/permanent added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- DELETE /api/v1/items/{itemId}/permanent the response's body `type` changed from `object` to `any` for status `200`
- POST /api/v1/items/{itemId}/restore the `header` request parameter `Idempotency-Key` became not nullable
- POST /api/v1/items/{itemId}/restore the `header` request parameter `Idempotency-Key` became required
- POST /api/v1/items/{itemId}/restore added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/items/{itemId}/restore the response's body `type` changed from `object` to `any` for status `200`
- POST /api/v1/items/{itemId}/share-links added the new required request property `tokenHash`
- POST /api/v1/items/{itemId}/share-links the `header` request parameter `Idempotency-Key` became not nullable
- POST /api/v1/items/{itemId}/share-links the `header` request parameter `Idempotency-Key` became required
- GET /api/v1/sync/bootstrap added the new required `query` request parameter `phase`
- GET /api/v1/sync/bootstrap the response body was restructured into a oneOf, so a field that was previously guaranteed may no longer be present
- POST /api/v1/teams/{teamId}/invitations added the new required request property `pendingVaultKeys/items/vaultKeyVersion`
- DELETE /api/v1/users/me added the new required `header` request parameter `Idempotency-Key`
- POST /api/v1/users/me/email-changes added the new required request property `encryptedVaultKeys/items/vaultKeyVersion`
- POST /api/v1/users/me/password-changes added the new required request property `encryptedVaultKeys/items/vaultKeyVersion`
- POST /api/v1/users/me/secret-key-rotations added the new required request property `encryptedVaultKeys/items/vaultKeyVersion`
- PUT /api/v1/vault-key-rotation-plans/{planId}/staged/{kind} the `outputs` request property's maxItems was set to `100`
- PUT /api/v1/vaults/{vaultId} added the new required `header` request parameter `Idempotency-Key`
- PUT /api/v1/vaults/{vaultId} the request property `icon` became not nullable
- PUT /api/v1/vaults/{vaultId} the request property `icon` became required
- PUT /api/v1/vaults/{vaultId} the `icon` request property's maxLength was set to `128`
- PUT /api/v1/vaults/{vaultId} the `icon` request property's minLength was set to `1`
- PUT /api/v1/vaults/{vaultId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- PUT /api/v1/vaults/{vaultId} the response's body `type` changed from `object` to `any` for status `200`
- POST /api/v1/vaults/{vaultId}/item-imports added the new required `header` request parameter `Idempotency-Key`
- POST /api/v1/vaults/{vaultId}/item-imports added the new required request property `vaultKeyVersion`
- POST /api/v1/vaults/{vaultId}/item-imports added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/vaults/{vaultId}/item-imports the response's body `type` changed from `object` to `any` for status `200`
- PUT /api/v1/vaults/{vaultId}/items/{itemId} added the new required request property `vaultKeyVersion`
- PUT /api/v1/vaults/{vaultId}/items/{itemId} the `header` request parameter `Idempotency-Key` became not nullable
- PUT /api/v1/vaults/{vaultId}/items/{itemId} the `header` request parameter `Idempotency-Key` became required
- PUT /api/v1/vaults/{vaultId}/items/{itemId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #8, subschema #9, subschema #10, subschema #11, subschema #12` to the response body `oneOf` list for the response status `200`
- PUT /api/v1/vaults/{vaultId}/items/{itemId} the response's body `type` changed from `object` to `any` for status `200`
- PUT /api/v1/vaults/{vaultId}/members/{userId} added the new required request property `vaultKeyVersion`

## Only self-hosted

A Server has no plans, no billing and no code at signup any more
([ADR 0016](adr/0016-bittery-is-only-self-hosted.md)).

- GET /api/meta removed the required property `registration/billingEnabled` from the response with the `200` status
- GET /api/meta removed the required property `registration/mode` from the response with the `200` status
- GET /api/meta removed the required property `registration/requiresEmailVerification` from the response with the `200` status
- GET /api/v1/auth/registration-status removed the required property `billingEnabled` from the response with the `200` status
- GET /api/v1/auth/registration-status removed the required property `mode` from the response with the `200` status
- GET /api/v1/auth/registration-status removed the required property `requiresEmailVerification` from the response with the `200` status
- POST /api/v1/auth/signup-verifications api path removed without deprecation
- POST /api/v1/auth/signup-verifications/verify api path removed without deprecation
- POST /api/v1/auth/signups removed the request property `organizationName`
- POST /api/v1/auth/signups removed the request property `plan`
- POST /api/v1/auth/signups removed the request property `signupVerificationToken`
- GET /api/v1/billing/attachment-usage api path removed without deprecation
- POST /api/v1/billing/checkout-sessions api path removed without deprecation
- GET /api/v1/billing/entitlements api path removed without deprecation
- POST /api/v1/billing/portal-sessions api path removed without deprecation
- GET /api/v1/billing/status api path removed without deprecation
- GET /api/v1/billing/team-seats/addition-preview api path removed without deprecation
- POST /api/v1/teams api path removed without deprecation
- DELETE /api/v1/teams/{teamId} api removed without deprecation

## Before the first release

A Server is closed ([ADR 0018](adr/0018-the-address-opens-the-server.md)), every person gets a share link of their own, an
invitation never carries keys, Travel mode names the Vaults that stay at home, and a Recovery Key proves itself. Nobody uses the
old contract yet.

- GET /api/meta removed the required property `registration` from the response with the `200` status
- POST /api/v1/auth/recovery-sessions/reset-password added the new required request property `currentRecoveryKeyProof`
- POST /api/v1/auth/recovery-sessions/reset-password added the new required request property `recoveryKeyProof`
- POST /api/v1/auth/signups added the new required request property `recoveryKeyProof`
- GET /api/v1/items/{itemId}/share-links removed the required property `links/items/allowedEmails` from the response with the `200` status
- POST /api/v1/items/{itemId}/share-links removed the request property `allowedEmails`
- POST /api/v1/items/{itemId}/share-links removed the request property `encryptedShareKey`
- POST /api/v1/items/{itemId}/share-links removed the request property `shareKeyIv`
- POST /api/v1/public/share-links/{token}/accesses removed the required property `encryptedShareKey` from the response with the `200` status
- POST /api/v1/public/share-links/{token}/accesses removed the required property `shareKeyIv` from the response with the `200` status
- POST /api/v1/public/share-links/{token}/email-accesses removed the required property `encryptedShareKey` from the response with the `200` status
- POST /api/v1/public/share-links/{token}/email-accesses removed the required property `shareKeyIv` from the response with the `200` status
- GET /api/v1/public/team-invitations/{token} api path removed without deprecation
- POST /api/v1/public/team-invitations/{token}/accept api path removed without deprecation
- POST /api/v1/public/team-invitations/{token}/decline api path removed without deprecation
- POST /api/v1/teams/{teamId}/invitations removed the request property `pendingVaultKeys`
- POST /api/v1/teams/{teamId}/invitations removed the required property `token` from the response with the `200` status
- POST /api/v1/teams/{teamId}/invitations/{invitationId}/resend removed the required property `token` from the response with the `200` status
- GET /api/v1/travel-mode removed the required property `hiddenVaultIds` from the response with the `200` status
- GET /api/v1/travel-mode removed the required property `updatedAt` from the response with the `200` status
- POST /api/v1/travel-mode/disable removed the required property `hiddenVaultIds` from the response with the `200` status
- POST /api/v1/travel-mode/disable removed the required property `updatedAt` from the response with the `200` status
- POST /api/v1/travel-mode/enable added the new required request property `stayingVaultIds`
- POST /api/v1/travel-mode/enable removed the request property `hiddenVaultIds`
- POST /api/v1/travel-mode/enable removed the required property `hiddenVaultIds` from the response with the `200` status
- POST /api/v1/travel-mode/enable removed the required property `updatedAt` from the response with the `200` status
- PUT /api/v1/travel-mode/hidden-vaults api path removed without deprecation
- PUT /api/v1/users/me/recovery-key added the new required request property `recoveryKeyProof`
- PUT /api/v1/vaults/{vaultId} the `name` request property's minLength was set to `1`
- GET /api/v1/vaults/{vaultId}/available-team-members api path removed without deprecation

## A file has 100 MB at most

An upload is proved by its row alone, so the request names nothing that only the signed key needed.

- POST /api/v1/items/{itemId}/attachment-uploads the `fileSize` request property's max was set to `104857600.00`
- POST /api/v1/items/{itemId}/attachment-uploads the `fileSize` request property's min was set to `1.00`
- POST /api/v1/items/{itemId}/attachment-uploads removed the request property `fileName`

## Routes that nobody calls

Every client reads through Sync and writes through Operations.

- GET /api/v1/teams/{teamId}/vaults api path removed without deprecation
- GET /api/v1/vaults api path removed without deprecation
- DELETE /api/v1/vaults/{vaultId} api removed without deprecation
- GET /api/v1/vaults/{vaultId} api removed without deprecation
- PATCH /api/v1/vaults/{vaultId} api removed without deprecation
- GET /api/v1/vaults/{vaultId}/items api path removed without deprecation
- GET /api/v1/vaults/{vaultId}/members api path removed without deprecation

## What no Client reads

- GET /api/v1/sync/changes removed the required property `events/items/id` from the response with the `200` status
- GET /api/v1/sync/changes removed the required property `events/items/userId` from the response with the `200` status
- GET /api/v1/sync/changes removed the required property `events/items/version` from the response with the `200` status
- POST /api/v1/auth/recovery-sessions/reset-password removed the required property `expiresAt` from the response with the `200` status
- POST /api/v1/auth/recovery-sessions/reset-password removed the required property `sessionId` from the response with the `200` status
- POST /api/v1/auth/recovery-sessions/reset-password removed the required property `token` from the response with the `200` status
- POST /api/v1/auth/recovery-sessions/reset-password removed the required property `userId` from the response with the `200` status
- POST /api/v1/auth/recovery-sessions/reset-password the request property `secretKeyHint` became not nullable
- POST /api/v1/auth/recovery-sessions/reset-password the request property `secretKeyHint` became required
- POST /api/v1/auth/signups added the new required request property `vaultName`
- POST /api/v1/auth/signups removed the required property `expiresAt` from the response with the `201` status
- POST /api/v1/auth/signups removed the required property `sessionId` from the response with the `201` status
- POST /api/v1/auth/signups removed the required property `token` from the response with the `201` status
- POST /api/v1/auth/signups removed the required property `userId` from the response with the `201` status
- POST /api/v1/auth/signups removed the required property `user` from the response with the `201` status
- POST /api/v1/auth/signups removed the required property `vaultKeys` from the response with the `201` status
- POST /api/v1/auth/signups the request property `userId` became not nullable
- POST /api/v1/auth/signups the request property `userId` became required
- POST /api/v1/auth/signups the request property `vaultId` became not nullable
- POST /api/v1/auth/signups the request property `vaultId` became required

## Wrapped Vault keys have an exact form

A key is 1,565 characters long, or an envelope of a few hundred ([ADR 0019](adr/0019-vault-keys-for-people-use-x25519-and-ml-kem.md)).

- POST /api/v1/auth/recovery-sessions/reset-password the `encryptedVaultKeys/items/encryptedVaultKey` request property's maxLength was decreased to `2048`
- POST /api/v1/auth/signups the `encryptedVaultKey` request property's maxLength was decreased to `2048`
- POST /api/v1/users/me/email-changes the `encryptedVaultKeys/items/encryptedVaultKey` request property's maxLength was decreased to `2048`
- POST /api/v1/users/me/password-changes the `encryptedVaultKeys/items/encryptedVaultKey` request property's maxLength was decreased to `2048`
- POST /api/v1/users/me/secret-key-rotations the `encryptedVaultKeys/items/encryptedVaultKey` request property's maxLength was decreased to `2048`
- PUT /api/v1/vaults/{vaultId} the `encryptedVaultKey` request property's maxLength was decreased to `2048`
- PUT /api/v1/vaults/{vaultId}/members/{userId} the `encryptedVaultKey` request property's maxLength was decreased to `2048`

## Desktop owns the browser connection

The Extension now uses the approved Account in Desktop ([ADR 0004](adr/0004-reachable-desktop-app-owns-lock-state.md)).
It no longer needs a Session of its own. Desktop and the Extension ship together, so the Server
no longer issues Sessions for the old handoff.

- POST /api/v1/sessions/current/extension api path removed without deprecation

## Argon2id, and a sign-in for one Server

A profile of the derivation names the memory and the lanes, and a sign-in and a signup name the Server that they are for
([ADR 0021](adr/0021-argon2id-and-a-sign-in-for-one-server.md)). Clients of before cannot sign in with an Account of now anyway.

- POST /api/v1/auth/login-attempts added the new required request property `serverName`
- POST /api/v1/auth/recovery-sessions/reset-password added the new required request property `kdfParams/memoryKib`
- POST /api/v1/auth/recovery-sessions/reset-password added the new required request property `kdfParams/parallelism`
- POST /api/v1/auth/signups added the new required request property `kdfParams/memoryKib`
- POST /api/v1/auth/signups added the new required request property `kdfParams/parallelism`
- POST /api/v1/auth/signups added the new required request property `serverName`
- POST /api/v1/users/me/email-changes added the new required request property `kdfParams/memoryKib`
- POST /api/v1/users/me/email-changes added the new required request property `kdfParams/parallelism`
- POST /api/v1/users/me/password-changes added the new required request property `kdfParams/memoryKib`
- POST /api/v1/users/me/password-changes added the new required request property `kdfParams/parallelism`
- POST /api/v1/users/me/secret-key-rotations added the new required request property `kdfParams/memoryKib`
- POST /api/v1/users/me/secret-key-rotations added the new required request property `kdfParams/parallelism`

## A Session alone changes no credentials

Each of these requests proves the master password itself, and the Server no longer asks how old the sign-in of the
Session is ([SECURITY.md](../SECURITY.md#session-management)). Core sends the proof, and it ships with the Server.

- POST /api/v1/users/me/email-change-codes added the new required request property `proof`
- POST /api/v1/users/me/email-changes added the new required request property `proof`
- POST /api/v1/users/me/password-changes added the new required request property `proof`
- POST /api/v1/users/me/secret-key-rotations added the new required request property `proof`
- PUT /api/v1/users/me/recovery-key added the new required request property `proof`

## A Vault and a person have limits

An Operation can be refused with `limit_reached`. Each Client is generated from the contract of its own Server.

- DELETE /api/v1/items/{itemId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- PATCH /api/v1/items/{itemId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- PATCH /api/v1/items/{itemId}/favorite added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/items/{itemId}/moves added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- DELETE /api/v1/items/{itemId}/permanent added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/items/{itemId}/restore added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/items/{itemId}/share-links added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- GET /api/v1/operations/{operationId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- PUT /api/v1/vaults/{vaultId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/vaults/{vaultId}/deletions added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/vaults/{vaultId}/item-imports added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- PUT /api/v1/vaults/{vaultId}/items/{itemId} added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
- POST /api/v1/vaults/{vaultId}/metadata-updates added `subschema #1, subschema #2, subschema #3, subschema #4, subschema #5, subschema #6, subschema #7, subschema #9, subschema #12` to the response body `oneOf` list for the response status `200`
