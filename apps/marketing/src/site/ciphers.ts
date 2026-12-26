import { createCipheriv, createHash } from "node:crypto";

// The ciphertext in the pictures is real: AES-256-GCM over an item. The key and the nonces are fixed here, so that every
// build looks the same.

const sha256 = (text: string) => createHash("sha256").update(text).digest();
const KEY = sha256("bento");

const encrypt = (title: string, password: string) => {
	const nonce = sha256(title + password).subarray(0, 12);
	const cipher = createCipheriv("aes-256-gcm", KEY, nonce);
	const item = JSON.stringify({ title, username: "lena-brandt", password });
	const sealed = [cipher.update(item), cipher.final(), cipher.getAuthTag()];
	return Buffer.concat(sealed)
		.toString("base64")
		.replace(/[+/=]/g, "")
		.slice(0, 30);
};
const long = (password: string, length: number) => {
	let text = "";
	for (let i = 0; text.length < length; i++)
		text += encrypt(`GitHub ${i}`, password);
	return text.slice(0, length);
};

/** The same three rows in the diagram and in the stolen copy. */
export const ROWS = {
	google: long("Wd4!hNz8-qRt6", 500),
	wolkenkiste: long("Yb4!nWs7-dKt2", 500),
	figma: long("Zt2-vKq9!bRs4", 500),
};
/** The passwords that travel across the server on the page about security. */
export const TRIP = ["kT7#mPq2-vLx9", "Wd4!hNz8-qRt6", "Pf9-cXk3!mVs7"].map(
	(password) => ({ password, cipher: long(password, 72) }),
);
export const IN_DATABASE = long("kT7#mPq2-vLx9", 900);
