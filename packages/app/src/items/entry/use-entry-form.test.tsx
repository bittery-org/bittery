import { expect, test } from "bun:test";
import { act, renderHook } from "@testing-library/react";
import { draftOf, newDraft } from "./draft";
import { Naming } from "./naming";
import { useEntryForm } from "./use-entry-form";

test("a new Item can be saved with nothing but the name somebody has searched for", () => {
	const start = newDraft("login", "vault", "Receipt");
	const { result } = renderHook(() => useEntryForm({ start }));
	expect(result.current.changeOf(result.current.draft).data?.title).toBe(
		"Receipt",
	);
});

test("a website that is known stays while somebody writes the name", () => {
	const draft = newDraft("login", "vault");
	const url = "workshop.example";
	const start = { ...draft, text: { ...draft.text, url } };
	const naming = new Naming();
	const { result } = renderHook(() =>
		useEntryForm({ start, naming, known: ["url"] }),
	);
	act(() => result.current.write("title", "Netflix"));
	expect(result.current.draft.text.url).toBe(url);
});

test("an Item that nobody has changed is not sent again", () => {
	const before = { title: "Receipt" };
	const start = draftOf("login", "vault", before);
	const { result } = renderHook(() => useEntryForm({ start, before }));
	expect(result.current.changeOf(result.current.draft).data).toBeNull();
});
