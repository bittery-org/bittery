import { afterEach, expect, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { KeyField } from "../components/key-input";

afterEach(cleanup);

const GROUPS = [2, 6, 6, 5, 5, 5];

function SecretKey() {
	const [value, setValue] = useState("");
	return (
		<I18nProvider>
			<KeyField
				label="Secret Key"
				prefix="A3-"
				groups={GROUPS}
				value={value}
				onChange={setValue}
			/>
		</I18nProvider>
	);
}

/** What stands in the field after somebody has written or pasted this, sign by sign. */
function write(text: string, atOnce = false) {
	cleanup();
	render(<SecretKey />);
	const input = screen.getByLabelText<HTMLInputElement>("Secret Key");
	for (const part of atOnce ? [text] : text)
		fireEvent.change(input, { target: { value: input.value + part } });
	return input.value;
}

test("a key groups itself, with or without the beginning that stands there already", () => {
	const key = "A3-7QKM2P-2XHT4D-R6WVB-3NYCF-7JGLZ";
	expect(write(key)).toBe(key);
	expect(write("a37qkm2p2xht4dr6wvb3nycf7jglz")).toBe(key);
	expect(write("7qkm2p2xht4dr6wvb3nycf7jglz")).toBe(key);
	expect(write("7QKM2P 2XHT4D R6WVB 3NYCF 7JGLZ", true)).toBe(key);
	// A key may go on like its own beginning, or like the one of the other key.
	expect(write("A7QKM2")).toBe("A3-A7QKM2");
	expect(write("RQKM2P")).toBe("A3-RQKM2P");
});

test("a key of another kind keeps its beginning", () => {
	expect(write("R1-4TNQ")).toBe("R1-4TNQ");
	expect(write("R1-4TNQ2K", true)).toBe("R1-4TNQ2K");
});

test("the field says how much is missing", () => {
	write("7QKM2P");
	expect(screen.getByText("21 characters to go")).toBeTruthy();
});
