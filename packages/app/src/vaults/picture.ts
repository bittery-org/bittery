import { m } from "@bittery/i18n/paraglide/messages";
import { isPictureFile, toast } from "@bittery/ui";
import { useEffect, useState } from "react";

/** A file that somebody chose, what is there already, or nothing. */
export type Picture = File | string | null;

/** The Server takes no larger one. */
const MOST_BYTES = 2 * 1024 * 1024;

/** Says what is wrong with a file that cannot be a picture here. */
export function isPictureFine(file: File): boolean {
	if (!isPictureFile(file)) toast.error(m.picture_wrong_kind());
	else if (file.size > MOST_BYTES) toast.error(m.picture_too_large());
	else return true;
	return false;
}

/** A chosen file needs an address as long as it is shown. */
export function usePictureUrl(picture: Picture): string | null {
	const [chosen, setChosen] = useState<{ file: File; url: string }>();
	useEffect(() => {
		if (!(picture instanceof File)) return;
		const url = URL.createObjectURL(picture);
		setChosen({ file: picture, url });
		return () => URL.revokeObjectURL(url);
	}, [picture]);
	if (!(picture instanceof File)) return picture;
	return chosen?.file === picture ? chosen.url : null;
}
