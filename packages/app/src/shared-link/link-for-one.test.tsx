import { afterEach, expect, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import { LinkForOne } from "./link-for-one";

Object.assign(globalThis, {
	Event: window.Event,
	CustomEvent: window.CustomEvent,
	NodeFilter: (window as unknown as { NodeFilter: unknown }).NodeFilter,
});
afterEach(cleanup);

const field = () => screen.getByRole<HTMLInputElement>("textbox");
const write = (value: string) =>
	fireEvent.change(field(), { target: { value } });
const submit = () =>
	act(async () => {
		fireEvent.submit(document.querySelector("form") as HTMLFormElement);
	});

test("the code belongs to the address that it was sent to, whatever stands in the field since", async () => {
	const answer = Promise.withResolvers<string | null>();
	const sentTo: string[] = [];
	render(
		<I18nProvider>
			<LinkForOne
				from={null}
				opensOnce
				onSendCode={(email) => {
					sentTo.push(email);
					return answer.promise;
				}}
				onOpen={async () => null}
			/>
		</I18nProvider>,
	);
	write("a@example.test");
	await submit();
	expect(field().closest("[inert]") !== null).toBe(true);
	write("b@example.test");
	await act(async () => answer.resolve(null));
	expect(document.body.textContent).toContain("a@example.test");
	expect(document.body.textContent).not.toContain("b@example.test");
	fireEvent.click(screen.getByText("Send again"));
	await act(async () => {});
	expect(sentTo).toEqual(["a@example.test", "a@example.test"]);
});
