/**
 * The Runtime protocol in Kotlin, for the native Android app. Only what one of its screens uses is
 * written, so the app names here what it needs.
 */
export const androidSurface = {
	ObservationRequest: [
		"itemList",
		"itemPlaces",
		"openItem",
		"passwordReport",
		"runtimeStatus",
		"travelMode",
		"writableVaultCatalog",
	],
	RuntimeProjection: [
		"itemList",
		"itemPlaces",
		"openItem",
		"passwordReport",
		"runtimeStatus",
		"travelMode",
		"writableVaultCatalog",
	],
	RuntimeRequest: [
		"acceptMyTeamInvitation",
		"biometricAvailability",
		"biometricUnlock",
		"cancelTeamInvitation",
		"changeCredentials",
		"changeName",
		"checkEmergencyKit",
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
		"deleteAccount",
		"deleteAttachment",
		"deleteVault",
		"disableTravelMode",
		"discardAccountSetup",
		"dismissUnsavedChange",
		"dismissWaitingVault",
		"downloadAttachment",
		"duplicateItem",
		"enableTravelMode",
		"findServer",
		"giveAccess",
		"hideFormerMember",
		"inspectLocalData",
		"itemTotp",
		"itemTotpKey",
		"leaveTeam",
		"listItemShareLinks",
		"listMyTeamInvitations",
		"listOwnShareLinks",
		"listShareAccessLogs",
		"localSecuritySettings",
		"lock",
		"makePassword",
		"moveItem",
		"moveItemToAccount",
		"networkReturned",
		"noteItemUsed",
		"noteMadePassword",
		"notePasswordHandled",
		"noteVaultOpened",
		"permanentlyDeleteItem",
		"prepareAccountKey",
		"prepareEmailChange",
		"quickUnlock",
		"quickUnlockAccounts",
		"ratePassword",
		"readCurrentUser",
		"readDeviceSessions",
		"readEmergencyKit",
		"readItemValue",
		"readKeyWords",
		"readMadePasswords",
		"readSecretKeyHint",
		"readServerAddress",
		"readTeamMemberAccess",
		"readTeamPage",
		"readTotpLink",
		"recheckDevice",
		"recordActivity",
		"recoverAccount",
		"removeAccount",
		"removeTeamImage",
		"removeTeamMember",
		"removeVaultImage",
		"removeVaultMember",
		"renameAttachment",
		"renameDeviceSession",
		"replaceVaultKey",
		"resendTeamInvitation",
		"resetLocalData",
		"restoreItem",
		"revokeDeviceSession",
		"revokeShareLink",
		"saveUnsavedChange",
		"searchItems",
		"sendRecoveryCode",
		"setBiometricEnabled",
		"setInactivityTimeout",
		"setItemFavorite",
		"setLanguage",
		"setLeakCheck",
		"setLoginPassword",
		"setMasterPasswordReentryPeriod",
		"setTeamImage",
		"setTeamInvitationVaults",
		"setVaultImage",
		"signIn",
		"signOut",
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
		"verifyRecovery",
		"writeEmergencyKit",
	],
	RuntimeResponse: [
		"accepted",
		"accessChanged",
		"accessGiven",
		"accountDeletion",
		"accountKeyPrepared",
		"accountRecovered",
		"accountSetupDiscarded",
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
		"credentialsChanged",
		"currentDeviceSessionRevokeRefused",
		"currentUser",
		"deviceRechecked",
		"deviceSessionRenamed",
		"deviceSessionRevoked",
		"deviceSessions",
		"emailChangePrepared",
		"emergencyKitChecked",
		"emergencyKitRead",
		"emergencyKitWritten",
		"formerMemberHidden",
		"importBatchAccepted",
		"itemDraftFits",
		"itemDraftRefused",
		"itemEditNotSaved",
		"itemMovedToAccount",
		"itemShareLinks",
		"itemTotp",
		"itemTotpKey",
		"itemValueRead",
		"itemValuesSuggested",
		"itemsFound",
		"keyWordsRead",
		"languageSet",
		"localData",
		"localDataReset",
		"localSecuritySettings",
		"madePasswords",
		"masterPasswordReentryPeriod",
		"memberRemoved",
		"myTeamInvitationAcceptRefreshRequired",
		"myTeamInvitationAccepted",
		"myTeamInvitationDeclined",
		"myTeamInvitationUncertain",
		"myTeamInvitations",
		"nameChanged",
		"networkReturnNoted",
		"noted",
		"ownShareLinks",
		"passwordMade",
		"passwordRated",
		"passwordsSeenCounted",
		"recoveryCodeChecked",
		"recoveryCodeSent",
		"recoveryKeyRejected",
		"secretKeyHintRead",
		"serverAddress",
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
		"travelMode",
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

export const ROOTS = [
	"ObservationRequest",
	"RuntimeOutcome",
	"RuntimeProjection",
	"RuntimeRequest",
];

export const pascal = (text) =>
	(text === text.toUpperCase() ? text.toLowerCase() : text)
		.replace(/(?:^|[-_ ])(\w)/g, (_, letter) => letter.toUpperCase())
		.replace(/[^\w]/g, "")
		// No name begins with a digit.
		.replace(/^(?=\d)/, "_");

export const constants = (schema) =>
	schema.enum ??
	(schema.const === undefined ? undefined : [schema.const]) ??
	(schema.oneOf?.every((part) => part.type === "string")
		? schema.oneOf.flatMap(constants)
		: undefined);

/** The property that says which of several shapes it is. */
export function tagOf(schema) {
	const [first] = schema.oneOf;
	const tag = Object.entries(first.properties ?? {}).find(
		([, property]) => property.const !== undefined,
	);
	if (!tag) throw new Error("A union has no tag");
	return tag[0];
}

export function kotlinProtocol(schema, surface) {
	const definitions = schema.$defs;
	const written = new Map();

	function type(property) {
		if (property.$ref) {
			const name = property.$ref.split("/").at(-1);
			const target = definitions[name];
			if (
				target.type === "integer" ||
				(target.type === "string" && !constants(target))
			)
				return type(target);
			write(name);
			return name;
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
				return "Boolean";
			case "integer":
				return property.maximum <= 0x7fffffff || property.enum ? "Int" : "Long";
			case "array":
				return `List<${type(property.items)}>`;
			case "object":
				return `Map<String, ${type(property.additionalProperties)}>`;
			default:
				throw new Error(`No Kotlin type for ${JSON.stringify(property)}`);
		}
	}

	/** What the other side may leave out. A value that is as if left out is not sent either. */
	function optional(kotlin) {
		if (kotlin.endsWith("?")) return `${kotlin} = null`;
		if (kotlin === "Int" || kotlin === "Long") return `${kotlin} = 0`;
		if (kotlin === "Boolean") return `${kotlin} = false`;
		if (kotlin.startsWith("List<")) return `${kotlin} = emptyList()`;
		return `${kotlin}? = null`;
	}

	/** No generated `toString` shows a value, so none reaches a log or a crash message. */
	function shape(name, object, tag, parent) {
		const required = new Set(object.required ?? []);
		const properties = Object.entries(object.properties ?? {})
			.filter(([key]) => key !== tag)
			.map(([key, property]) => {
				const kotlin = type(property);
				return `val ${key}: ${required.has(key) ? kotlin : optional(kotlin)}`;
			});
		const indent = parent ? "\t" : "";
		const base = parent ? ` : ${parent}` : "";
		if (properties.length === 0) return `${indent}data object ${name}${base}`;
		return `${indent}data class ${name}(\n${properties
			.map((property) => `${indent}\t${property},`)
			.join(
				"\n",
			)}\n${indent})${base} {\n${indent}\toverride fun toString() = "${name}"\n${indent}}`;
	}

	function union(name, definition) {
		const tag = tagOf(definition);
		const wanted = surface[name];
		const variants = definition.oneOf.map((variant) => [
			variant.properties[tag].const,
			variant,
		]);
		for (const variant of wanted ?? [])
			if (!variants.some(([constant]) => constant === variant))
				throw new Error(`${name} has no "${variant}"`);
		const chosen = variants.filter(
			([constant]) => !wanted || wanted.includes(constant),
		);
		const body = chosen.map(([constant, variant]) => {
			// Inside of the union its own name counts, and would hide a type that is called the same.
			const isTaken = JSON.stringify(definition).includes(
				`/${pascal(constant)}"`,
			);
			const variantName = pascal(constant) + (isTaken ? "Answer" : "");
			return `\t@Serializable\n\t@SerialName("${constant}")\n${shape(variantName, variant, tag, name)}`;
		});
		const annotation =
			tag === "type"
				? ""
				: `@OptIn(ExperimentalSerializationApi::class)\n@JsonClassDiscriminator("${tag}")\n`;
		return `${annotation}@Serializable\nsealed interface ${name} {\n${body.join("\n\n")}\n}`;
	}

	function write(name) {
		if (written.has(name)) return;
		written.set(name, "");
		const definition = definitions[name];
		const values = constants(definition);
		written.set(
			name,
			values
				? `@Serializable\nenum class ${name} {\n${values
						.map((value) => `\t@SerialName("${value}")\n\t${pascal(value)},`)
						.join("\n")}\n}`
				: definition.oneOf
					? union(name, definition)
					: `@Serializable\n${shape(name, definition)}`,
		);
	}

	ROOTS.forEach(write);
	const imports = ["SerialName", "Serializable"];
	const text = [...written]
		.sort(([a], [b]) => (a < b ? -1 : 1))
		.map(([, code]) => code)
		.join("\n\n");
	const lines = imports.map((one) => `import kotlinx.serialization.${one}`);
	if (text.includes("@JsonClassDiscriminator"))
		lines.unshift(
			"import kotlinx.serialization.ExperimentalSerializationApi",
			"import kotlinx.serialization.json.JsonClassDiscriminator",
		);
	return `// This file is generated. Do not edit.\npackage com.bittery.mobile.core.protocol\n\n${lines
		.sort()
		.join("\n")}\n\n${text}\n`;
}
