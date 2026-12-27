import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { readFileSync } from "node:fs";
import test from "node:test";
import { promisify } from "node:util";
import Ajv2020 from "ajv/dist/2020.js";
import { kotlinProtocol } from "./kotlin-protocol.mjs";
import { withAnswers, withoutMobile } from "./mobile-protocol.mjs";
import { swiftProtocol } from "./swift-protocol.mjs";

const run = promisify(execFile);

const schema = JSON.parse(
	readFileSync(
		new URL(
			"../generated/runtime-protocol/contract.schema.json",
			import.meta.url,
		),
		"utf8",
	),
);
const ajv = new Ajv2020({ strict: true });
ajv.addSchema(schema);
const validatorOf = (definition) =>
	ajv.compile({ $ref: `${schema.$id}#/$defs/${definition}` });
const validateObservationRequest = validatorOf("ObservationRequest");
const validateRuntimeOutcome = validatorOf("RuntimeOutcome");
const validateRuntimeProjection = validatorOf("RuntimeProjection");
const validateRuntimeRequest = validatorOf("RuntimeRequest");

test("native messaging accepts only scoped browser actions and no key or Session handoff", () => {
	const validate = validatorOf("ToDesktopApp");
	const page = {
		tabId: 4,
		frameId: 0,
		documentId: "doc",
		origin: "https://bank.example",
	};
	const action = {
		type: "fillFields",
		shownOrigin: page.origin,
		confirmedFor: null,
		place: null,
		guard: { itemId: "login", vaultId: "private", contentId: "current" },
		wanted: ["password"],
	};
	const request = {
		type: "act",
		id: "request",
		accountId: "account",
		epoch: "connection",
		page,
		action,
	};
	assert.ok(validate(request));
	for (const invalid of [
		{ ...request, epoch: undefined },
		{ ...request, page: { ...page, documentId: undefined } },
		{ ...request, page: { ...page, tabId: -1 } },
		{ ...request, action: { ...action, isForeign: true } },
		{ ...request, action: { type: "exportVaults" } },
		{ ...request, action: { type: "http", url: page.origin } },
		{ type: "requestAccounts" },
		{ type: "requestUnlockKey" },
	])
		assert.equal(validate(invalid), false);
});

test("generated Operations projections accept only the closed resolutions", () => {
	const projection = (resolution) => ({
		type: "operations",
		value: {
			accountId: "account",
			replicaRevision: "1",
			operations: [
				{
					operationId: "original-create",
					kind: "createItem",
					attemptCount: "5",
					nextAttemptAtMs: null,
					resolution,
					importedCount: null,
					rejectionCode: null,
				},
			],
		},
	});
	for (const resolution of ["pending", "applied", "rejected"]) {
		assert.equal(
			validateRuntimeProjection(projection(resolution)),
			true,
			resolution,
		);
	}
	assert.equal(validateRuntimeProjection(projection("failed")), false);
});

test("a Travel mode projection says that it is on, and nothing about what is hidden", () => {
	const projection = (more) => ({
		type: "travelMode",
		value: { accountId: "account", revision: "0", isOn: true, ...more },
	});
	assert.equal(validateRuntimeProjection(projection()), true);
	assert.equal(
		validateRuntimeProjection(projection({ hiddenVaultIds: ["vault"] })),
		false,
	);
});

test("generated Runtime protocol artifacts match the Rust contract", async () => {
	await run(
		"node",
		["./scripts/generate-runtime-protocol-contract.mjs", "--check"],
		{ cwd: new URL("..", import.meta.url) },
	);
});

test("generated validators keep the Runtime request surface closed", () => {
	assert.equal(
		validateRuntimeRequest({
			type: "signIn",
			serverUrl: "https://server.test",
			email: "person@server.test",
			masterPassword: "correct horse",
			secretKey: "A3-XXXXXX",
			insecureTransportConfirmed: false,
		}),
		true,
	);
	assert.equal(
		validateRuntimeRequest({
			type: "createItem",
			accountId: "account-1",
			vaultId: "vault-1",
			draft: { category: "login", data: { title: "Server" } },
		}),
		true,
	);
	assert.equal(validateRuntimeRequest({ type: "signOut" }), false);
	assert.equal(
		validateRuntimeRequest({ type: "quickUnlock", accountId: "account-1" }),
		false,
	);
	assert.equal(
		validateObservationRequest({ type: "items", accountId: "account-1" }),
		true,
	);
	assert.equal(
		validateObservationRequest({ type: "runtimeStatus", accountId: null }),
		true,
	);
	assert.equal(validateObservationRequest({ type: "items" }), false);
});

test("generated Item validators preserve five closed categories and reject mixed fields", () => {
	const drafts = [
		{
			category: "login",
			data: { title: "Login", password: "secret", totpDigits: 8 },
		},
		{ category: "secure-note", data: { title: "Note", note: "Body" } },
		{
			category: "credit-card",
			data: {
				title: "Card",
				cardholderName: "Holder",
				cardNumber: "4111",
				cvv: "123",
				expiryDate: "12/30",
			},
		},
		{ category: "identity", data: { title: "Identity", firstName: "First" } },
		{
			category: "authenticator",
			data: {
				title: "Authenticator",
				totpSecret: "secret",
				linkedItemId: "login-1",
				totpDigits: 7,
			},
		},
	];
	for (const draft of drafts) {
		assert.equal(
			validateRuntimeRequest({
				type: "createItem",
				accountId: "account-1",
				vaultId: "vault-1",
				draft,
			}),
			true,
		);
	}
	assert.equal(
		validateRuntimeRequest({
			type: "createItem",
			accountId: "account-1",
			vaultId: "vault-1",
			draft: {
				category: "secure-note",
				data: { title: "Note", note: "Body", password: "mixed" },
			},
		}),
		false,
	);
	assert.equal(
		validateRuntimeRequest({
			type: "createItem",
			accountId: "account-1",
			vaultId: "vault-1",
			draft: {
				category: "login",
				data: {
					title: "Login",
					customFields: [
						{
							id: "field-1",
							label: "PIN",
							value: "1234",
							type: "password",
							foreignAuthority: "must-not-be-ignored",
						},
					],
				},
			},
		}),
		false,
	);
	assert.equal(
		validateRuntimeRequest({
			type: "createItem",
			accountId: "account-1",
			vaultId: "vault-1",
			draft: {
				category: "login",
				data: { title: "Login", cardNumber: "mixed" },
			},
		}),
		false,
	);
	assert.equal(
		validateRuntimeRequest({
			type: "createItem",
			accountId: "account-1",
			vaultId: "vault-1",
			draft: {
				category: "totp",
				data: { title: "Authenticator", totpSecret: "secret" },
			},
		}),
		false,
	);
	assert.equal(
		validateRuntimeRequest({
			type: "createItem",
			accountId: "account-1",
			vaultId: "vault-1",
			draft: {
				category: "authenticator",
				data: { title: "Authenticator", totpSecret: "secret", totpDigits: 9 },
			},
		}),
		false,
	);
});

test("generated Web Attachment Delete shapes are minimal and closed", () => {
	const request = {
		type: "deleteAttachment",
		accountId: "account-1",
		attachmentId: "attachment-1",
	};
	assert.equal(validateRuntimeRequest(request), true);
	assert.equal(
		validateRuntimeRequest({ ...request, storageKey: "private/storage-key" }),
		false,
	);
	assert.equal(
		validateRuntimeOutcome({
			type: "succeeded",
			value: {
				type: "attachmentDeleted",
				accountId: "account-1",
				attachmentId: "attachment-1",
			},
		}),
		true,
	);
	assert.equal(
		validateRuntimeOutcome({
			type: "succeeded",
			value: {
				type: "attachmentDeleted",
				accountId: "account-1",
				attachmentId: "attachment-1",
				name: "secret.txt",
			},
		}),
		false,
	);
});

test("the outcome envelope is declared rather than implied by Serde", () => {
	assert.equal(
		validateRuntimeOutcome({
			type: "succeeded",
			value: { type: "signedIn", accountId: "account-1", userId: "user-1" },
		}),
		true,
	);
	assert.equal(
		validateRuntimeOutcome({
			type: "failed",
			value: { code: "AUTHENTICATION_REQUIRED", message: "sign in again" },
		}),
		true,
	);
	// The implicit Serde Result envelope this contract replaces is no longer accepted.
	assert.equal(
		validateRuntimeOutcome({
			Ok: { type: "signedIn", accountId: "account-1", userId: "user-1" },
		}),
		false,
	);
	assert.equal(
		validateRuntimeOutcome({
			type: "failed",
			value: { code: "NotAnErrorCode", message: "unknown" },
		}),
		false,
	);
});

test("Team results keep Server invitation statuses and problem codes closed", () => {
	const invitation = {
		id: "invitation-1",
		email: "member@example.test",
		role: "member",
		status: "pending",
		invitedBy: "owner-1",
		createdAt: "2026-01-01T00:00:00Z",
		expiresAt: "2026-01-08T00:00:00Z",
		vaults: [{ vaultId: "vault-1", name: "Hosting", role: "member" }],
	};
	const success = {
		type: "succeeded",
		value: {
			type: "teamPage",
			page: {
				user: { id: "owner-1", name: "Owner", email: "owner@example.test" },
				team: null,
				members: [],
				invitations: [invitation],
				lockedAccounts: [],
			},
		},
	};
	assert.equal(validateRuntimeOutcome(success), true);
	assert.equal(
		validateRuntimeOutcome({
			...success,
			value: {
				...success.value,
				page: {
					...success.value.page,
					invitations: [{ ...invitation, status: "not-a-server-status" }],
				},
			},
		}),
		false,
	);

	const problem = {
		status: 403,
		code: "FORBIDDEN",
		message: "Team read refused",
		requestId: "request-403",
		retryable: false,
		retryAfterSeconds: null,
	};
	const failure = {
		type: "failed",
		value: {
			code: "ACCESS_DENIED",
			message: "Team read refused",
			teamPageProblem: problem,
		},
	};
	assert.equal(validateRuntimeOutcome(failure), true);
	assert.equal(
		validateRuntimeOutcome({
			...failure,
			value: {
				...failure.value,
				teamPageProblem: { ...problem, code: "NOT_A_SERVER_CODE" },
			},
		}),
		false,
	);
});

test("every revision crosses the boundary as a canonical decimal string", () => {
	const accepted = (replicaRevision) => ({
		type: "succeeded",
		value: {
			type: "accepted",
			operationId: "operation-1",
			itemId: "item-1",
			replicaRevision,
		},
	});
	assert.equal(validateRuntimeOutcome(accepted("18446744073709551615")), true);
	assert.equal(validateRuntimeOutcome(accepted(7)), false);
	assert.equal(validateRuntimeOutcome(accepted("007")), false);

	assert.equal(
		validateRuntimeProjection({
			type: "items",
			value: {
				accountId: "account-1",
				replicaRevision: "3",
				items: [],
				vaults: [],
				nextVaultColor: "teal",
				lastUsed: { items: {}, vaults: {} },
			},
		}),
		true,
	);
	assert.equal(
		validateRuntimeProjection({
			type: "items",
			value: {
				accountId: "account-1",
				replicaRevision: 3,
				items: [],
				vaults: [],
				nextVaultColor: "teal",
				lastUsed: { items: {}, vaults: {} },
			},
		}),
		false,
	);
	assert.equal(
		validateRuntimeProjection({
			type: "runtimeStatus",
			value: {
				accountId: "account-1",
				revision: "9",
				accounts: [
					{
						accountId: "account-1",
						replicaRevision: "9",
						access: "unlocked",
						waitingReason: "reauthenticationRequired",
						failure: null,
					},
				],
				closed: false,
			},
		}),
		true,
	);
});

test("Attachment Upload returns only its new identity and authoritative Replica revision", () => {
	assert.equal(
		validateRuntimeOutcome({
			type: "succeeded",
			value: {
				type: "attachmentUploaded",
				attachmentId: "attachment-1",
				replicaRevision: "42",
			},
		}),
		true,
	);
	for (const extra of [
		{ accountId: "account-1" },
		{ itemId: "item-1" },
		{ runtimeIncarnation: "runtime-1" },
	]) {
		assert.equal(
			validateRuntimeOutcome({
				type: "succeeded",
				value: {
					type: "attachmentUploaded",
					attachmentId: "attachment-1",
					replicaRevision: "42",
					...extra,
				},
			}),
			false,
		);
	}
});

test("the Item projection keeps the fields the Web host used to drop", () => {
	const projection = (item) => ({
		type: "items",
		value: {
			accountId: "account-1",
			replicaRevision: "1",
			items: [item],
			vaults: [],
			nextVaultColor: "teal",
			lastUsed: { items: {}, vaults: {} },
		},
	});
	const item = {
		accountId: "account-1",
		itemId: "item-1",
		vaultId: "vault-1",
		data: {
			category: "login",
			data: {
				title: "Server",
				customFields: [
					{ id: "field-1", label: "PIN", value: "1234", type: "password" },
				],
				tags: ["work"],
			},
		},
		favorite: false,
		deletedAt: "2026-01-02T00:00:00Z",
		attachments: [
			{
				accountId: "account-1",
				attachmentId: "attachment-1",
				itemId: "item-1",
				vaultId: "vault-1",
				storageKey: "attachments/item-1/file.enc",
				name: "manual.txt",
				contentType: "text/plain",
				fileSize: 42,
				uploadedBy: "user-1",
				createdAt: "2026-01-01T00:00:00Z",
			},
		],
		createdAt: "2026-01-01T00:00:00Z",
		updatedAt: "2026-01-01T00:00:00Z",
		changedBy: { type: "you" },
		status: "pending",
	};
	assert.equal(validateRuntimeProjection(projection(item)), true);
	assert.equal(
		validateRuntimeProjection(projection({ ...item, status: undefined })),
		false,
	);
	assert.equal(
		validateRuntimeProjection(projection({ ...item, status: "Pending" })),
		false,
	);
	assert.equal(
		validateRuntimeProjection(
			projection({
				...item,
				data: {
					...item.data,
					data: {
						...item.data.data,
						customFields: [
							{ id: "field-1", label: "PIN", value: "1234", type: "pin" },
						],
					},
				},
			}),
		),
		false,
	);
});

test("a created share link carries its URL and a refusal only its reason", () => {
	const outcome = (value) =>
		validateRuntimeOutcome({ type: "succeeded", value });
	const link = {
		shareUrl: "https://app.example.test/share/token#key",
		expiresAt: "2099-01-02T03:04:05Z",
	};
	const created = {
		type: "shareLinkCreated",
		accountId: "account-1",
		itemId: "item-1",
		link,
	};
	assert.equal(outcome(created), true);
	assert.equal(
		outcome({ ...created, link: { ...link, shareUrl: undefined } }),
		false,
	);
	assert.equal(outcome({ type: "shareLinkRefused", reason: "readOnly" }), true);
	assert.equal(outcome({ type: "shareLinkRefused", reason: "other" }), false);
});

test("Attachment Upload carries bounded metadata", () => {
	const request = (overrides = {}) => ({
		type: "uploadAttachment",
		accountId: "account-1",
		itemId: "item-1",
		name: "report.txt",
		contentType: "text/plain",
		fileSize: "12",
		...overrides,
	});
	assert.equal(validateRuntimeRequest(request()), true);
	assert.equal(
		validateRuntimeRequest(request({ name: "x".repeat(256) })),
		false,
	);
	assert.equal(
		validateRuntimeRequest(request({ contentType: "x".repeat(256) })),
		false,
	);
	assert.equal(validateRuntimeRequest(request({ fileSize: 12 })), false);
	assert.equal(
		validateRuntimeRequest(request({ storageKey: "forbidden" })),
		false,
	);
});

test("teardown scope and partial failures stay explicit, closed, and redacted", () => {
	assert.equal(
		validateRuntimeRequest({ type: "removeAccount", accountId: "account-1" }),
		true,
	);
	assert.equal(
		validateRuntimeRequest({ type: "removeAccount", accountId: "" }),
		false,
	);
	assert.equal(validateRuntimeRequest({ type: "wipe" }), true);
	assert.equal(
		validateRuntimeRequest({ type: "wipe", accountId: "account-1" }),
		false,
	);

	const incomplete = {
		type: "succeeded",
		value: {
			type: "teardown",
			scope: { type: "account", accountId: "account-1" },
			status: "incomplete",
			failures: ["platformStorage", "replica"],
		},
	};
	assert.equal(validateRuntimeOutcome(incomplete), true);
	assert.equal(
		validateRuntimeOutcome({
			...incomplete,
			value: { ...incomplete.value, failures: ["replicaFailedForever"] },
		}),
		false,
	);
	assert.equal(
		validateRuntimeOutcome({
			...incomplete,
			value: {
				...incomplete.value,
				failures: Array(5).fill("replica"),
			},
		}),
		false,
	);
	assert.equal(
		validateRuntimeOutcome({
			...incomplete,
			value: { ...incomplete.value, detail: "host exception" },
		}),
		false,
	);
	assert.equal(
		validateRuntimeOutcome({
			type: "succeeded",
			value: {
				type: "teardown",
				scope: { type: "device" },
				status: "complete",
			},
		}),
		true,
	);
});

test("Vault mutation bindings keep patches closed and carry no picture", () => {
	const scope = { accountId: "account-1", vaultId: "vault-1" };
	const update = {
		...scope,
		type: "updateVault",
		name: null,
		icon: { type: "unchanged" },
	};
	for (const icon of [
		{ type: "unchanged" },
		{ type: "clear" },
		{ type: "set", value: "star" },
	]) {
		assert.equal(validateRuntimeRequest({ ...update, icon }), true);
	}
	// A picture is its own online command. No Vault mutation carries one.
	assert.equal(
		validateRuntimeRequest({ ...update, image: { type: "remove" } }),
		false,
	);
	assert.equal(
		validateRuntimeRequest({
			...update,
			icon: { type: "clear", value: "star" },
		}),
		false,
	);
	const deletion = { ...scope, type: "deleteVault", items: 2, trashed: 0 };
	assert.equal(validateRuntimeRequest(deletion), true);
	const { items: _items, ...unconfirmed } = deletion;
	const { accountId: _accountId, ...ofNobody } = deletion;
	for (const refused of [
		{ ...deletion, sessionToken: "token" },
		unconfirmed,
		ofNobody,
	])
		assert.equal(validateRuntimeRequest(refused), false);
	for (const type of ["vaultUpdateAccepted", "vaultDeletionAccepted"]) {
		assert.equal(
			validateRuntimeOutcome({
				type: "succeeded",
				value: {
					type,
					operationId: "operation-1",
					vaultId: "vault-1",
					replicaRevision: "4",
				},
			}),
			true,
		);
	}
});

test("Share Link actions require their explicit parent Item", () => {
	for (const type of ["listShareAccessLogs", "revokeShareLink"]) {
		assert.equal(
			validateRuntimeRequest({ type, accountId: "account", linkId: "link" }),
			false,
		);
		assert.equal(
			validateRuntimeRequest({
				type,
				accountId: "account",
				itemId: "item",
				linkId: "link",
			}),
			true,
		);
	}
});

test("the Web cannot ask for what only the native apps have", () => {
	const recipe = {
		type: "characters",
		length: 16,
		digits: true,
		symbols: true,
	};
	assert.equal(validateRuntimeRequest({ type: "makePassword", recipe }), true);
	const request = { type: "ratePassword", password: "invented" };
	assert.equal(validateRuntimeRequest(request), false);
	const tagged = (type, more) => ({
		type: "object",
		properties: { type: { const: type }, ...more },
	});
	const report = { report: { $ref: "#/$defs/Report" } };
	const both = { item: { $ref: "#/$defs/Item" } };
	const text = { type: "string" };
	const { $defs } = withoutMobile({
		properties: { answer: { $ref: "#/$defs/Answer" } },
		$defs: {
			Answer: {
				oneOf: [
					tagged("items", both),
					{ ...tagged("report", { ...both, ...report }), "x-mobile": true },
				],
			},
			Item: {
				type: "object",
				properties: { title: text, apps: { ...text, "x-mobile": true } },
			},
			Report: { type: "string" },
		},
	});
	assert.deepEqual(Object.keys($defs), ["Answer", "Item"]);
	assert.equal($defs.Answer.oneOf.length, 1);
	assert.deepEqual($defs.Item.properties, { title: text });
});

test("an app understands every answer to what it asks", () => {
	const table = {
		lock: ["accessChanged"],
		signOut: ["accessChanged", "teardown"],
	};
	assert.deepEqual(
		withAnswers({ RuntimeRequest: ["lock", "signOut"] }, table).RuntimeResponse,
		["accessChanged", "teardown"],
	);
	assert.throws(
		() => withAnswers({ RuntimeRequest: ["wipe"] }, table),
		/has no "wipe"/,
	);
});

test("Kotlin and Swift get only the shapes they name, and no value in a printed one", () => {
	const text = { type: "string" };
	const tagged = (type, properties = {}, required = []) => ({
		type: "object",
		properties: { type: { type: "string", const: type }, ...properties },
		required: ["type", ...required],
	});
	const schema = {
		$defs: {
			RuntimeRequest: {
				oneOf: [
					tagged("signIn", { masterPassword: text, hint: text }, [
						"masterPassword",
					]),
					tagged("wipe"),
				],
			},
			ObservationRequest: { oneOf: [tagged("runtimeStatus")] },
			RuntimeProjection: { oneOf: [tagged("runtimeStatus")] },
			RuntimeOutcome: {
				oneOf: [
					tagged("failed", { value: { $ref: "#/$defs/Code" } }, ["value"]),
				],
			},
			Code: {
				oneOf: [
					{ type: "string", enum: ["ACCESS_DENIED"] },
					{ type: "string", const: "read-only" },
				],
			},
		},
	};
	const kotlin = kotlinProtocol(schema, { RuntimeRequest: ["signIn"] });
	assert.match(
		kotlin,
		/data class SignIn\(\n\t\tval masterPassword: String,\n\t\tval hint: String\? = null,/,
	);
	assert.match(kotlin, /override fun toString\(\) = "SignIn"/);
	assert.match(kotlin, /@SerialName\("ACCESS_DENIED"\)\n\tAccessDenied,/);
	assert.match(kotlin, /@SerialName\("read-only"\)\n\tReadOnly,/);
	assert.doesNotMatch(kotlin, /Wipe/);
	const swift = swiftProtocol(schema, { RuntimeRequest: ["signIn"] });
	assert.match(
		swift,
		/enum RuntimeRequest: Encodable, Hashable, Sendable, Unprinted \{\n\tcase signIn\(masterPassword: String, hint: String\? = nil\)/,
	);
	assert.match(swift, /try fields\.encodeIfPresent\(hint, forKey: \.hint\)/);
	assert.match(swift, /case "failed": self = try \.failed\(/);
	assert.match(swift, /case accessDenied = "ACCESS_DENIED"/);
	assert.doesNotMatch(swift, /wipe/);
	for (const protocol of [kotlinProtocol, swiftProtocol])
		assert.throws(
			() => protocol(schema, { RuntimeRequest: ["signOff"] }),
			/has no "signOff"/,
		);
});
