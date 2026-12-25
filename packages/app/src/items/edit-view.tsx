import { useState } from "react";
import { draftOf } from "./entry/draft";
import { EntryForm } from "./entry/entry-form";
import { useEntryForm } from "./entry/use-entry-form";
import { useItemActions } from "./item-actions";
import type { Item } from "./items-provider";
import { useWithCodeKey } from "./one-time-code";

/** The open card as a form. The words stay where they are, and fields appear around the values. */
export function EditView({ item }: { item: Item }) {
	const whole = useWithCodeKey(item);
	return whole && <EditForm item={whole} opened={item} />;
}

function EditForm({ item, opened }: { item: Item; opened: Item }) {
	const { saveEdit, closeView, written } = useItemActions();
	const [start] = useState(() =>
		draftOf(item.category, item.vaultId, item, item.attachments),
	);
	const form = useEntryForm({
		accountId: item.accountId,
		start,
		before: item,
		kept: written,
		outlivesLock: opened,
	});
	return (
		<EntryForm
			form={form}
			testId="edit-item-form"
			onCancel={closeView}
			onSave={(finished) => saveEdit(form.changeOf(finished), form.files)}
			className="[--form-label:var(--spacing-label)] has-[[data-slot=field-aside]]:[--form-aside:1.875rem] [&_[data-slot=field-aside]]:-mr-1.5 phone:[&_[data-slot=field-aside]]:mr-0"
		/>
	);
}
