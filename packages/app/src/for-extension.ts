/** The parts that the small window of the Extension shows in its own frame. */
export { wayOf } from "./account/biometrics";
export { LogOutQuestion } from "./account/log-out-question";
export { labelOf, OtherAccounts } from "./account/other-accounts";
export { NewAddressNotice } from "./door/new-address-notice";
export {
	LeaveQuestions,
	useChangeLoss,
	useLeave,
	useNewItemLoss,
} from "./frame/leaving";
export { NothingHereYet, OfflineLine, useHasNothingYet } from "./frame/offline";
export { useCopyKeys } from "./frame/use-copy-keys";
export { latestFirst } from "./items/arrange";
export { CodeRing } from "./items/code-ring";
export { CopyClock } from "./items/copy-clock";
export {
	goOnAfter,
	type LastCopied,
	lastCopied,
	placeOf,
	useCopy,
	useNextStep,
	whenCopied,
} from "./items/copying";
export { draftOf, newDraft } from "./items/entry/draft";
export { EntryForm } from "./items/entry/entry-form";
export { useDropDraft, useKeptForm } from "./items/entry/kept-draft";
export { MadeEarlier, useMadePasswords } from "./items/entry/made-passwords";
export {
	Quality,
	RecipeFields,
	usePasswordMaker,
} from "./items/entry/password-maker";
export { type ItemChange, useEntryForm } from "./items/entry/use-entry-form";
export type { Writing } from "./items/entry/writing";
export { kindName } from "./items/item-kind";
export { ItemTile } from "./items/item-tile";
export { ItemValues, showLabel } from "./items/item-values";
export { type Item, ItemsProvider, useItems } from "./items/items-provider";
export { noteItemUsed } from "./items/note-use";
export { useOneTimeCode, useWithCodeKey } from "./items/one-time-code";
export { QuickCopies } from "./items/quick-copy";
export { accountOf, type Step, stepLabel, stepsOf } from "./items/steps";
export { useItemEditor } from "./items/use-item-editor";
export { websiteOf } from "./items/website";
export { hasOnlyKeySigns, isComplete, SECRET_KEY } from "./kit/keys";
export { useAttempt } from "./outside/use-attempt";
export { pauseAfter, usePause } from "./outside/use-pause";
export { type Platform, PlatformProvider, usePlatform } from "./platform";
export { useAcceptItem } from "./runtime/use-accept-item";
export {
	useDeleteItem,
	useMoveItem,
	useRestoreItem,
} from "./runtime/use-runtime-item-mutations";
export { ItemSearch, readShortForm } from "./search/find-items";
export { SettingLine } from "./settings/setting-line";
export {
	ColorsChoice,
	LanguageLine,
	LockLine,
} from "./settings/this-device";
export { TellLanguage } from "./start/tell-language";
export { VaultSign } from "./vaults/vault-look";
