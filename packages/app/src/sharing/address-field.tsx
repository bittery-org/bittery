import { useI18n } from "@bittery/i18n/react";
import { Field, MarksInput } from "@bittery/ui";
import { type RefObject, useRef } from "react";
import {
	joinAddresses,
	MOST_ADDRESSES,
	type TakenAddresses,
	takeAddresses,
} from "./addresses";
import type { ShareDraft } from "./created-link";

/** The people who may open a link. Each of them gets one of their own. */
export function useAddresses(
	{ addresses, text, textProblem: problem }: ShareDraft,
	change: (update: (now: ShareDraft) => Partial<ShareDraft>) => void,
) {
	const { m } = useI18n();
	const input = useRef<HTMLInputElement>(null);
	/** What is no address stays in the field, together with the reason. */
	const add = ({
		addresses: more,
		rest,
	}: TakenAddresses): readonly string[] => {
		const all = joinAddresses(addresses, more);
		const tooMany = all.splice(MOST_ADDRESSES);
		change(() => ({
			addresses: all,
			text: [...rest, ...tooMany].join(", "),
			textProblem:
				rest.length > 0
					? m.form_problem_email()
					: tooMany.length > 0
						? m.share_too_many({ count: MOST_ADDRESSES })
						: undefined,
		}));
		return rest.length + tooMany.length > 0 ? [] : all;
	};
	return {
		addresses,
		field: { input, text, problem },
		write: (text: string) => change(() => ({ text, textProblem: undefined })),
		take: (written: string, how: "end" | "space") => {
			const taken = takeAddresses(written);
			// A space can also stand in a name: "Lisa Ohm <lisa@example.org>".
			if (how === "space" && taken.rest.length > 0)
				change(() => ({ text: written }));
			else add(taken);
		},
		remove: (address: string) => {
			change((now) => ({
				addresses: now.addresses.filter((each) => each !== address),
				textProblem: undefined,
			}));
			input.current?.focus();
		},
		/** Everybody, together with what is still being written. Nobody if something is wrong. */
		finish: (): readonly string[] => {
			const all = add(takeAddresses(text));
			if (all.length === 0) {
				change((now) => ({
					textProblem: now.textProblem ?? m.form_problem_email(),
				}));
				input.current?.focus();
			}
			return all;
		},
	};
}

export function AddressField({
	addresses,
	field: { input, text, problem },
	write,
	take,
	remove,
}: ReturnType<typeof useAddresses> & {
	field: { input: RefObject<HTMLInputElement | null> };
}) {
	const { m } = useI18n();
	return (
		<Field
			className="pb-0.5"
			label={m.item_value_email()}
			wordAbove
			hint={
				addresses.length > 1 ? m.share_people_hint() : m.share_one_person_hint()
			}
			error={problem}
		>
			<MarksInput
				ref={input}
				autoFocus
				inputMode="email"
				autoCapitalize="off"
				enterKeyHint="done"
				data-testid="share-email"
				values={addresses}
				onRemove={remove}
				removeLabel={(address) => m.form_remove({ name: address })}
				text={text}
				onTextChange={write}
				onTake={take}
				isList={(pasted) => /[\s,;<]/.test(pasted.trim())}
			/>
		</Field>
	);
}
