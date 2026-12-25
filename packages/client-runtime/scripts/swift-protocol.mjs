import { constants, pascal, ROOTS, tagOf } from "./kotlin-protocol.mjs";

/**
 * The Runtime protocol in Swift, for the native iOS app. Only what one of its screens uses is written, so
 * the app names here what it needs.
 */
export const iosSurface = {
	ObservationRequest: [
		"itemList",
		"itemPlaces",
		"openItem",
		"passwordReport",
		"runtimeStatus",
		"travelMode",
	],
	RuntimeProjection: [
		"itemList",
		"itemPlaces",
		"openItem",
		"passwordReport",
		"runtimeStatus",
		"travelMode",
	],
	RuntimeRequest: [
		"acceptMyTeamInvitation",
		"biometricAvailability",
		"biometricUnlockAccounts",
		"cancelTeamInvitation",
		"checkItemDraft",
		"chooseVersion",
		"confirmVaultKey",
		"convertVaultType",
		"countPasswordsSeen",
		"countTwins",
		"createItem",
		"createShare",
		"createTeamInvitation",
		"createVault",
		"declineMyTeamInvitation",
		"deleteAttachment",
		"deleteVault",
		"dismissUnsavedChange",
		"dismissWaitingVault",
		"downloadAttachment",
		"duplicateItem",
		"findServer",
		"giveAccess",
		"hideFormerMember",
		"inspectLocalData",
		"itemTotp",
		"leaveTeam",
		"listItemShareLinks",
		"listMyTeamInvitations",
		"listOwnShareLinks",
		"listShareAccessLogs",
		"localSecuritySettings",
		"lock",
		"makePassword",
		"moveItem",
		"networkReturned",
		"noteItemUsed",
		"notePasswordHandled",
		"noteVaultOpened",
		"permanentlyDeleteItem",
		"quickUnlock",
		"quickUnlockAccounts",
		"ratePassword",
		"readEmergencyKit",
		"readItemValue",
		"readKeyWords",
		"readSecretKeyHint",
		"readTeamMemberAccess",
		"readTeamPage",
		"readTotpLink",
		"recheckDevice",
		"recordActivity",
		"removeAccount",
		"removeTeamImage",
		"removeTeamMember",
		"removeVaultImage",
		"removeVaultMember",
		"renameAttachment",
		"replaceVaultKey",
		"resendTeamInvitation",
		"resetLocalData",
		"restoreItem",
		"revokeShareLink",
		"saveUnsavedChange",
		"searchItems",
		"setBiometricEnabled",
		"setInactivityTimeout",
		"setItemFavorite",
		"setLeakCheck",
		"setLoginPassword",
		"setMasterPasswordReentryPeriod",
		"setTeamImage",
		"setTeamInvitationVaults",
		"setVaultImage",
		"signIn",
		"suggestItemValues",
		"suggestVaultIcon",
		"trashItem",
		"unlockAccount",
		"updateItem",
		"updateTeam",
		"updateTeamMemberRole",
		"updateVault",
		"updateVaultMemberRole",
		"uploadAttachment",
	],
	RuntimeResponse: [
		"accepted",
		"accessChanged",
		"accessGiven",
		"accountUnlocked",
		"accountsUnlocked",
		"activityRecorded",
		"attachmentDeleted",
		"attachmentDownloaded",
		"attachmentRenamed",
		"attachmentUploaded",
		"biometricAvailability",
		"biometricEnabled",
		"biometricUnlock",
		"deviceRechecked",
		"emergencyKitRead",
		"formerMemberHidden",
		"importBatchAccepted",
		"itemDraftFits",
		"itemDraftRefused",
		"itemEditNotSaved",
		"itemShareLinks",
		"itemTotp",
		"itemValueRead",
		"itemValuesSuggested",
		"itemsFound",
		"keyWordsRead",
		"localData",
		"localDataReset",
		"localSecuritySettings",
		"masterPasswordReentryPeriod",
		"memberRemoved",
		"myTeamInvitationAcceptRefreshRequired",
		"myTeamInvitationAccepted",
		"myTeamInvitationDeclined",
		"myTeamInvitationUncertain",
		"myTeamInvitations",
		"networkReturnNoted",
		"noted",
		"ownShareLinks",
		"passwordMade",
		"passwordRated",
		"passwordsSeenCounted",
		"secretKeyHintRead",
		"serverSearched",
		"shareAccessLogs",
		"shareLinkCreated",
		"shareLinkRefused",
		"shareLinkRevoked",
		"signedIn",
		"teamInvitationAdminUncertain",
		"teamInvitationCancelled",
		"teamInvitationCreated",
		"teamInvitationResent",
		"teamInvitationUncertain",
		"teamInvitationVaultsSet",
		"teamLeft",
		"teamMemberAccess",
		"teamMemberRoleUpdated",
		"teamPage",
		"teamUpdated",
		"teardown",
		"totpLinkRead",
		"twinsCounted",
		"unsavedChangeDismissed",
		"vaultChanged",
		"vaultCreationAccepted",
		"vaultDeletionAccepted",
		"vaultIconSuggested",
		"vaultKeyConfirmed",
		"vaultKeyLeavesUnreadable",
		"vaultKeyReplaced",
		"vaultMemberRoleUpdated",
		"vaultUpdateAccepted",
		"versionChosen",
		"waitingVaultDismissed",
	],
};

/** What the app sends. Everything else only arrives, so it can only be read. */
const SENT = ["ObservationRequest", "RuntimeRequest"];

const KEYWORDS = new Set(
	"as break case catch class continue default defer do else enum extension false for func guard if import in init inout internal is let nil operator private protocol public repeat return self static struct switch throw throws true try var where while".split(
		" ",
	),
);

const HEADER = `// This file is generated. Do not edit.

/// Nothing that is printed or dumped shows a value, so none reaches a log or a crash message.
protocol Unprinted: CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {}

extension Unprinted {
	var description: String { "\\(Self.self)" }
	var debugDescription: String { description }
	var customMirror: Mirror { Mirror(self, children: [:]) }
}`;

const lower = (text) => text.replace(/^./, (letter) => letter.toLowerCase());
const caseOf = (value) => {
	const name = lower(pascal(value));
	return `${safe(name)}${name === value ? "" : ` = ${JSON.stringify(value)}`}`;
};
const safe = (name) => (KEYWORDS.has(name) ? `\`${name}\`` : name);

export function swiftProtocol(schema, surface) {
	const definitions = schema.$defs;
	const written = new Map();
	const sent = new Set();
	const read = new Set();

	function type(property) {
		if (property.$ref) {
			const name = property.$ref.split("/").at(-1);
			const target = definitions[name];
			return target.type === "integer" ||
				(target.type === "string" && !constants(target))
				? type(target)
				: name;
		}
		const options = property.anyOf ?? property.oneOf;
		if (options) {
			const rest = options.filter((option) => option.type !== "null");
			if (rest.length !== 1) throw new Error("A property has several types");
			return `${type(rest[0]).replace(/\?$/, "")}?`;
		}
		if (Array.isArray(property.type)) {
			const [one, ...more] = property.type.filter((name) => name !== "null");
			if (more.length > 0) throw new Error("A property has several types");
			return `${type({ ...property, type: one })}?`;
		}
		switch (property.type) {
			case "string":
				return "String";
			case "boolean":
				return "Bool";
			case "integer":
				return "Int";
			case "array":
				return `[${type(property.items)}]`;
			case "object":
				return `[String: ${type(property.additionalProperties)}]`;
			default:
				throw new Error(`No Swift type for ${JSON.stringify(property)}`);
		}
	}

	/** What the other side may leave out, and what counts then. */
	function left(swift) {
		if (swift.endsWith("?")) return "nil";
		if (swift === "Int") return "0";
		if (swift === "Bool") return "false";
		if (swift.startsWith("[")) return swift.includes(": ") ? "[:]" : "[]";
		return undefined;
	}

	function fieldsOf(object, tag) {
		const required = new Set(object.required ?? []);
		return Object.entries(object.properties ?? {})
			.filter(([key]) => key !== tag)
			.map(([key, property]) => {
				const swift = type(property);
				const isRequired = required.has(key);
				const fallback = isRequired ? undefined : left(swift);
				const isOptional = !isRequired && fallback === undefined;
				return {
					key,
					swift: isOptional ? `${swift}?` : swift,
					isRequired,
					fallback: isOptional ? "nil" : fallback,
				};
			});
	}

	const plain = (swift) => swift.replace(/\?$/, "");
	const reading = ({ key, swift, fallback }) => {
		const rest =
			fallback === undefined || fallback === "nil" ? "" : ` ?? ${fallback}`;
		return swift.endsWith("?") || rest
			? `try fields.decodeIfPresent(${plain(swift)}.self, forKey: .${safe(key)})${rest}`
			: `try fields.decode(${swift}.self, forKey: .${safe(key)})`;
	};
	const writing = ({ key, swift, isRequired }) =>
		`try fields.encode${!isRequired && swift.endsWith("?") ? "IfPresent" : ""}(${safe(key)}, forKey: .${safe(key)})`;

	const conformances = (name) => [
		...(sent.has(name) ? ["Encodable"] : []),
		...(read.has(name) ? ["Decodable"] : []),
		"Hashable",
		"Sendable",
	];

	function struct(name, definition) {
		const fields = fieldsOf(definition);
		const properties = fields.map(
			({ key, swift, fallback }) =>
				`\tvar ${safe(key)}: ${swift}${fallback === undefined ? "" : ` = ${fallback}`}`,
		);
		const parts = [
			`struct ${name}: ${[...conformances(name), "Unprinted"].join(", ")} {\n${properties.join("\n")}\n}`,
		];
		// Swift reads and writes the rest by itself.
		if (
			read.has(name) &&
			fields.some(({ fallback }) => fallback && fallback !== "nil")
		)
			parts.push(
				`extension ${name} {\n\tinit(from decoder: any Decoder) throws {\n\t\tlet fields = try decoder.container(keyedBy: CodingKeys.self)\n${fields
					.map((field) => `\t\t${safe(field.key)} = ${reading(field)}`)
					.join("\n")}\n\t}\n\n${keys(fields)}\n}`,
			);
		return parts.join("\n\n");
	}

	const keys = (fields) =>
		`\tprivate enum CodingKeys: String, CodingKey {\n\t\tcase ${[...new Set(fields.map(({ key }) => safe(key)))].sort().join(", ")}\n\t}`;

	function variantsOf(name, definition) {
		const tag = tagOf(definition);
		const wanted = surface[name];
		const variants = definition.oneOf.map((variant) => [
			variant.properties[tag].const,
			variant,
		]);
		for (const variant of wanted ?? [])
			if (!variants.some(([constant]) => constant === variant))
				throw new Error(`${name} has no "${variant}"`);
		return variants.filter(
			([constant]) => !wanted || wanted.includes(constant),
		);
	}

	function union(name, definition) {
		const tag = tagOf(definition);
		const variants = variantsOf(name, definition).map(
			([constant, variant]) => ({
				constant,
				name: safe(lower(pascal(constant))),
				fields: fieldsOf(variant, tag),
			}),
		);
		// A single value needs no name of its own.
		const label = (fields, { key }) =>
			fields.length === 1 && key === "value" ? "" : `${key}: `;
		const cases = variants.map(({ name: variant, fields }) => {
			const values = fields.map(
				(field) =>
					`${label(fields, field)}${field.swift}${field.fallback === undefined ? "" : ` = ${field.fallback}`}`,
			);
			return `\tcase ${variant}${values.length ? `(${values.join(", ")})` : ""}`;
		});
		const body = [cases.join("\n")];
		if (read.has(name))
			body.push(
				`\tinit(from decoder: any Decoder) throws {\n${
					variants.some(({ fields }) => fields.length)
						? "\t\tlet fields = try decoder.container(keyedBy: CodingKeys.self)\n\t\tswitch try fields.decode(String.self, forKey: ."
						: "\t\tswitch try decoder.container(keyedBy: CodingKeys.self).decode(String.self, forKey: ."
				}${safe(tag)}) {\n${variants
					.map(({ constant, name: variant, fields }) => {
						const values = fields.map(
							(field) => `${label(fields, field)}${reading(field)}`,
						);
						const made = `.${variant}${values.length ? `(${values.join(", ").replaceAll("try ", "")})` : ""}`;
						return `\t\tcase "${constant}": self = ${values.length ? "try " : ""}${made}`;
					})
					.join(
						"\n",
					)}\n\t\tdefault: throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "${name}"))\n\t\t}\n\t}`,
			);
		if (sent.has(name))
			body.push(
				`\tfunc encode(to encoder: any Encoder) throws {\n\t\tvar fields = encoder.container(keyedBy: CodingKeys.self)\n\t\tswitch self {\n${variants
					.map(({ constant, name: variant, fields }) => {
						const names = fields.map(({ key }) => safe(key));
						const pattern = names.length
							? `let .${variant}(${names.join(", ")})`
							: `.${variant}`;
						const lines = [
							`try fields.encode("${constant}", forKey: .${safe(tag)})`,
							...fields.map(writing),
						];
						return `\t\tcase ${pattern}:\n${lines.map((line) => `\t\t\t${line}`).join("\n")}`;
					})
					.join("\n")}\n\t\t}\n\t}`,
			);
		body.push(
			keys([{ key: tag }, ...variants.flatMap(({ fields }) => fields)]),
		);
		const isNested = variants.some(({ fields }) =>
			fields.some(({ swift }) => plain(swift) === name),
		);
		return `${isNested ? "indirect " : ""}enum ${name}: ${[...conformances(name), "Unprinted"].join(", ")} {\n${body.join("\n\n")}\n}`;
	}

	/** Follows what a type is made of, once for each direction. */
	function follow(name, seen) {
		if (seen.has(name)) return;
		seen.add(name);
		const definition = definitions[name];
		if (constants(definition)) return;
		const objects = definition.oneOf
			? variantsOf(name, definition).map(([, variant]) => variant)
			: [definition];
		const visit = (part) => {
			if (part === null || typeof part !== "object") return;
			if (part.$ref) {
				const target = part.$ref.split("/").at(-1);
				if (type(part) === target) follow(target, seen);
			} else Object.values(part).forEach(visit);
		};
		for (const object of objects) visit(object.properties);
	}

	for (const root of ROOTS) follow(root, SENT.includes(root) ? sent : read);
	for (const name of [...new Set([...sent, ...read])].sort()) {
		const definition = definitions[name];
		const values = constants(definition);
		written.set(
			name,
			values
				? `enum ${name}: String, ${conformances(name).join(", ")} {\n${values
						.map((value) => `\tcase ${caseOf(value)}`)
						.join("\n")}\n}`
				: definition.oneOf
					? union(name, definition)
					: struct(name, definition),
		);
	}
	return `${[HEADER, ...written.values()].join("\n\n")}\n`;
}
