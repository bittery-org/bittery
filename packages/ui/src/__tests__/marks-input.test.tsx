import { afterEach, expect, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
} from "@testing-library/react";
import { useState } from "react";
import { MarksInput } from "../components/marks-input";

afterEach(cleanup);

function Form() {
	const [values, setValues] = useState<string[]>([]);
	const [text, setText] = useState("");
	return (
		<I18nProvider>
			<MarksInput
				aria-label="People"
				values={values}
				onRemove={(value) => setValues(values.filter((each) => each !== value))}
				removeLabel={(value) => `Remove ${value}`}
				text={text}
				onTextChange={setText}
				onTake={(written) => {
					setValues([...values, written.trim()]);
					setText("");
				}}
				isList={() => false}
			/>
			<button type="button">Below</button>
		</I18nProvider>
	);
}

const mark = () => screen.queryByRole("button", { name: "Remove lisa" });

test("a click on something below arrives before the new mark moves it", async () => {
	render(<Form />);
	const field = screen.getByLabelText("People");
	const below = screen.getByRole("button", { name: "Below" });
	fireEvent.change(field, { target: { value: "lisa" } });

	fireEvent.mouseDown(below);
	fireEvent.blur(field);
	expect(mark()).toBeNull();
	fireEvent.mouseUp(below);
	await waitFor(() => expect(mark()).not.toBeNull());
});

test("whoever leaves with the keyboard sees the mark at once", () => {
	render(<Form />);
	const field = screen.getByLabelText("People");
	fireEvent.change(field, { target: { value: "lisa" } });
	fireEvent.blur(field);
	expect(mark()).not.toBeNull();
});
