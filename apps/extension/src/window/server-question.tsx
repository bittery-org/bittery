/**
 * A server wants to know who somebody is before it shows its page. The question stands in the window,
 * because there is no page yet. Whoever closes the window answers the browser instead.
 */

import type { LoginForPage } from "@bittery/client-runtime/client";
import {
	Button,
	Chooser,
	ChosenField,
	cn,
	Field,
	Input,
	SecretInput,
	Switch,
	Tile,
} from "@bittery/ui";
import { IconGlobe } from "@bittery/ui/icons";
import {
	type FormEvent,
	type ReactNode,
	useEffect,
	useId,
	useRef,
	useState,
} from "react";
import { useI18n } from "@/providers/i18n-provider";
import {
	type FromServerWindow,
	SERVER_WINDOW_PORT,
	type ServerQuestion,
	type ToServerWindow,
} from "@/runtime/server-messages";
import { connectToRuntime } from "@/runtime/wake";
import { useIsReadable } from "./app";
import { NoEncryption } from "./warnings";

export interface OpenServerQuestion {
	question: ServerQuestion;
	answer(answer: FromServerWindow): void;
}

/** `null` when no server asks, and the window shows what it always shows. */
export async function openServerQuestion(): Promise<OpenServerQuestion | null> {
	const port = await connectToRuntime(SERVER_WINDOW_PORT);
	return new Promise((resolve) => {
		port.onMessage.addListener((message: ToServerWindow) => {
			if (message.type === "over") return window.close();
			if (message.type === "idle") {
				port.disconnect();
				return resolve(null);
			}
			port.onDisconnect.addListener(() => window.close());
			if (message.type !== "asked") return;
			const { question } = message;
			resolve({ question, answer: (answer) => port.postMessage(answer) });
		});
		port.onDisconnect.addListener(() => resolve(null));
		port.postMessage({ type: "open" } satisfies FromServerWindow);
	});
}

export function ServerQuestionPage({ question, answer }: OpenServerQuestion) {
	switch (question.type) {
		case "choose":
			return <Choose {...question} onAnswer={answer} />;
		case "new":
			return <New {...question} onAnswer={answer} />;
		case "refused":
			return <Refused {...question} onAnswer={answer} />;
	}
}

type Props<Type> = Extract<ServerQuestion, { type: Type }> & {
	onAnswer: (answer: FromServerWindow) => void;
};

function Choose({ logins, onAnswer, ...about }: Props<"choose">) {
	const { m } = useI18n();
	const [chosen, setChosen] = useState(0);
	const [byItself, setByItself] = useState(false);
	const options = logins.map((login, at) => ({
		value: String(at),
		label: login.userName || login.title,
		note: noteOf(login, logins),
	}));
	return (
		<Card
			{...about}
			title={m.server_title()}
			text={m.server_text()}
			action={m.server_sign_in()}
			// Without encryption nothing is suggested.
			isSuggested={about.hasEncryption}
			onAct={() => onAnswer({ type: "choose", login: chosen, byItself })}
			onAnswer={onAnswer}
		>
			<Field label={m.server_login()}>
				<Chooser
					title={m.server_login()}
					ask={m.server_login()}
					options={options}
					value={String(chosen)}
					onChoose={(value) => setChosen(Number(value))}
					trigger={
						<ChosenField label={m.server_login()} choice={options[chosen]} />
					}
				/>
			</Field>
			{about.hasEncryption && (
				<Option
					label={m.server_by_itself()}
					isOn={byItself}
					onChange={setByItself}
				/>
			)}
		</Card>
	);
}

const noteOf = (login: LoginForPage, all: readonly LoginForPage[]) =>
	all.some(
		(it) =>
			it !== login &&
			it.userName === login.userName &&
			it.vaultName === login.vaultName,
	)
		? `${login.vaultName} · ${login.title}`
		: login.vaultName;

function New({ places, suggested, refused, onAnswer, ...about }: Props<"new">) {
	const { m } = useI18n();
	const [username, setUsername] = useState(refused?.userName ?? "");
	const [password, setPassword] = useState("");
	const [saves, setSaves] = useState(refused?.saves ?? places.length > 0);
	const [place, setPlace] = useState(refused?.place ?? suggested);
	const options = places.map(({ name, people }, at) => ({
		value: String(at),
		label: name,
		note: people === 1 ? m.vault_only_you() : m.vault_people({ count: people }),
	}));
	return (
		<Card
			{...about}
			title={m.server_title()}
			text={refused ? m.server_refused_new() : m.server_text()}
			isAlert={refused !== null}
			action={m.server_sign_in()}
			isSuggested
			isReady={username !== "" && password !== ""}
			onAct={() => onAnswer({ type: "new", username, password, saves, place })}
			onAnswer={onAnswer}
		>
			<Field label={m.item_step_username()}>
				<Input
					name="username"
					autoFocus={refused === null}
					autoComplete="off"
					spellCheck={false}
					value={username}
					onValueChange={setUsername}
				/>
			</Field>
			<Field label={m.item_step_password()}>
				<SecretInput
					name="password"
					autoFocus={refused !== null}
					autoComplete="off"
					value={password}
					onValueChange={setPassword}
				/>
			</Field>
			{places.length > 0 && (
				<>
					<Option label={m.server_save()} isOn={saves} onChange={setSaves} />
					{saves && (
						<Field label={m.vault()}>
							<Chooser
								title={m.vault()}
								ask={m.save_where()}
								options={options}
								value={String(place)}
								onChoose={(value) => setPlace(Number(value))}
								trigger={
									<ChosenField label={m.vault()} choice={options[place]} />
								}
							/>
						</Field>
					)}
				</>
			)}
		</Card>
	);
}

function Refused({ login, onAnswer, ...about }: Props<"refused">) {
	const { m } = useI18n();
	const [password, setPassword] = useState("");
	const name = login.userName || login.title;
	return (
		<Card
			{...about}
			title={m.server_refused_title()}
			text={m.server_refused_text({ name })}
			isAlert
			action={login.canAddAddress ? m.server_correct() : null}
			isSuggested
			isReady={password !== ""}
			onAct={() => onAnswer({ type: "correct", password })}
			onAnswer={onAnswer}
		>
			{login.canAddAddress && (
				<Field label={m.server_new_password()}>
					<SecretInput
						name="password"
						autoFocus
						autoComplete="off"
						value={password}
						onValueChange={setPassword}
					/>
				</Field>
			)}
		</Card>
	);
}

function Card({
	host,
	realm,
	hasEncryption,
	title,
	text,
	isAlert = false,
	action,
	isSuggested,
	isReady = true,
	onAct,
	onAnswer,
	children,
}: {
	host: string;
	realm: string;
	hasEncryption: boolean;
	title: string;
	text: string;
	isAlert?: boolean;
	/** `null` when there is nothing to do here. */
	action: string | null;
	isSuggested: boolean;
	isReady?: boolean;
	onAct: () => void;
	onAnswer: (answer: FromServerWindow) => void;
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const isReadable = useIsReadable();
	const [isBusy, setIsBusy] = useState(false);
	const button = useRef<HTMLButtonElement>(null);
	useEffect(() => {
		if (isReadable && isReady && document.activeElement === document.body)
			button.current?.focus();
	}, [isReadable, isReady]);
	const submit = (event: FormEvent) => {
		event.preventDefault();
		if (isBusy || !isReadable || !isReady || action === null) return;
		setIsBusy(true);
		onAct();
	};
	return (
		<form
			onSubmit={submit}
			data-testid="server-question"
			className="flex flex-col gap-3 p-4"
		>
			<header className="flex items-center gap-3">
				<Tile name={host} sign={<IconGlobe />} />
				<div className="min-w-0">
					<h1 className="font-strong text-value">{title}</h1>
					<p className="break-all text-ink-soft text-small">{host}</p>
				</div>
			</header>
			<p
				role={isAlert ? "alert" : undefined}
				className={cn("text-small", !isAlert && "text-ink-soft")}
			>
				{text}
			</p>
			{realm && (
				<p className="-mt-2 truncate text-ink-quiet text-small">
					{m.server_realm({ realm })}
				</p>
			)}
			{!hasEncryption && <NoEncryption />}
			{children}
			<footer className="flex items-center gap-1">
				<Button
					variant="quiet"
					size="big"
					className="mr-auto -ml-3"
					onClick={() => onAnswer({ type: "browser" })}
				>
					{m.server_in_browser()}
				</Button>
				{action !== null && (
					<Button
						type="submit"
						variant={isSuggested ? "main" : "normal"}
						size="big"
						ref={button}
						disabled={isBusy || !isReadable || !isReady}
					>
						{action}
					</Button>
				)}
			</footer>
		</form>
	);
}

function Option({
	label,
	isOn,
	onChange,
}: {
	label: string;
	isOn: boolean;
	onChange: (isOn: boolean) => void;
}) {
	const id = useId();
	return (
		<label
			htmlFor={id}
			className="flex min-h-8 items-center justify-between gap-3 text-small"
		>
			{label}
			<Switch id={id} checked={isOn} onCheckedChange={onChange} />
		</label>
	);
}
