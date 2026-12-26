import {
	useRuntimeAccountIdentity,
	useRuntimeCurrentUser,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { IconFileText, IconLaptop, IconPasskey } from "@bittery/ui/icons";
import { useEffect, useState } from "react";
import { Leaf } from "../kit/leaf";
import { CheckKit } from "./check-kit";
import { JourneyFirst, useIsTravelling } from "./journey-first";
import { NewKit } from "./new-kit";
import { NewSecretKey } from "./new-secret-key";
import { isToday, monthOf } from "./setting-dates";
import {
	SettingEnd,
	SettingRow,
	SettingState,
	settingStack,
} from "./setting-row";
import { useSettings } from "./settings-context";

/** `undefined` while the Server has not said it, for example without a connection. */
function useKitDates() {
	const user = useRuntimeCurrentUser();
	return user.status === "ready" ? user.data : undefined;
}

export function KitSetting() {
	const { m } = useI18n();
	const dates = useKitDates();
	const said = () => {
		if (!dates) return { isGood: true, text: m.kit_way_back() };
		const { hasRecoveryKey, kitCheckedAt, recoveryKeyCreatedAt } = dates;
		if (!hasRecoveryKey) return { isGood: false, text: m.kit_is_missing() };
		const isGood = true;
		if (kitCheckedAt)
			return {
				isGood,
				text: isToday(kitCheckedAt)
					? m.kit_checked_today()
					: m.kit_checked_in({ month: monthOf(kitCheckedAt) }),
			};
		if (!recoveryKeyCreatedAt) return { isGood, text: m.kit_way_back() };
		return {
			isGood,
			text: isToday(recoveryKeyCreatedAt)
				? m.kit_made_today()
				: m.kit_made_in({ month: monthOf(recoveryKeyCreatedAt) }),
		};
	};
	const { isGood, text } = said();
	return (
		<SettingRow
			id="kit"
			sign={<IconFileText />}
			name={m.kit()}
			state={<SettingState isGood={isGood}>{text}</SettingState>}
		>
			<KitCard />
		</SettingRow>
	);
}

type Part = "overview" | "check" | "newKit" | "newSecretKey";

/** Every way out of a part that is not finished forgets its keys, because they live in the part. */
function KitCard() {
	const { turnTo, newSheet, finish } = useSettings();
	const isTravelling = useIsTravelling();
	// Whoever has just changed the password comes here with the new sheet.
	const [sheet] = useState(() => newSheet.current ?? undefined);
	useEffect(() => {
		newSheet.current = null;
	}, [newSheet]);
	const [part, setPart] = useState<Part>(sheet ? "newKit" : "overview");
	const goTo = (next: Part) => {
		setPart(next);
		turnTo(next === "overview" ? undefined : next);
	};
	switch (part) {
		case "overview":
			return <Overview goTo={goTo} />;
		case "check":
			return <CheckKit onMissing={() => goTo("newKit")} onDone={finish} />;
		case "newKit":
			return <NewKit sheet={sheet} onCancel={() => goTo("overview")} />;
		case "newSecretKey":
			return isTravelling ? (
				<JourneyFirst />
			) : (
				<NewSecretKey onCancel={() => goTo("overview")} />
			);
	}
}

function Overview({ goTo }: { goTo: (part: Part) => void }) {
	const { m } = useI18n();
	const dates = useKitDates();
	const isMissing = dates?.hasRecoveryKey === false;
	const me = useRuntimeAccountIdentity();
	return (
		<div className={settingStack}>
			<div className="grid grid-cols-[7.5rem_minmax(0,1fr)] items-center gap-6 pb-1 phone:grid-cols-1 phone:gap-5">
				<Leaf />
				<div className="grid gap-3 text-pretty">
					<p>{m.kit_what()}</p>
					<ul className="grid gap-2 [&_li]:flex [&_li]:items-center [&_li]:gap-2.5 [&_svg]:shrink-0 [&_svg]:text-ink-quiet">
						<li>
							<IconLaptop />
							{m.kit_when_new_device()}
						</li>
						<li>
							<IconPasskey />
							{m.kit_when_forgotten()}
						</li>
					</ul>
					{!isMissing && <p>{m.kit_new_ends_old()}</p>}
				</div>
			</div>
			{isMissing ? (
				<SettingEnd>
					<Button
						variant="main"
						data-first-focus
						onClick={() => goTo("newKit")}
					>
						{m.kit_create()}
					</Button>
				</SettingEnd>
			) : (
				<SettingEnd className="phone:flex-col-reverse phone:flex-nowrap phone:*:w-full phone:*:flex-none phone:[&>span]:h-auto">
					<span className="flex-1 font-medium phone:order-1 phone:text-center">
						{m.kit_still_there()}
					</span>
					<Button data-opens="newKit" onClick={() => goTo("newKit")}>
						{m.kit_no_make_new()}
					</Button>
					<Button
						data-first-focus
						data-opens="check"
						onClick={() => goTo("check")}
					>
						{m.kit_yes()}
					</Button>
				</SettingEnd>
			)}
			<p className="-mt-2 grid gap-1 pb-5 text-ink-quiet text-small phone:border-t phone:pt-3">
				{me && <span>{m.kit_begins_with({ hint: me.secretKeyHint })}</span>}
				<span>
					{m.kit_key_seen()}{" "}
					<button
						type="button"
						data-opens="newSecretKey"
						onClick={() => goTo("newSecretKey")}
						className="rounded-in font-medium text-ink-soft hover:text-ink hover:underline"
					>
						{m.kit_make_new_secret()}
					</button>
				</span>
			</p>
		</div>
	);
}
