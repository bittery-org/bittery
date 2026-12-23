import { Button, cn, Input } from "@bittery/ui";
import { IconEye as Eye, IconEyeOff as EyeOff } from "@bittery/ui/icons";
import { type ComponentProps, useState } from "react";

/** An input for a password or key, with a button that shows what was typed. */
export function SecretInput({
	className,
	...props
}: Omit<ComponentProps<typeof Input>, "type">) {
	const [visible, setVisible] = useState(false);
	return (
		<div className="relative">
			<Input
				{...props}
				type={visible ? "text" : "password"}
				className={cn("h-10 pr-10", className)}
			/>
			<Button
				type="button"
				variant="ghost"
				size="icon"
				className="absolute top-0 right-0 h-full w-10 text-muted-foreground hover:text-foreground"
				onClick={() => setVisible(!visible)}
			>
				{visible ? <EyeOff size={16} /> : <Eye size={16} />}
			</Button>
		</div>
	);
}
