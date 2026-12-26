import type {
	ItemDraftField,
	RuntimeErrorCode,
	TeamPageProblem,
} from "../../generated/runtime-protocol/contract";

/**
 * The one seam every host substitutes: a Worker channel on Web, a Tauri bridge on Desktop,
 * an MV3 port in the Extension. It carries strings, and the file of an
 * upload or a download next to them.
 */
export interface RuntimeTransport {
	request(
		requestId: string,
		requestJson: string,
		options?: { signal?: AbortSignal; file?: Blob },
	): Promise<{ json: string; file?: Blob }>;
	observe(
		observationId: string,
		requestJson: string,
		listener: (projectionJson: string) => void,
		options?: {
			signal?: AbortSignal;
			onError?: (error: unknown) => void;
		},
	): Promise<void>;
	unobserve(observationId: string): Promise<void>;
	close(): Promise<void>;
}

/**
 * A failed Runtime request or observation. `code` is the semantic outcome the UI branches
 * on. `detail` is Rust diagnostic text: it stays off `message` so no host can render it to
 * a person by accident.
 */
export class RuntimeRequestError extends Error {
	readonly code: RuntimeErrorCode;
	readonly detail: string;
	readonly teamPageProblem?: TeamPageProblem;

	constructor(
		code: RuntimeErrorCode,
		detail: string,
		teamPageProblem?: TeamPageProblem,
	) {
		super(`The Runtime rejected the call: ${code}`);
		this.name = "RuntimeRequestError";
		this.code = code;
		this.detail = detail;
		if (teamPageProblem !== undefined) this.teamPageProblem = teamPageProblem;
	}
}

/** A line of a form cannot be right. Nothing was saved, so the form stays open and shows it there. */
export class ItemDraftRefused extends Error {
	readonly field: ItemDraftField;

	constructor(field: ItemDraftField) {
		super("A line of the form cannot be saved like this.");
		this.name = "ItemDraftRefused";
		this.field = field;
	}
}

/**
 * Classifies a transport rejection. The transport's own failures are not Runtime outcomes,
 * so only its two declared codes and the Runtime's storage-unavailable startup failure map
 * across; anything else is a defect, not a semantic answer.
 */
export function transportErrorCode(error: unknown): RuntimeErrorCode {
	if (error instanceof RuntimeRequestError) return error.code;
	const code = (error as { code?: unknown } | null)?.code;
	if (code === "closed") return "RUNTIME_CLOSED";
	if (code === "cancelled") return "CANCELLED";
	if (code === "STORAGE_UNAVAILABLE") return "STORAGE_UNAVAILABLE";
	return "INVARIANT_VIOLATION";
}
