/**
 * The picture types a Vault or a Team may have. The Server decides from the bytes; this list only
 * keeps the file picker and the first message honest.
 */
const PICTURE_TYPES = [
	"image/jpeg",
	"image/png",
	"image/webp",
	"image/gif",
	"image/avif",
];

/** For the `accept` attribute of a file input. */
export const PICTURE_ACCEPT = PICTURE_TYPES.join(",");

export const isPictureFile = (file: File) => PICTURE_TYPES.includes(file.type);
