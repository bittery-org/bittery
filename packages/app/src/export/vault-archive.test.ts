import { expect, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import type {
	ItemDraft,
	ItemsProjection,
} from "@bittery/client-runtime/protocol";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import JSZip from "jszip";
import { bitteryBttrxImportProvider } from "../import/formats/providers/bittery-bttrx";
import type { VaultExportPayload } from "./archive-format";
import { createVaultArchive, type ExportProgress } from "./vault-archive";

const accountId = "runtime-account-without-legacy-bearer";
const credential = {
	credentialId: "credential-1",
	rpId: "example.test",
	rpName: "Example",
	userHandle: "dXNlcg",
	userName: "alice",
	userDisplayName: "Alice",
	privateKey: "EXACT_PRIVATE_ES256_SCALAR",
	publicKey: "EXACT_PUBLIC_ES256_POINT",
	algorithm: -7,
	signCount: 3,
	transports: ["internal"],
	createdAt: "2026-01-01T00:00:00Z",
};
const drafts: ItemDraft[] = [
	{
		category: "login",
		data: {
			title: "Login",
			username: "alice",
			password: "password",
			urls: ["https://example.test"],
			passwordHistory: [{ password: "old", changedAt: "2026-01-01" }],
			customFields: [
				{ id: "custom", label: "Extra", value: "kept", type: "text" },
			],
			passkeys: [credential],
		},
	},
	{
		category: "secure-note",
		data: { title: "Note", note: "body", tags: ["tag"] },
	},
	{
		category: "credit-card",
		data: {
			title: "Card",
			cardNumber: "4111111111111111",
			pin: "0815",
			notes: "Card note",
		},
	},
	{
		category: "identity",
		data: {
			title: "Identity",
			firstName: "Alice",
			lastName: "Example",
			identityCardNumber: "L01X00T47",
		},
	},
	{
		category: "authenticator",
		data: {
			title: "Authenticator",
			totpSecret: "JBSWY3DPEHPK3PXP",
			totpDigits: 8,
			totpAlgorithm: "SHA256",
			totpPeriod: 60,
		},
	},
];
const attachmentBytes = new Uint8Array(140_000).map((_, index) => index % 256);
async function fixture(...fileNames: string[]) {
	const transport = createFakeRuntimeTransport();
	const runtime = createRuntimeClient({ transport });
	const releases = [
		runtime.session().subscribe(() => {}),
		runtime.items(accountId).subscribe(() => {}),
	];
	await transport.settled();
	const publishSession = (
		access: "unlocked" | "locked" = "unlocked",
		selected = accountId,
	) => {
		transport.publish({
			type: "runtimeStatus",
			value: {
				accountId: null,
				closed: false,
				revision: "1",
				accounts: [
					{
						accountId: selected,
						access,
						replicaRevision: "2",
						displayIdentity: {
							email: "runtime@example.test",
							name: "Test Account",
							teamName: null,
							teamAvatarUrl: null,
							serverUrl: "https://vault.example.test",
							secretKeyHint: "A3-A••••",
						},
					},
				],
			},
		});
		runtime.selectAccount(selected);
	};
	publishSession();
	const projection: ItemsProjection = {
		accountId,
		replicaRevision: "2",
		nextVaultColor: "teal" as const,
		lastUsed: { items: {}, vaults: {} },
		vaults: [
			{
				vaultId: "vault",
				name: "Runtime Vault",
				vaultType: "team",
				role: "member",
				keyRotationDue: false,
				members: [],
				color: "teal" as const,
				icon: "key",
			},
		],
		items: drafts.map((privateDraft, index) => ({
			accountId,
			itemId: `item-${index}`,
			vaultId: "vault",
			data:
				privateDraft.category === "login"
					? {
							category: "login" as const,
							data: {
								...privateDraft.data,
								passkeys: privateDraft.data.passkeys?.map(
									({ privateKey: _privateKey, ...publicMetadata }) => ({
										...publicMetadata,
									}),
								),
							},
						}
					: privateDraft,
			favorite: index % 2 === 0,
			status: "authoritative",
			createdAt: "2026-01-01",
			updatedAt: "2026-09-01",
			changedBy: { type: "you" as const },
			attachments:
				index === 0
					? fileNames.map((name, number) => ({
							accountId,
							itemId: "item-0",
							vaultId: "vault",
							attachmentId: `attachment-${number}`,
							name,
							contentType: "application/octet-stream",
							fileSize: attachmentBytes.length,
							uploadedBy: "user",
							createdAt: "2026-01-01",
						}))
					: [],
		})),
	};
	transport.publish({ type: "items", value: projection });
	expect(JSON.stringify(projection)).not.toContain(credential.privateKey);
	const progress: ExportProgress[] = [];
	return {
		runtime,
		transport,
		projection,
		publishSession,
		progress,
		stages: () => progress.map(({ stage }) => stage),
		export: (signal = new AbortController().signal) =>
			createVaultArchive(
				runtime,
				"master password",
				(next) => progress.push(next),
				signal,
			),
		/** Core gives the Items with everything that the lists do not show. */
		answerExport: () =>
			transport.answer({
				type: "succeeded",
				value: {
					type: "vaultsExported",
					export: {
						vaults: projection.vaults,
						items: projection.items.map(
							({ accountId: _, status, ...item }, index) => ({
								...item,
								data: drafts[index] as ItemDraft,
							}),
						),
					},
				},
			}),
		answerDownload: (number = 0, bytes = attachmentBytes) =>
			transport.answer(
				{
					type: "succeeded",
					value: {
						type: "attachmentDownloaded",
						accountId,
						attachmentId: `attachment-${number}`,
					},
				},
				new Blob([bytes]),
			),
		close: async () => {
			for (const release of releases) release();
			await runtime.close();
		},
	};
}

test("archives all categories, favorites and fields from Runtime without a bearer session", async () => {
	const f = await fixture();
	try {
		f.answerExport();
		const bytes = await (await f.export()).arrayBuffer();
		const zip = await JSZip.loadAsync(bytes);
		const payload: VaultExportPayload = JSON.parse(
			await requiredEntry(zip, "export.json").async("string"),
		);
		expect(payload.items.map((item) => item.category)).toEqual([
			"login",
			"secure-note",
			"credit-card",
			"identity",
			"totp",
		]);
		expect(JSON.stringify(payload.items.map((item) => item.data))).toBe(
			JSON.stringify(drafts.map((draft) => draft.data)),
		);
		expect(payload.items[0]?.data.passkeys?.[0]?.privateKey).toBe(
			credential.privateKey,
		);
		const imported = await bitteryBttrxImportProvider.parse(
			new File([bytes], "round-trip.bttrx"),
		);
		// What went out comes back, also what only one kind of Item has.
		expect(imported.sourceItems.map(({ data }) => data)).toEqual(
			JSON.parse(JSON.stringify(drafts.map(({ data }) => data))),
		);
		expect(payload.items.map((item) => item.favorite)).toEqual([
			true,
			false,
			true,
			false,
			true,
		]);
		expect(payload.vaults).toEqual([
			{ id: "vault", name: "Runtime Vault", type: "team", icon: "key" },
		]);
		expect(payload.exportedBy).toEqual({ email: "runtime@example.test" });
		// Display name is optional in v1 and absent from Runtime's public Account identity.
		expect("name" in payload.exportedBy).toBe(false);
		expect(payload.metadata).toEqual({ totalItems: 5, totalVaults: 1 });
		expect(f.transport.pendingRequests()).toEqual([]);
		expect(f.progress.at(-1)?.stage).toBe("completed");
	} finally {
		await f.close();
	}
});

test("contains the bytes of each file once, and says which Item they belong to", async () => {
	const f = await fixture("../résumé.bin");
	try {
		const exporting = f.export();
		await f.transport.settled();
		expect(f.transport.pendingRequests()[0]?.request).toEqual({
			type: "exportVaults",
			accountId,
			masterPassword: "master password",
			vaultIds: ["vault"],
		});
		f.answerExport();
		f.answerDownload();
		const zip = await JSZip.loadAsync(await (await exporting).arrayBuffer());
		const requests = f.transport.calls.filter(({ type }) => type === "request");
		expect(requests).toHaveLength(2);
		const payload = JSON.parse(
			await requiredEntry(zip, "export.json").async("string"),
		);
		expect(payload.items[0].attachments[0]).toEqual({
			filename: "../résumé.bin",
			contentType: "application/octet-stream",
			path: "files/item-0/1-.._résumé.bin",
		});
		expect(
			await requiredEntry(zip, "files/item-0/1-.._résumé.bin").async(
				"uint8array",
			),
		).toEqual(attachmentBytes);
		expect(
			Object.values(zip.files)
				.filter(({ dir }) => !dir)
				.map(({ name }) => name)
				.sort(),
		).toEqual(["export.json", "files/item-0/1-.._résumé.bin"]);
		expect(f.progress.at(-1)?.processedAttachments).toBe(1);
	} finally {
		await f.close();
	}
});

test("two files with one name are both there, each with its own bytes", async () => {
	const f = await fixture("scan.pdf", "scan.pdf");
	try {
		const exporting = f.export();
		await f.transport.settled();
		f.answerExport();
		for (const number of [0, 1]) {
			await f.transport.settled();
			f.answerDownload(number, new Uint8Array([number, 7]));
		}
		const zip = await JSZip.loadAsync(await (await exporting).arrayBuffer());
		for (const number of [0, 1])
			expect([
				...(await requiredEntry(
					zip,
					`files/item-0/${number + 1}-scan.pdf`,
				).async("uint8array")),
			]).toEqual([number, 7]);
	} finally {
		await f.close();
	}
});

test("nobody gets an archive with only some of the files", async () => {
	const f = await fixture("contract.pdf", "film.mov");
	try {
		const exporting = f.export();
		const rejected = exporting.catch((error: unknown) => error);
		await f.transport.settled();
		f.answerExport();
		await f.transport.settled();
		f.answerDownload(0);
		await f.transport.settled();
		const [second] = f.transport.pendingRequests();
		expect(second?.request).toMatchObject({
			type: "downloadAttachment",
			attachmentId: "attachment-1",
		});
		f.transport.answer({
			type: "failed",
			value: { code: "RETRYABLE_TRANSPORT", message: "download failed" },
		});
		expect(await rejected).toMatchObject({ code: "RETRYABLE_TRANSPORT" });
		expect(f.progress.at(-1)).toMatchObject({
			stage: "downloading-files",
			processedAttachments: 1,
		});
		expect(f.transport.pendingRequests()).toEqual([]);
	} finally {
		await f.close();
	}
});

for (const access of [
	"locked",
	"missing projection",
	"failed projection",
] as const) {
	test(`refuses ${access} instead of exporting a false empty archive`, async () => {
		const f = await fixture();
		try {
			if (access === "locked") f.publishSession("locked");
			else if (access === "missing projection")
				f.publishSession("unlocked", "different-account");
			else if (access === "failed projection") {
				f.runtime.items = () => ({
					getSnapshot: () => ({ state: "failed", code: "AUTHORITY_MISSING" }),
					subscribe: () => () => {},
				});
			}
			await expect(f.export()).rejects.toThrow();
			expect(f.stages()).not.toContain("completed");
		} finally {
			await f.close();
		}
	});
}

function requiredEntry(zip: JSZip, name: string) {
	const entry = zip.file(name);
	if (!entry) throw new Error(`Missing archive entry ${name}`);
	return entry;
}

test("a ready empty Account exports an empty archive", async () => {
	const f = await fixture();
	try {
		f.transport.answer({
			type: "succeeded",
			value: { type: "vaultsExported", export: { vaults: [], items: [] } },
		});
		const zip = await JSZip.loadAsync(await (await f.export()).arrayBuffer());
		const payload = JSON.parse(
			await requiredEntry(zip, "export.json").async("string"),
		);
		expect(payload.metadata).toEqual({ totalItems: 0, totalVaults: 0 });
		expect(payload.items).toEqual([]);
	} finally {
		await f.close();
	}
});

for (const moment of ["before", "building-archive"] as const) {
	test(`an export that ends ${moment} gives no file`, async () => {
		const f = await fixture();
		try {
			const controller = new AbortController();
			if (moment === "before") controller.abort();
			f.answerExport();
			const exporting = createVaultArchive(
				f.runtime,
				"master password",
				(next) => {
					f.progress.push(next);
					if (next.stage === moment) controller.abort();
				},
				controller.signal,
			);
			await expect(exporting).rejects.toThrow();
			expect(f.stages()).not.toContain("completed");
		} finally {
			await f.close();
		}
	});
}

test("whoever reads the archive again hears which files stay behind, and of which Item", async () => {
	const f = await fixture("contract.pdf", "film.mov");
	try {
		const exporting = f.export();
		await f.transport.settled();
		f.answerExport();
		for (const number of [0, 1]) {
			await f.transport.settled();
			f.answerDownload(number);
		}
		const archive = new File([await exporting], "own.bttrx");
		const { sourceItems, warnings } =
			await bitteryBttrxImportProvider.parse(archive);
		expect(sourceItems).toHaveLength(drafts.length);
		expect(warnings).toEqual([
			{
				code: "attachments-skipped",
				params: {
					title: drafts[0]?.data.title ?? "",
					files: "contract.pdf, film.mov",
				},
			},
		]);
	} finally {
		await f.close();
	}
});
