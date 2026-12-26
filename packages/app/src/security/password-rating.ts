import type { ratePassword } from "@bittery/shared/password-analysis";
import { useEffect, useState } from "react";

/** What guesses passwords is large, so it only comes to whoever has one to look at. */
export const loadPasswordRating = () =>
	import("@bittery/shared/password-analysis");

let loaded: typeof ratePassword | undefined;

/** Says how good a password is, or is nothing until it can. */
export function useRatePassword(isNeeded = true) {
	const [rate, setRate] = useState(() => loaded);
	useEffect(() => {
		if (!isNeeded || rate) return;
		let isShown = true;
		loadPasswordRating().then(
			({ ratePassword }) => {
				loaded = ratePassword;
				if (isShown) setRate(() => ratePassword);
			},
			() => {},
		);
		return () => {
			isShown = false;
		};
	}, [isNeeded, rate]);
	return rate;
}
