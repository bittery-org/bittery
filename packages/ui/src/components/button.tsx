import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "../lib/utils";
import { Spinner } from "./spinner";

const buttonVariants = cva(
	"relative inline-flex h-tap shrink-0 select-none items-center justify-center gap-1.5 whitespace-nowrap rounded-full px-3 font-medium text-small transition-[background-color,color,box-shadow,transform] active:scale-[0.975] disabled:pointer-events-none [&_svg]:pointer-events-none",
	{
		variants: {
			/**
			 * `main` stands at most once in a view: what most people want to do here. `danger` is only the
			 * button that confirms in a `Question`, `quietDanger` leads there.
			 */
			variant: {
				main: "bg-main font-strong text-on-main shadow-main hover:bg-main-hover disabled:bg-key disabled:bg-none disabled:text-ink-quiet disabled:shadow-key dark:bg-linear-to-b dark:from-main-hover dark:to-main dark:hover:to-main-hover",
				normal:
					"bg-key text-ink shadow-key hover:bg-key-hover data-popup-open:bg-key-hover disabled:opacity-45 [&_svg]:text-ink-soft hover:[&_svg]:text-current",
				quiet:
					"text-ink-soft hover:bg-quiet-strong hover:text-ink data-popup-open:bg-quiet-strong data-popup-open:text-ink disabled:opacity-45",
				danger:
					"bg-danger text-on-main hover:brightness-108 disabled:opacity-45",
				quietDanger:
					"text-danger-ink hover:bg-quiet-strong disabled:opacity-45",
				quietLink:
					"h-auto rounded-in px-0 font-normal text-ink-soft underline decoration-line-strong underline-offset-[0.1875rem] hover:text-ink disabled:opacity-45 aria-pressed:text-ink aria-pressed:decoration-brand phone:min-h-9",
				link: "h-auto rounded-in px-0 text-brand hover:underline hover:underline-offset-[0.2em] disabled:opacity-45",
			},
			size: {
				// On the phone it takes the finger a little above and below too.
				normal:
					"phone:after:absolute phone:after:inset-x-0 phone:after:-inset-y-1",
				big: "h-9 px-3.5 phone:h-11",
				wide: "h-12 w-full text-value phone:text-row",
			},
		},
		defaultVariants: { variant: "normal", size: "normal" },
	},
);

export type ButtonProps = useRender.ComponentProps<"button"> &
	VariantProps<typeof buttonVariants> & {
		/** What is going on, for a screen reader. A ring takes the place of the words meanwhile. */
		busy?: string | false;
	};

// Not the Button of Base UI: that one gives a link that looks like a button the role "button".
export function Button({
	className,
	variant,
	size,
	render,
	busy,
	disabled,
	children,
	...props
}: ButtonProps) {
	return useRender({
		defaultTagName: "button",
		render,
		props: mergeProps<"button">(
			{
				className: cn(buttonVariants({ variant, size, className })),
				children: busy ? (
					<>
						<Spinner className="absolute" />
						<span className="invisible contents">{children}</span>
					</>
				) : (
					children
				),
			},
			{
				"data-slot": "button",
				type: "button",
				...props,
				disabled,
				// Whatever its owner says besides.
				...(busy && { disabled: true, "aria-label": busy }),
			} as typeof props,
		),
	});
}
