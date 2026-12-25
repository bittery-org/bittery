import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeAccountIdentity,
	useRuntimeClient,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Conversation, QuestionPoints } from "@bittery/ui";
import { IconMessage, IconPasskey, IconVault } from "@bittery/ui/icons";
import { createContext, type ReactNode, useContext, useState } from "react";
import { useToast } from "../frame/messages";
import { firstNameOf, hostOf } from "./people";
import { useRefusedKeys } from "./remembered-here";

interface Talk {
	/** Every talk begins from the start. */
	id: string;
	vault: RuntimeVaultOption;
	/** The key that the person is asked about. Another one could come while they are on the phone. */
	keyId: string;
	answer: (isConfirmed: boolean) => void;
}

const TalkContext = createContext<
	((vault: RuntimeVaultOption) => Promise<boolean>) | null
>(null);

/** Asks the person about a new key that Bittery could not check. Answers whether the Vault can be used. */
export function useVaultKeyTalk() {
	const ask = useContext(TalkContext);
	if (!ask) throw new Error("A page needs a VaultKeyTalkProvider above it.");
	return ask;
}

export function VaultKeyTalkProvider({ children }: { children: ReactNode }) {
	const [talk, setTalk] = useState<Talk | null>(null);
	const [isOpen, setIsOpen] = useState(false);
	const ask = (vault: RuntimeVaultOption) =>
		new Promise<boolean>((resolve) => {
			const keyId = vault.unconfirmedKeyId;
			if (keyId === null) return resolve(true);
			setTalk({ id: crypto.randomUUID(), vault, keyId, answer: resolve });
			setIsOpen(true);
		});
	return (
		<TalkContext.Provider value={ask}>
			{children}
			{talk && (
				<KeyConversation
					key={talk.id}
					talk={talk}
					isOpen={isOpen}
					onEnd={(isConfirmed) => {
						setIsOpen(false);
						talk.answer(isConfirmed);
					}}
				/>
			)}
		</TalkContext.Provider>
	);
}

function KeyConversation({
	talk: { vault, keyId },
	isOpen,
	onEnd,
}: {
	talk: Talk;
	isOpen: boolean;
	onEnd: (isConfirmed: boolean) => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const me = useRuntimeAccountIdentity();
	const { refuse, accept } = useRefusedKeys();
	const host = hostOf(vault);
	const [isRefused, setIsRefused] = useState(false);
	const [isConfirming, setIsConfirming] = useState(false);
	const name = host && firstNameOf(host);
	const vaultName = vault.name;
	const isOwn = vault.isKeyNotMadeByYou;

	const confirm = async () => {
		setIsConfirming(true);
		try {
			await runtime.confirmVaultKey({
				accountId: vault.accountId,
				vaultId: vault.id,
				keyId,
			});
			accept(keyId);
			toast(m.key_talk_confirmed({ vault: vaultName }));
			onEnd(true);
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsConfirming(false);
		}
	};
	const close = () => {
		setIsRefused(false);
		onEnd(false);
	};
	const shared = {
		open: isOpen,
		onOpenChange: (open: boolean) => !open && close(),
		people: [me?.name ?? "", host ?? "?"] as const,
		testId: "vault-key-talk",
	};
	if (isRefused)
		return (
			<Conversation
				{...shared}
				state="wrong"
				title={m.key_talk_refused_title()}
				end={
					<Button variant="main" onClick={close}>
						{m.understood()}
					</Button>
				}
			>
				{isOwn
					? m.key_own_refused_text()
					: m.key_talk_refused_text({ vault: vaultName })}
				<div className="mt-3.5 text-ink">
					<QuestionPoints
						points={[
							isOwn
								? {
										sign: <IconVault />,
										title: m.key_own_new_vault(),
										text: m.key_own_new_vault_text(),
									}
								: {
										sign: <IconMessage />,
										title: name
											? m.key_talk_tell({ name })
											: m.key_talk_tell_somebody(),
										text: name
											? m.key_talk_tell_text({ name })
											: m.key_talk_tell_text_somebody(),
									},
						]}
					/>
				</div>
			</Conversation>
		);
	return (
		<Conversation
			{...shared}
			sign={<IconPasskey />}
			title={
				isOwn
					? m.key_own_title({ vault: vaultName })
					: name
						? m.key_talk_title({ name })
						: m.key_talk_title_somebody()
			}
			answers={[
				{
					value: "yes",
					label: isOwn
						? m.key_own_yes()
						: name
							? m.key_talk_yes({ name })
							: m.key_talk_yes_somebody(),
				},
				{
					value: "no",
					label: isOwn
						? m.key_own_no()
						: name
							? m.key_talk_no({ name })
							: m.key_talk_no_somebody(),
				},
			]}
			onAnswer={(answer) => {
				if (isConfirming) return;
				if (answer === "yes") return void confirm();
				refuse(keyId);
				setIsRefused(true);
			}}
			end={<Button onClick={close}>{m.later()}</Button>}
		>
			{isOwn
				? m.key_own_text({ vault: vaultName })
				: name
					? m.key_talk_text({ vault: vaultName, name })
					: m.key_talk_text_somebody({ vault: vaultName })}
		</Conversation>
	);
}
