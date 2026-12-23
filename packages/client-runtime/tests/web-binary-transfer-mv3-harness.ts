import type { ForegroundUploadOutcome } from "../src/web-binary-transfer-executor";
import { WebBinaryTransferExecutor } from "../src/web-binary-transfer-executor";

declare global {
	var startBinaryTransferUpload: (
		name: string,
		uploadUrl: string,
		body: number[],
		ciphertextSha256: string,
	) => Promise<void>;
	var abortBinaryTransferUpload: (
		name: string,
	) => Promise<ForegroundUploadOutcome>;
	var awaitBinaryTransferUpload: (
		name: string,
	) => Promise<ForegroundUploadOutcome>;
}

const uploads = new Map<
	string,
	{ transferId: string; finish: Promise<ForegroundUploadOutcome> }
>();
const executor = new WebBinaryTransferExecutor();

function started(name: string) {
	const upload = uploads.get(name);
	if (upload === undefined) throw new Error("upload was not started");
	return upload;
}

globalThis.startBinaryTransferUpload = async (
	name,
	uploadUrl,
	body,
	ciphertextSha256,
) => {
	const transferId = executor.beginForegroundUpload(
		"account-browser",
		"attachment-browser",
		`${uploadUrl}?transfer=${encodeURIComponent(name)}`,
		body.length,
	);
	await executor.writeForegroundUpload(transferId, new Uint8Array(body));
	uploads.set(name, {
		transferId,
		finish: executor.finishForegroundUpload(transferId, ciphertextSha256),
	});
};

globalThis.abortBinaryTransferUpload = async (name) => {
	const { transferId, finish } = started(name);
	await executor.abortForegroundUpload(transferId);
	return finish;
};

globalThis.awaitBinaryTransferUpload = (name) => started(name).finish;
