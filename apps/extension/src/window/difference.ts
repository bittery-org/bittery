/** What the page has where the saved address has something else. */
export function differenceOf(
	shown: string,
	saved: string,
): [before: string, other: string, after: string] {
	const most = Math.min(shown.length, saved.length);
	let start = 0;
	while (start < most && shown[start] === saved[start]) start++;
	let end = 0;
	while (
		end < most - start &&
		shown[shown.length - 1 - end] === saved[saved.length - 1 - end]
	)
		end++;
	const to = shown.length - end;
	return [shown.slice(0, start), shown.slice(start, to), shown.slice(to)];
}
