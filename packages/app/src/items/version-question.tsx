import {
	errorText,
	isCancelled,
	type RuntimeListItem,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, cn, HiddenSecret, IconButton, Secret } from "@bittery/ui";
import { IconCopy } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { firstNameOf } from "../vaults/people";
import { placeOf, useCopy } from "./copying";
import {
	type DifferingField,
	differingFields,
	distanceWord,
} from "./version-fields";
import { websiteOf } from "./website";

type Keep = "own" | "theirs";

/** Two people changed this Item. Shows both versions in its card, until somebody has said which one counts. */
export function VersionQuestion({
	item,
	isShown,
	onToggleShown,
}: {
	item: RuntimeListItem;
	/** Together with every other secret of the card. */
	isShown: boolean;
	onToggleShown: () => void;
}) {
	const { m } = useI18n();
	const { choose, isBusy } = useChooseVersion(item);
	const fields = differingFields(item);
	const hasSecret = fields.some(({ isSecret }) => isSecret);
	const isPassword = fields.length === 1 && fields[0]?.name === "password";
	const hasPassword = fields.some(({ name }) => name === "password");
	const website = websiteOf(item);
	const { changedBy } = item;
	/** Nobody else, if it was this person on another Device. */
	const other =
		changedBy.type === "member"
			? firstNameOf(changedBy.name)
			: changedBy.type === "formerMember"
				? m.version_somebody()
				: null;
	const theirs =
		changedBy.type === "formerMember"
			? m.version_of_somebody()
			: other
				? m.version_of({ name: other })
				: m.version_other_device();
	return (
		<div
			role="alert"
			className="-mx-inset mb-3 rounded-in bg-quiet px-inset py-3 phone:mx-0 phone:mb-4 phone:px-4 phone:py-3.5"
			data-testid="version-question"
		>
			<p className="text-pretty">
				<b className="font-medium text-danger-ink">{m.unsaved_status()}.</b>{" "}
				{isPassword
					? other
						? m.version_password({ name: other, when: distanceWord(item) })
						: m.version_password_device()
					: other
						? m.version_several({ name: other, when: distanceWord(item) })
						: m.version_several_device()}
			</p>
			<div className={cn("mt-1.5 grid", !isPassword && "gap-3")}>
				{(["own", "theirs"] as const).map((keep) => (
					<Version
						key={keep}
						item={item}
						keep={keep}
						name={keep === "own" ? m.version_yours() : theirs}
						fields={fields}
						isShown={isShown}
						isBusy={isBusy}
						onTake={() => void choose(keep)}
					/>
				))}
			</div>
			<p className="mt-1.5 text-pretty text-ink-quiet text-small">
				{hasPassword && (
					<>
						{website
							? m.version_try_at({ website: website.name })
							: m.version_try()}{" "}
						{m.version_earlier()}{" "}
					</>
				)}
				{hasSecret && (
					<Button
						variant="quietLink"
						onClick={onToggleShown}
						className="text-small"
					>
						{isShown ? m.version_hide_both() : m.version_show_both()}
					</Button>
				)}
			</p>
		</div>
	);
}

/** One line for a password. More than that stands below the name of the version. */
function Version({
	item,
	keep,
	name,
	fields,
	isShown,
	isBusy,
	onTake,
}: {
	item: RuntimeListItem;
	keep: Keep;
	name: string;
	fields: readonly DifferingField[];
	isShown: boolean;
	isBusy: boolean;
	onTake: () => void;
}) {
	const { m } = useI18n();
	const [only] = fields.length === 1 ? fields : [];
	const take = (
		<Button
			disabled={isBusy}
			onClick={onTake}
			aria-label={m.version_take_named({ version: name })}
			data-testid={`version-take-${keep}`}
			className="ml-2 phone:h-11"
		>
			{m.version_take()}
		</Button>
	);
	const line =
		"grid min-h-11 grid-cols-[var(--spacing-label)_minmax(0,1fr)_auto] items-center phone:min-h-14 phone:grid-cols-[minmax(0,1fr)_auto]";
	if (only)
		return (
			<div className={line} data-testid={`version-${keep}`}>
				<span className="text-ink-soft text-small phone:self-end">{name}</span>
				<FieldValue
					field={only}
					keep={keep}
					isShown={isShown}
					className="phone:row-start-2 phone:self-start"
				/>
				<span className="flex items-center phone:row-span-2 phone:row-start-1 phone:col-start-2">
					<CopyVersion item={item} field={only} keep={keep} version={name} />
					{take}
				</span>
			</div>
		);
	return (
		<section data-testid={`version-${keep}`}>
			<div className="flex min-h-9 items-center justify-between">
				<h3 className="font-medium">{name}</h3>
				{take}
			</div>
			<dl className="grid grid-cols-[var(--spacing-label)_minmax(0,1fr)_auto] items-center gap-y-1 phone:grid-cols-[6rem_minmax(0,1fr)_auto]">
				{fields.map((field) => (
					<div key={field.name} className="contents">
						<dt className="self-start py-1 text-ink-soft text-small">
							{field.label}
						</dt>
						<dd>
							<FieldValue field={field} keep={keep} isShown={isShown} />
						</dd>
						<dd className="min-h-8">
							<CopyVersion
								item={item}
								field={field}
								keep={keep}
								version={name}
							/>
						</dd>
					</div>
				))}
			</dl>
		</section>
	);
}

function FieldValue({
	field,
	keep,
	isShown,
	className,
}: {
	field: DifferingField;
	keep: Keep;
	isShown: boolean;
	className?: string;
}) {
	const { m } = useI18n();
	const value = field[keep];
	return (
		<span
			className={cn(
				"min-w-0 whitespace-pre-line leading-5.5 [overflow-wrap:anywhere]",
				className,
			)}
		>
			{value === null ? (
				m.version_nothing()
			) : !field.isSecret ? (
				value
			) : isShown ? (
				<Secret className="text-row">{value}</Secret>
			) : (
				<HiddenSecret length={12} />
			)}
		</span>
	);
}

/** For what is hidden. Everything else can be marked. */
function CopyVersion({
	item,
	field,
	keep,
	version,
}: {
	item: RuntimeListItem;
	field: DifferingField;
	keep: Keep;
	version: string;
}) {
	const { m } = useI18n();
	const { copyValue } = useCopy();
	const value = field[keep];
	if (!field.isSecret || value === null) return null;
	return (
		<IconButton
			label={m.version_copy({ field: field.label, version })}
			onClick={() =>
				void copyValue(
					item,
					value,
					field.label,
					placeOf(item, `version-${keep}-${field.name}`),
					true,
				)
			}
			className="text-ink-quiet phone:size-11"
		>
			<IconCopy />
		</IconButton>
	);
}

/** For a list of changes, where there is no room to show both. */
export function VersionChoice({ item }: { item: RuntimeListItem }) {
	const { m } = useI18n();
	const { choose, isBusy } = useChooseVersion(item);
	return (
		<div className="flex shrink-0 flex-wrap gap-2">
			<Button disabled={isBusy} onClick={() => void choose("own")}>
				{m.version_keep_own()}
			</Button>
			<Button disabled={isBusy} onClick={() => void choose("theirs")}>
				{m.version_keep_theirs()}
			</Button>
		</div>
	);
}

/** One request, whichever place asks. */
function useChooseVersion(item: RuntimeListItem) {
	const { m } = useI18n();
	const toast = useToast();
	const client = useRuntimeClient();
	const [isBusy, setIsBusy] = useState(false);
	const { ownVersion, projection } = item;
	const choose = async (keep: Keep) => {
		if (!ownVersion || !projection.editGuard) return;
		setIsBusy(true);
		try {
			const isChosen = await client.chooseVersion({
				accountId: item.accountId,
				operationId: ownVersion.operationId,
				keep,
				guard: projection.editGuard,
			});
			if (!isChosen) toast.warning(m.version_changed_again());
			else if (!ownVersion.differs.includes("password"))
				toast.success(m.version_chosen());
			else
				toast.success(
					keep === "own" ? m.version_own_counts() : m.version_theirs_counts(),
				);
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsBusy(false);
		}
	};
	return { choose, isBusy };
}
