import { readFile } from "node:fs/promises";

/** What both phones ask for. Each names beside its own generator what only that one needs. */
const REQUESTS = [
	"acceptMyTeamInvitation",
	"appLeft",
	"biometricAvailability",
	"cancelTeamInvitation",
	"changeCredentials",
	"changeName",
	"checkEmergencyKit",
	"checkItemDraft",
	"chooseVersion",
	"confirmVaultKey",
	"confirmVaultMembers",
	"convertVaultType",
	"countPasswordsSeen",
	"countTwins",
	"countVaultItems",
	"createItem",
	"createPhonePasskey",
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
	"dropDraft",
	"duplicateItem",
	"enableTravelMode",
	"fillIn",
	"findLogins",
	"findPhonePasskeyPlaces",
	"findPhonePasskeys",
	"confirmServerKey",
	"findServer",
	"giveAccess",
	"hideFormerMember",
	"inspectLocalData",
	"itemTotp",
	"keepDraft",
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
	"prepareRecovery",
	"quickUnlock",
	"quickUnlockAccounts",
	"ratePassword",
	"readCurrentUser",
	"readServerRoutes",
	"inspectServerRoute",
	"changeServerRoute",
	"readDeviceSessions",
	"readDraft",
	"readEmergencyKit",
	"readServerCode",
	"readItemValue",
	"readKeyWords",
	"readMadePasswords",
	"readSecretKeyHint",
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
	"saveNewerItems",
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
	"setWebsiteIcons",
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
	"usePhonePasskey",
	"verifyRecovery",
	"writeEmergencyKit",
];

/** What both phones observe. */
const OBSERVED = [
	"itemList",
	"itemPlaces",
	"openItem",
	"passwordReport",
	"runtimeStatus",
	"travelMode",
	"writableVaultCatalog",
];

/** What a phone needs of the protocol. Only that is written for it. */
export const mobileSurface = ({ requests }) => ({
	ObservationRequest: OBSERVED,
	RuntimeProjection: OBSERVED,
	RuntimeRequest: [...REQUESTS, ...requests],
});

/**
 * The protocol without what only the native apps ask for. Core marks those shapes with `x-mobile`, and a
 * build without its `mobile` feature does not know them. What nobody else uses goes with them.
 */
export function withoutMobile(schema) {
	const kept = new Map();
	const keep = (value) => {
		for (const [, name] of JSON.stringify(value).matchAll(
			/"#\/\$defs\/(\w+)"/g,
		)) {
			if (kept.has(name)) continue;
			const definition = { ...schema.$defs[name] };
			const { oneOf, properties } = definition;
			if (oneOf) definition.oneOf = oneOf.filter((one) => !one["x-mobile"]);
			if (properties)
				definition.properties = Object.fromEntries(
					Object.entries(properties).filter(([, one]) => !one["x-mobile"]),
				);
			kept.set(name, definition);
			keep(kept.get(name));
		}
	};
	keep(schema.properties);
	return {
		...schema,
		$defs: Object.fromEntries(
			Object.keys(schema.$defs)
				.filter((name) => kept.has(name))
				.map((name) => [name, kept.get(name)]),
		),
	};
}

const answers = JSON.parse(
	await readFile(new URL("answers.json", import.meta.url), "utf8"),
);

/**
 * What an app asks, together with every answer that can come to it. Nobody has to name them, and so nobody
 * forgets one. A test in Core compares the table with what the Runtime really answers.
 */
export function withAnswers(surface, table = answers) {
	const answersTo = (request) => {
		if (!table[request]) throw new Error(`answers.json has no "${request}"`);
		return table[request];
	};
	return {
		...surface,
		RuntimeResponse: [
			...new Set(surface.RuntimeRequest.flatMap(answersTo)),
		].sort(),
	};
}
