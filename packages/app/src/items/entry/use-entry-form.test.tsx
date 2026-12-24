import { expect, test } from "bun:test";
import { renderHook } from "@testing-library/react";
import { draftOf, newDraft } from "./draft";
import { useEntryForm } from "./use-entry-form";

test("a new Item can be saved with nothing but the name somebody has searched for", () => {
	const start = newDraft("login", "vault", "Receipt");
	const { result } = renderHook(() => useEntryForm({ start }));
	expect(result.current.changeOf(result.current.draft).data?.title).toBe(
		"Receipt",
	);
});

test("an Item that nobody has changed is not sent again", () => {
	const before = { title: "Receipt" };
	const start = draftOf("login", "vault", before);
	const { result } = renderHook(() => useEntryForm({ start, before }));
	expect(result.current.changeOf(result.current.draft).data).toBeNull();
});
