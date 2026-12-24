import { useVaultSearch } from "@bittery/core/hooks";
import { getDomainFromUrl } from "@bittery/shared/favicon";
import {
	Command,
	CommandEmpty,
	CommandGroup,
	CommandItem,
	CommandList,
} from "@bittery/ui";
import { IconSearch, IconTag } from "@bittery/ui/icons";
import { cn } from "@bittery/ui/lib/utils";
import { useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { getTagColorFromName } from "@/components/old-ui/tag-badge";
import { VaultAvatar } from "@/components/old-ui/vault-avatar";
import { useI18n } from "../../providers/i18n-provider";
import { Favicon } from "./favicon";

export function SearchCombobox() {
	const { m } = useI18n();
	const [open, setOpen] = useState(false);
	const [search, setSearch] = useState("");
	const navigate = useNavigate();
	const inputRef = useRef<HTMLInputElement>(null);
	const containerRef = useRef<HTMLDivElement>(null);

	// Use client-side search through decrypted items
	const searchResults = useVaultSearch(search);

	const filteredVaults = searchResults.vaults;
	const filteredItems = searchResults.items;
	const filteredTags = searchResults.tags;

	const hasResults =
		filteredVaults.length > 0 ||
		filteredItems.length > 0 ||
		filteredTags.length > 0;

	// Handle keyboard shortcut (Cmd/Ctrl + K)
	useEffect(() => {
		const down = (e: KeyboardEvent) => {
			if (e.key === "k" && (e.metaKey || e.ctrlKey)) {
				e.preventDefault();
				inputRef.current?.focus();
			}
		};

		document.addEventListener("keydown", down);
		return () => document.removeEventListener("keydown", down);
	}, []);

	// Close dropdown when clicking outside
	useEffect(() => {
		const handleClickOutside = (e: MouseEvent) => {
			if (
				containerRef.current &&
				!containerRef.current.contains(e.target as Node)
			) {
				setOpen(false);
			}
		};

		document.addEventListener("mousedown", handleClickOutside);
		return () => document.removeEventListener("mousedown", handleClickOutside);
	}, []);

	const handleSelectVault = (vaultId: string) => {
		navigate({ to: "/vault/$id", params: { id: vaultId } });
		setOpen(false);
		setSearch("");
		inputRef.current?.blur();
	};

	const handleSelectItem = (vaultId: string, itemId: string) => {
		navigate({ to: "/vault/$id/$itemId", params: { id: vaultId, itemId } });
		setOpen(false);
		setSearch("");
		inputRef.current?.blur();
	};

	const handleSelectTag = (tagName: string) => {
		navigate({
			to: "/vault/tag/$tagName",
			params: { tagName: encodeURIComponent(tagName) },
		});
		setOpen(false);
		setSearch("");
		inputRef.current?.blur();
	};

	const handleKeyDown = (e: React.KeyboardEvent) => {
		if (e.key === "Escape") {
			setOpen(false);
			setSearch("");
			inputRef.current?.blur();
		}
	};

	return (
		<div ref={containerRef} className="relative w-full">
			{/* bg-transparent: the Command root defaults to bg-popover, which would
			    paint a level-3 slab behind a field that sits on the level-0 header. */}
			<Command shouldFilter={false} className="overflow-visible bg-transparent">
				<div className="flex h-8 w-full items-center rounded-md border border-input bg-foreground/2 px-2.5 text-sm transition-[border-color,box-shadow] duration-120 focus-within:border-ring focus-within:ring-[3px] focus-within:ring-ring/25 hover:border-border-strong">
					<IconSearch className="mr-2 size-3.5 shrink-0 text-muted-foreground" />
					<input
						ref={inputRef}
						value={search}
						onChange={(e) => {
							setSearch(e.target.value);
							setOpen(true);
						}}
						onFocus={() => setOpen(true)}
						onKeyDown={handleKeyDown}
						className="flex-1 bg-transparent placeholder:text-muted-foreground focus:outline-none"
						placeholder={m.vaults_search_combobox_placeholder()}
					/>
					<kbd className="pointer-events-none ml-auto inline-flex h-[18px] select-none items-center gap-0.5 rounded-[4px] border bg-foreground/3 px-1 font-medium font-mono text-[10px] text-muted-foreground tabular-nums">
						<span className="text-[11px]">⌘</span>K
					</kbd>
				</div>

				<div
					className={cn(
						"absolute top-full left-0 z-50 mt-1.5 w-full rounded-lg border bg-popover shadow-pop",
						open && (hasResults || search.length > 0) ? "block" : "hidden",
					)}
				>
					<CommandList>
						<CommandEmpty>{m.vaults_search_combobox_empty()}</CommandEmpty>

						{filteredItems.length > 0 && (
							<CommandGroup heading={m.vaults_detail_tab_items()}>
								{filteredItems.map((item) => {
									const domain = item.url
										? getDomainFromUrl(item.url)
										: undefined;
									return (
										<CommandItem
											key={item.id}
											value={item.id}
											onSelect={() => handleSelectItem(item.vaultId, item.id)}
											className="cursor-pointer py-1.5"
										>
											<div className="flex min-w-0 flex-1 items-center gap-2">
												<Favicon
													item={item}
													cardBrand={item.cardBrand}
													size="sm"
													className="size-6 shrink-0 rounded-md text-[10px]"
												/>
												<span className="shrink-0 font-medium">
													{item.title}
												</span>
												{item.category === "login" &&
													(item.username || domain) && (
														<span className="min-w-0 truncate text-muted-foreground text-xs">
															{[item.username, domain]
																.filter(Boolean)
																.join(" · ")}
														</span>
													)}
											</div>
										</CommandItem>
									);
								})}
							</CommandGroup>
						)}

						{filteredVaults.length > 0 && (
							<CommandGroup heading={m.nav_item_vaults()}>
								{filteredVaults.map((vault) => (
									<CommandItem
										key={vault.id}
										value={vault.id}
										onSelect={() => handleSelectVault(vault.id)}
										className="cursor-pointer py-1.5"
									>
										<div className="flex min-w-0 flex-1 items-center gap-2">
											<VaultAvatar
												name={vault.name}
												icon={vault.icon}
												imageUrl={vault.imageUrl}
												size="xs"
												className="size-6 shrink-0"
											/>
											<span className="font-medium">{vault.name}</span>
										</div>
									</CommandItem>
								))}
							</CommandGroup>
						)}

						{filteredTags.length > 0 && (
							<CommandGroup heading={m.vaults_detail_items_detail_tags_label()}>
								{filteredTags.map((tag) => {
									const tagColor = getTagColorFromName(tag);
									return (
										<CommandItem
											key={tag}
											value={`tag-${tag}`}
											onSelect={() => handleSelectTag(tag)}
											className="cursor-pointer py-1.5"
										>
											<div className="flex min-w-0 flex-1 items-center gap-2">
												<div
													className="flex size-6 shrink-0 items-center justify-center rounded-md"
													style={{ backgroundColor: `${tagColor}20` }}
												>
													<IconTag
														className="size-3.5"
														style={{ color: tagColor }}
													/>
												</div>
												<span className="font-medium">{tag}</span>
											</div>
										</CommandItem>
									);
								})}
							</CommandGroup>
						)}
					</CommandList>
				</div>
			</Command>
		</div>
	);
}
