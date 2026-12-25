import { afterEach, expect, test } from "bun:test";
import {
	createRuntimeClient,
	type ItemSuggestions,
} from "@bittery/client-runtime/client";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { draftOf, newDraft, newEntry, removeEntry } from "./draft";
import { useEntryForm } from "./use-entry-form";

afterEach(cleanup);

/** A form and a Core that answers when the test says so, always to the oldest question. */
async function opened(
	form: Omit<Parameters<typeof useEntryForm>[0], "accountId">,
) {
	const transport = createFakeRuntimeTransport();
	const client = createRuntimeClient({ transport });
	const wrapper = ({ children }: { children: ReactNode }) => (
		<RuntimeProvider client={client}>{children}</RuntimeProvider>
	);
	const { result } = renderHook(
		() => useEntryForm({ accountId: "account", ...form }),
		{ wrapper },
	);
	const suggest = (found: Partial<ItemSuggestions>) =>
		act(async () => {
			transport.answer({
				type: "succeeded",
				value: {
					type: "itemValuesSuggested",
					suggestions: { usernames: [], ...found },
				},
			});
			await transport.settled();
		});
	await act(() => transport.settled());
	return {
		result,
		transport,
		suggest,
		write: (...line: Parameters<(typeof result.current)["write"]>) =>
			act(async () => {
				result.current.write(...line);
				await transport.settled();
			}),
		text: () => result.current.draft.text,
	};
}

const blank = () => newDraft("login", "vault");

test("a new Item can be saved with nothing but the name somebody has searched for", async () => {
	const start = newDraft("login", "vault", "Receipt");
	const { result, suggest, text } = await opened({ start });
	await suggest({ website: "receipt.example" });
	await suggest({ usernames: ["me@home.example"] });
	expect(text().url).toBe("receipt.example");
	expect(result.current.usernames).toEqual(["me@home.example"]);
	expect(result.current.isChanged).toBe(false);
	const { data } = result.current.changeOf(result.current.draft);
	expect(data?.title).toBe("Receipt");
});

test("an old answer never overwrites newer letters", async () => {
	const { suggest, write, text } = await opened({ start: blank() });
	await suggest({});
	await write("title", "Google");
	await write("title", "Google Ads");
	expect(text().title).toBe("Google Ads");
	await suggest({ website: "google.com" });
	expect(text().url).toBe("");
	await suggest({ website: "ads.google.com" });
	expect(text().url).toBe("ads.google.com");
});

test("what somebody has written or known themselves is never replaced", async () => {
	const url = "workshop.example";
	const start = { ...blank(), text: { ...blank().text, url } };
	const form = await opened({ start, known: ["url"] });
	const { suggest, write, text } = form;
	await suggest({ title: "Workshop" });
	await suggest({});
	expect(text().title).toBe("Workshop");
	await write("title", "Netflix");
	await suggest({ website: "netflix.com" });
	expect(text().url).toBe(url);
	await write("url", "netflix.com");
	await suggest({ title: "Something else" });
	expect(text().title).toBe("Netflix");
});

test("a website written as the name becomes both once somebody goes on, even at once", async () => {
	const { result, suggest, write, text } = await opened({ start: blank() });
	await suggest({});
	await write("title", "netflix.com");
	const finishing = result.current.finish();
	await suggest({ title: "Netflix", website: "netflix.com" });
	const finished = await act(() => finishing);
	expect(finished?.text).toMatchObject({
		title: "Netflix",
		url: "netflix.com",
	});
	expect(text().title).toBe("Netflix");
});

test("a link for one-time codes fills in its lines unless somebody goes on writing", async () => {
	const before = { title: "Shop" };
	const start = draftOf("login", "vault", before);
	const { transport, write, text } = await opened({ start, before });
	const link = "otpauth://totp/Shop?secret=JBSWY3DPEHPK3PXP";
	const answer = () =>
		act(async () => {
			transport.answer({
				type: "succeeded",
				value: {
					type: "totpLinkRead",
					setup: {
						secret: "JBSWY3DPEHPK3PXP",
						algorithm: "SHA1",
						digits: 6,
						period: 30,
					},
				},
			});
			await transport.settled();
		});
	await write("totpSecret", link);
	await answer();
	expect(text().totpSecret).toBe("JBSW Y3DP EHPK 3PXP");
	await write("totpSecret", link);
	await write("totpSecret", "mine");
	await answer();
	expect(text().totpSecret).toBe("mine");
});

test("an authenticator without its key is not saved as if nothing had happened", async () => {
	const before = { title: "Router", totpSecret: "JBSWY3DPEHPK3PXP" };
	const start = draftOf("totp", "vault", before);
	const { result, write } = await opened({ start, before });
	await write("totpSecret", "");
	const finished = await act(() => result.current.finish());
	expect(finished).toBeNull();
	expect(result.current.problem).toBe("totpSecret");
});

test("an Item that nobody has changed is not sent again", async () => {
	const before = { title: "Receipt" };
	const start = draftOf("login", "vault", before);
	const { result, transport } = await opened({ start, before });
	expect(result.current.changeOf(result.current.draft).data).toBeNull();
	expect(transport.pendingRequests()).toEqual([]);
});

test("another kind keeps what somebody wrote and asks again for the rest", async () => {
	const form = await opened({ start: blank() });
	const { result, suggest, write, text } = form;
	await suggest({});
	await write("title", "Netflix");
	await suggest({ website: "netflix.com" });
	await write("password", "secret");
	const choose = (kind: Parameters<typeof result.current.chooseKind>[0]) =>
		act(async () => {
			result.current.chooseKind(kind);
			await form.transport.settled();
		});
	await choose("secure-note");
	expect(result.current.isMissingSome).toBe(true);
	expect(result.current.isChanged).toBe(true);
	await choose("login");
	expect(result.current.isMissingSome).toBe(false);
	expect(text()).toMatchObject({ title: "Netflix", password: "secret" });
	await suggest({ website: "netflix.com" });
	expect(text().url).toBe("netflix.com");
});

test("a made password that somebody wants to save is noted, and one of their own is not", async () => {
	const { result, transport, write } = await opened({ start: blank() });
	const noted = async () => {
		await act(async () => {
			await result.current.finish();
			await transport.settled();
		});
		return transport.calls
			.flatMap((call) =>
				call.type === "request" ? [JSON.parse(call.requestJson)] : [],
			)
			.filter(({ type }) => type === "noteMadePassword");
	};
	await act(async () => result.current.writeMade("made by Bittery"));
	expect(await noted()).toMatchObject([
		{ password: "made by Bittery", waitsFor: null },
	]);
	await write("password", "my own");
	expect(await noted()).toHaveLength(1);
});

test("after a part of the files is done, the form knows what is left, whatever somebody does next", async () => {
	const before = { title: "Contract" };
	const stored = ["one", "two", "three"].map((id) => ({
		id,
		name: `${id}.txt`,
		fileSize: 1,
	}));
	const start = draftOf("login", "vault", before, stored);
	const { result } = await opened({ start, before });
	const change = (update: Parameters<typeof result.current.change>[0]) =>
		act(() => result.current.change(update));
	const rename = (id: string, name: string) =>
		change((draft) => ({
			...draft,
			files: draft.files.map((each) =>
				each.id === id ? { ...each, name } : each,
			),
		}));
	const file = newEntry.file(new File(["x"], "new.txt"));
	change((draft) => ({ ...draft, files: [...draft.files, file] }));
	rename("one", "other.txt");
	act(() => {
		result.current.files.stored(file.id, "stored-new");
		result.current.files.renamed("one", "other.txt");
	});
	expect(result.current.isChanged).toBe(false);

	rename("one", "one.txt");
	change((draft) => removeEntry(draft, "files", "two"));
	const { files } = result.current.changeOf(result.current.draft);
	expect(files).toEqual({
		added: [],
		renamed: [{ id: "one", name: "one.txt" }],
		removed: ["two"],
	});
});
