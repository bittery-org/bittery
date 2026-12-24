import { useI18n } from "@bittery/i18n/react";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogHeader,
	DialogTitle,
	Problem,
	Spinner,
} from "@bittery/ui";
import { IconCamera } from "@bittery/ui/icons";
import { useEffect, useEffectEvent, useRef, useState } from "react";
import { loadCodeReader } from "./read-kit";

/** Between two looks at the picture, so that the page and the battery have some rest. */
const REST_MS = 120;

interface CodeScannerProps {
	/** Answers whether this was what somebody looks for. If not, the camera goes on. */
	onRead: (text: string) => Promise<boolean>;
	onClose: () => void;
}

/**
 * Looks for the code of a kit with the camera. Nothing of the picture is kept or sent. The camera is on
 * only while this dialog is open, and off as soon as a kit is found.
 */
export function CodeScanner(props: CodeScannerProps) {
	const { m } = useI18n();
	return (
		<Dialog open onOpenChange={(open) => !open && props.onClose()}>
			<DialogContent
				className="w-[min(26rem,100%-2rem)]"
				data-testid="code-scanner"
			>
				<DialogHeader>
					<DialogTitle>{m.kit_scan()}</DialogTitle>
				</DialogHeader>
				<Picture {...props} />
			</DialogContent>
		</Dialog>
	);
}

/** A part of its own, because the dialog mounts what is in it later than itself. */
function Picture({ onRead, onClose }: CodeScannerProps) {
	const { m } = useI18n();
	const video = useRef<HTMLVideoElement>(null);
	const [state, setState] = useState<"starting" | "on" | "refused" | "missing">(
		"starting",
	);
	const [isOther, setIsOther] = useState(false);
	const read = useEffectEvent(async (text: string) => {
		const isKit = await onRead(text);
		setIsOther(!isKit);
		return isKit;
	});
	const close = useEffectEvent(onClose);

	useEffect(() => {
		const left = new AbortController();
		const onHidden = () => document.hidden && close();
		document.addEventListener("visibilitychange", onHidden);
		scan(
			video.current as HTMLVideoElement,
			left.signal,
			(text) => read(text),
			() => setState("on"),
		).catch((error) => {
			if (left.signal.aborted) return;
			const isRefused = error?.name === "NotAllowedError";
			setState(isRefused ? "refused" : "missing");
		});
		return () => {
			left.abort();
			document.removeEventListener("visibilitychange", onHidden);
		};
	}, []);

	if (state === "refused" || state === "missing")
		return (
			<Problem
				sign={<IconCamera />}
				title={
					state === "refused"
						? m.kit_scan_refused_title()
						: m.kit_scan_missing_title()
				}
			>
				{state === "refused"
					? m.kit_scan_refused_text()
					: m.kit_scan_missing_text()}
			</Problem>
		);
	return (
		<>
			<div className="relative grid aspect-square place-items-center overflow-hidden rounded-in bg-well shadow-well">
				{state === "starting" && <Spinner className="size-5 text-ink-quiet" />}
				<video
					ref={video}
					playsInline
					muted
					className="absolute inset-0 size-full object-cover"
				/>
			</div>
			<DialogDescription role="status" className="pb-4 phone:ml-0">
				{isOther ? m.kit_scan_other() : m.kit_scan_text()}
			</DialogDescription>
		</>
	);
}

async function scan(
	video: HTMLVideoElement,
	left: AbortSignal,
	isWanted: (text: string) => Promise<boolean>,
	onStart: () => void,
): Promise<void> {
	// First what reads the picture, so that the camera is never on without it.
	const readCode = await loadCodeReader();
	left.throwIfAborted();
	const camera = await navigator.mediaDevices.getUserMedia({
		video: { facingMode: "environment", width: { ideal: 1280 } },
		audio: false,
	});
	const off = () => {
		for (const track of camera.getTracks()) track.stop();
		video.srcObject = null;
	};
	left.addEventListener("abort", off);
	try {
		left.throwIfAborted();
		video.srcObject = camera;
		await video.play();
		onStart();
		const canvas = document.createElement("canvas");
		const context = canvas.getContext("2d", { willReadFrequently: true });
		while (context && !left.aborted) {
			await new Promise((resolve) => setTimeout(resolve, REST_MS));
			const { videoWidth: width, videoHeight: height } = video;
			if (left.aborted || width === 0) continue;
			canvas.width = width;
			canvas.height = height;
			context.drawImage(video, 0, 0);
			const text = readCode(context.getImageData(0, 0, width, height));
			if (text !== null && (await isWanted(text))) return;
		}
	} finally {
		off();
	}
}
