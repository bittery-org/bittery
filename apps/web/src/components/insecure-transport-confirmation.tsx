import { Checkbox, Label } from "@bittery/ui";
import { useI18n } from "@/providers/i18n-provider";

/** The person's consent to send credentials to a remote Server over plain HTTP. */
export function InsecureTransportConfirmation({
	id,
	confirmed,
	onChange,
	showDescription = true,
}: {
	id: string;
	confirmed: boolean;
	onChange: (confirmed: boolean) => void;
	showDescription?: boolean;
}) {
	const { m } = useI18n();
	return (
		<Label
			htmlFor={id}
			className="flex cursor-pointer items-start gap-2.5 rounded-md border bg-foreground/3 px-3 py-2.5 font-normal transition-colors hover:bg-foreground/5"
		>
			<Checkbox
				id={id}
				checked={confirmed}
				onCheckedChange={(checked) => onChange(checked === true)}
			/>
			<span className="grid gap-0.5">
				<span>{m.auth_insecure_http_confirmation_label()}</span>
				{showDescription ? (
					<span className="text-muted-foreground text-xs">
						{m.auth_insecure_http_confirmation_description()}
					</span>
				) : null}
			</span>
		</Label>
	);
}
