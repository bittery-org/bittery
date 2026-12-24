import { cn } from "../lib/utils";

const isApple =
	typeof navigator === "undefined" ||
	/Mac|iPhone|iPad/.test(navigator.userAgent);

/** "⇧⌘C" as this system writes it: "Ctrl+Shift+C" on Windows and Linux. */
export function shortcutText(keys: string): string {
	if (isApple) return keys;
	const names = [
		["⌘", "Ctrl"],
		["⌥", "Alt"],
		["⇧", "Shift"],
	] as const;
	return [
		...names.flatMap(([sign, name]) => (keys.includes(sign) ? [name] : [])),
		keys.replace(/[⌘⌥⇧]/g, ""),
	].join("+");
}

/** The keys that do the same. A screen reader hears of them elsewhere. */
export function Shortcut({
	keys,
	className,
}: {
	keys: string;
	className?: string;
}) {
	return (
		<kbd
			aria-hidden
			className={cn(
				"inline-grid h-4.5 min-w-4.5 place-items-center rounded-full bg-quiet px-1 font-medium font-sans text-ink-soft text-mark leading-none tracking-normal shadow-[inset_0_0_0_1px_var(--color-line)]",
				className,
			)}
		>
			{shortcutText(keys)}
		</kbd>
	);
}
