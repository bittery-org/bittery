import type { EmergencyKit } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { announce, Question } from "@bittery/ui";
import { type ReactNode, useRef, useState } from "react";
import { useAccountServer } from "../outside/account-server";
import { CodeScanner } from "./code-scanner";
import type { KeyName } from "./kit-sheet";
import { textInKitFile } from "./read-kit";
import { serverOnKit } from "./server-on-kit";

/** What of a kit does not fit the sign-in, and the one key that was asked for. */
interface OtherKit {
	key: string;
	email?: string;
	server?: string;
}

/**
 * Reads the key that is asked for from the sheet, with the camera or from its file. The other key on the
 * sheet is not kept. If the kit names another Server or address than the person did, Bittery says so and
 * waits for an answer before it uses the key.
 */
export function useKitReader({
	asked,
	email,
	onKey,
	onProblem,
}: {
	asked: KeyName;
	/** The address that somebody signs in with. */
	email: string;
	onKey: (key: string) => void;
	onProblem: (problem: string) => void;
}): {
	chooseFile: () => void;
	readFile: (file: File) => void;
	scan: () => void;
	isReading: boolean;
	/** Has to be on the page: the camera, the question and the field for a file. */
	layers: ReactNode;
} {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { url } = useAccountServer();
	const input = useRef<HTMLInputElement>(null);
	const [isScanning, setIsScanning] = useState(false);
	const [isReading, setIsReading] = useState(false);
	const [other, setOther] = useState<OtherKit | null>(null);

	const use = (key: string) => {
		onKey(key);
		announce(m.kit_read_done());
	};
	const take = (kit: EmergencyKit) => {
		const key = kit[asked];
		if (!key)
			return onProblem(
				asked === "secretKey"
					? m.kit_read_no_secret()
					: m.kit_read_no_recovery(),
			);
		const isOtherEmail = kit.email !== email.trim().toLowerCase();
		const isOtherServer = serverOnKit(kit.serverUrl) !== serverOnKit(url);
		if (!isOtherEmail && !isOtherServer) return use(key);
		setOther({
			key,
			email: isOtherEmail ? kit.email : undefined,
			server: isOtherServer ? serverOnKit(kit.serverUrl) : undefined,
		});
	};

	const readFile = async (file: File) => {
		setIsReading(true);
		try {
			const text = await textInKitFile(file);
			const kit = text && (await runtime.readEmergencyKit(text));
			if (kit) take(kit);
			else onProblem(m.kit_read_no_kit());
		} catch {
			onProblem(m.kit_read_no_kit());
		} finally {
			setIsReading(false);
		}
	};
	const readCode = async (text: string) => {
		const kit = await runtime.readEmergencyKit(text);
		if (!kit) return false;
		setIsScanning(false);
		take(kit);
		return true;
	};

	return {
		chooseFile: () => input.current?.click(),
		readFile: (file) => void readFile(file),
		scan: () => setIsScanning(true),
		isReading,
		layers: (
			<>
				<input
					ref={input}
					type="file"
					accept=".pdf,.txt,application/pdf,text/plain"
					hidden
					data-testid="kit-file"
					onChange={({ currentTarget }) => {
						const file = currentTarget.files?.[0];
						currentTarget.value = "";
						if (file) void readFile(file);
					}}
				/>
				{isScanning && (
					<CodeScanner onRead={readCode} onClose={() => setIsScanning(false)} />
				)}
				<Question
					open={other !== null}
					onOpenChange={(open) => !open && setOther(null)}
					testId="other-kit"
					title={
						other?.server
							? m.kit_other_server_title()
							: m.kit_other_email_title()
					}
					description={[
						other?.server &&
							m.kit_other_server_text({
								kit: other.server,
								here: serverOnKit(url),
							}),
						other?.email &&
							m.kit_other_email_text({ kit: other.email, here: email }),
					]
						.filter(Boolean)
						.join(" ")}
					cancelLabel={m.cancel()}
					confirmLabel={m.kit_other_use()}
					onConfirm={() => other && use(other.key)}
				/>
			</>
		),
	};
}
