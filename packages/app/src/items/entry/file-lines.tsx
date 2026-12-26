import { useI18n } from "@bittery/i18n/react";
import { Button, cn, FieldGroup, IconButton, Input } from "@bittery/ui";
import { IconCircleMinus, IconPencil } from "@bittery/ui/icons";
import { useState } from "react";
import { formatFileSize } from "../file-size";
import { bringBack, type FileDraft, removeEntry } from "./draft";
import { useEntry } from "./use-entry-form";

/** The files of an Item. What somebody does with them happens when the form is saved. */
export function FileLines() {
	const { m } = useI18n();
	const { draft, hasLostFiles } = useEntry();
	const { files } = draft;
	if (files.length === 0 && !hasLostFiles) return null;
	const said = hasLostFiles && (
		<p role="status" className="text-pretty text-ink-soft text-small">
			{m.form_kept_files()}
		</p>
	);
	if (files.length === 0) return said;
	return (
		<>
			<FieldGroup
				hasLines
				label={files.length === 1 ? m.item_value_file() : m.item_value_files()}
				// Its buttons stand below the ones of the other lines.
				className="[--form-aside:0px]"
			>
				<ul className="w-full py-1 pl-inset phone:pl-0">
					{files.map((file) => (
						<FileLine key={file.id} file={file} />
					))}
				</ul>
			</FieldGroup>
			{said}
		</>
	);
}

function FileLine({ file }: { file: FileDraft }) {
	const { m } = useI18n();
	const { draft, change } = useEntry();
	const [isNaming, setIsNaming] = useState(false);
	const isRemoved = draft.removed.includes(file.id);
	const rename = (name: string) =>
		change((now) => ({
			...now,
			files: now.files.map((each) =>
				each.id === file.id ? { ...each, name } : each,
			),
		}));
	return (
		<li
			data-testid="file-line"
			className="flex min-h-tap items-center gap-1.5 phone:min-h-11"
		>
			{isNaming && !isRemoved ? (
				<Input
					autoFocus
					aria-label={m.form_file_name()}
					value={file.name}
					onValueChange={rename}
					onBlur={() => setIsNaming(false)}
					onKeyDown={(event) => {
						if (event.key !== "Enter") return;
						event.preventDefault();
						setIsNaming(false);
					}}
					className="-ml-inset phone:ml-0"
				/>
			) : (
				<span
					className={cn(
						"min-w-0 flex-1 [overflow-wrap:anywhere]",
						isRemoved && "text-ink-quiet",
					)}
				>
					<span className={cn(isRemoved && "line-through")}>{file.name}</span>
					<small className="ml-2 whitespace-nowrap text-ink-quiet text-small phone:whitespace-normal">
						{isRemoved ? m.form_goes_when_saved() : formatFileSize(file.size)}
					</small>
				</span>
			)}
			{isRemoved ? (
				<Button
					autoFocus
					onClick={() => change((now) => bringBack(now, file.id))}
				>
					{m.form_bring_back()}
				</Button>
			) : (
				<span className="-mr-1.5 flex phone:mr-0">
					{!isNaming && (
						<IconButton
							label={m.form_file_rename({ name: file.name })}
							onClick={() => setIsNaming(true)}
							className="text-ink-quiet phone:-mx-1 phone:size-11"
						>
							<IconPencil />
						</IconButton>
					)}
					<IconButton
						label={m.form_remove({ name: file.name })}
						onClick={() =>
							change((now) => removeEntry(now, "files", file.id), "more")
						}
						className="text-ink-quiet phone:-mx-1 phone:size-11"
					>
						<IconCircleMinus />
					</IconButton>
				</span>
			)}
		</li>
	);
}
