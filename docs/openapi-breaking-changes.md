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
