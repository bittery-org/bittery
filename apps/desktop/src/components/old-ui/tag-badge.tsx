import { cn } from "@bittery/ui";
import { IconX } from "@bittery/ui/icons";

interface TagBadgeProps {
	name: string;
	onRemove?: () => void;
	onClick?: () => void;
}

const TAG_COLORS = [
	"#3b82f6",
	"#10b981",
	"#f59e0b",
	"#ef4444",
	"#8b5cf6",
	"#ec4899",
	"#06b6d4",
	"#f97316",
];

export function getTagColorFromName(name: string): string {
	const hash = name.split("").reduce((acc, char) => {
		return char.charCodeAt(0) + ((acc << 5) - acc);
	}, 0);
	return TAG_COLORS[Math.abs(hash) % TAG_COLORS.length] ?? "#3b82f6";
}

export function TagBadge({ name, onRemove, onClick }: TagBadgeProps) {
	const color = getTagColorFromName(name);

	const baseClassName = cn(
		"inline-flex items-center gap-1.5 rounded-md border bg-foreground/3 px-2 py-0.5 font-medium text-muted-foreground text-xs transition-colors",
		onClick && "cursor-pointer hover:bg-accent",
	);

	const dot = (
		<span
			className="size-1.5 shrink-0 rounded-full"
			style={{ backgroundColor: color }}
		/>
	);

	const content = (
		<>
			{dot}
			{name}
			{onRemove && (
				<button
					type="button"
					onClick={(e) => {
						e.stopPropagation();
						onRemove();
					}}
					className="ml-0.5 rounded-full hover:bg-accent"
				>
					<IconX className="h-3 w-3" />
				</button>
			)}
		</>
	);

	if (onClick) {
		return (
			<button type="button" className={baseClassName} onClick={onClick}>
				{content}
			</button>
		);
	}

	return <span className={baseClassName}>{content}</span>;
}
