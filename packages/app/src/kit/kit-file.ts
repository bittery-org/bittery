import type { EmergencyKit } from "@bittery/client-runtime/client";
import { formatDate } from "@bittery/i18n/format/browser";
import { m } from "@bittery/i18n/paraglide/messages";
import { LOGO_SIGN } from "@bittery/ui";
import type { PDFFont, PDFPage } from "pdf-lib";
import { saveFile } from "../items/save-file";
import { type CodeCells, codeOf, pathOf } from "./kit-code";
import { addressOnKit } from "./server-on-kit";

interface KitFile {
	kit: EmergencyKit;
	/** Whose kit it is. */
	name: string;
	/** What Core says about the kit in one line. Bittery reads it back from the code and from the file. */
	text: string | null;
}

/** In points. What is printed fits on A4 and on Letter, whichever paper lies in the printer. */
const A4 = [595.28, 841.89] as const;
const LETTER = [612, 792] as const;
const SIDE = 64;
const TOP = 64;
/** The code on the sheet, about four centimetres wide. */
const CODE = 116;

/** Where people print on Letter. Everybody else has A4. */
const PRINTS_ON_LETTER = /-(US|CA|MX|PH|CL|CO|VE)$/;
const paper = () => (PRINTS_ON_LETTER.test(navigator.language) ? LETTER : A4);

const madeOn = () =>
	m.kit_file_made({ date: formatDate(new Date(), { dateStyle: "long" }) });

/** Makes the file and answers whether it was saved. */
export async function downloadKit(file: KitFile): Promise<boolean> {
	const { bytes, name } = await makeKitFile(file);
	return saveFile(bytes, name);
}

/**
 * The Emergency Kit as a file. If what makes the PDF does not load, it comes as text: whoever loses
 * these keys loses the way back in.
 */
export async function makeKitFile(
	file: KitFile,
): Promise<{ bytes: Uint8Array<ArrayBuffer>; name: string }> {
	const name = m.kit_file_name();
	try {
		return { bytes: await printKit(file), name: `${name}.pdf` };
	} catch {
		return {
			bytes: new TextEncoder().encode(writeKit(file)),
			name: `${name}.txt`,
		};
	}
}

const entriesOf = ({ secretKey, recoveryKey }: EmergencyKit) => [
	...(secretKey
		? [
				{
					label: m.kit_secret_key(),
					key: secretKey,
					use: m.kit_file_secret_key(),
				},
			]
		: []),
	...(recoveryKey
		? [
				{
					label: m.kit_recovery_key(),
					key: recoveryKey,
					use: m.kit_file_recovery_key(),
				},
			]
		: []),
];

const adviceOf = (hasCode: boolean) => [
	m.kit_file_keep(),
	m.kit_file_danger(),
	m.kit_file_lost(),
	...(hasCode ? [m.kit_file_code()] : []),
];

function writeKit({ kit, name, text }: KitFile): string {
	return [
		`Bittery – ${m.kit()}`,
		"",
		...(name === kit.email ? [] : [name]),
		kit.email,
		addressOnKit(kit.serverUrl),
		madeOn(),
		"",
		...entriesOf(kit).flatMap(({ label, key, use }) => [
			`${label}: ${key}`,
			use,
			"",
		]),
		`${m.kit_file_password()}: ______________________________`,
		m.kit_file_password_use(),
		"",
		...adviceOf(false),
		"",
		...(text ? [text, ""] : []),
	].join("\n");
}

async function printKit({
	kit,
	name,
	text,
}: KitFile): Promise<Uint8Array<ArrayBuffer>> {
	const { PDFDocument, StandardFonts, grayscale } = await import("pdf-lib");
	const document = await PDFDocument.create();
	document.setTitle(m.kit());
	if (text) document.setKeywords([text]);
	// Without the code the sheet is still worth printing.
	const code = text && (await codeOf(text).catch(() => null));
	const page = document.addPage([...paper()]);
	const [regular, bold, mono] = await Promise.all([
		document.embedFont(StandardFonts.Helvetica),
		document.embedFont(StandardFonts.HelveticaBold),
		document.embedFont(StandardFonts.CourierBold),
	]);
	const black = grayscale(0);
	const gray = grayscale(0.32);
	const width = page.getWidth() - 2 * SIDE;
	let y = page.getHeight() - TOP;

	const write = (
		text: string,
		{
			font = regular,
			size = 10.5,
			line,
			color = black,
			x = SIDE,
			room = width,
		}: {
			font?: PDFFont;
			size?: number;
			/** From one line to the next. */
			line?: number;
			color?: typeof black;
			x?: number;
			room?: number;
		} = {},
	) => {
		for (const part of wrap(text, font, size, room)) {
			page.drawText(part, { x, y: y - size, size, font, color });
			y -= line ?? size * 1.45;
		}
	};

	const sign = 34;
	page.drawSvgPath(LOGO_SIGN.path, {
		x: SIDE,
		y,
		scale: sign / LOGO_SIGN.height,
		color: black,
	});
	y -= 6;
	write(m.kit(), { font: bold, size: 22, x: SIDE + sign, line: sign - 6 });
	y -= 14;
	const server = addressOnKit(kit.serverUrl);
	if (
		name !== kit.email &&
		canWrite(name, regular) &&
		regular.widthOfTextAtSize(name, 11) <= width
	)
		write(name, { size: 11, color: gray });
	// The login must be readable even on a printout without the code. An address the
	// PDF font cannot represent is kept intact by makeKitFile's text fallback.
	for (const line of [kit.email, server, madeOn()])
		write(line, { size: 11, color: gray });
	y -= 22;

	for (const { label, key, use } of entriesOf(kit)) {
		const lines = breakKey(key, mono, 17, width - 36);
		const height = 44 + lines.length * 25 + 26;
		frame(page, { y: y - height, width, height, color: grayscale(0.55) });
		y -= 16;
		write(label, { font: bold, size: 12, x: SIDE + 18, line: 24 });
		for (const line of lines)
			write(line, { font: mono, size: 17, x: SIDE + 18, line: 25 });
		y -= 3;
		write(use, { size: 10, color: gray, x: SIDE + 18, room: width - 36 });
		y -= 32;
	}

	write(m.kit_file_password(), { font: bold, size: 12, line: 18 });
	write(m.kit_file_password_use(), { size: 10, color: gray });
	y -= 26;
	page.drawLine({
		start: { x: SIDE, y },
		end: { x: SIDE + width, y },
		thickness: 0.8,
		color: gray,
	});
	y -= 26;
	if (code) drawCode(page, code, { y, color: black });
	for (const line of adviceOf(Boolean(code))) {
		write(line, { size: 10.5, room: width - (code ? CODE + 28 : 0) });
		y -= 7;
	}
	return new Uint8Array(await document.save());
}

/** The fonts that every reader brings along only know Western letters. */
function canWrite(text: string, font: PDFFont): boolean {
	const known = new Set(font.getCharacterSet());
	return [...text].every((sign) => known.has(sign.codePointAt(0) ?? 0));
}

function wrap(text: string, font: PDFFont, size: number, room: number) {
	const lines: string[] = [];
	for (const word of text.split(" ")) {
		const longer = lines.length > 0 ? `${lines.at(-1)} ${word}` : word;
		if (lines.length > 0 && font.widthOfTextAtSize(longer, size) <= room)
			lines[lines.length - 1] = longer;
		else lines.push(word);
	}
	return lines;
}

/** Only between two groups, and the hyphen stays at the end of the line. */
function breakKey(key: string, font: PDFFont, size: number, room: number) {
	return wrap(key.replaceAll("-", "- "), font, size, room).map((line) =>
		line.replaceAll("- ", "-"),
	);
}

/** In the lower right corner of what is printed, where nothing is written by hand. */
function drawCode(
	page: PDFPage,
	cells: CodeCells,
	{ y, color }: { y: number; color: Color },
) {
	page.drawSvgPath(pathOf(cells), {
		x: page.getWidth() - SIDE - CODE,
		y,
		scale: CODE / cells.length,
		color,
	});
}

type Color = ReturnType<typeof import("pdf-lib").grayscale>;

function frame(
	page: PDFPage,
	{
		y,
		width,
		height,
		color,
	}: {
		y: number;
		width: number;
		height: number;
		color: Color;
	},
) {
	const r = 12;
	page.drawSvgPath(
		`M ${r} 0 H ${width - r} Q ${width} 0 ${width} ${r} V ${height - r} Q ${width} ${height} ${width - r} ${height} H ${r} Q 0 ${height} 0 ${height - r} V ${r} Q 0 0 ${r} 0 Z`,
		{ x: SIDE, y: y + height, borderColor: color, borderWidth: 1 },
	);
}
