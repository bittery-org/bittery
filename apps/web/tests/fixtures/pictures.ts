/** Files for the picture inputs of Vaults and Teams. */
const file = (name: string, mimeType: string, buffer: Buffer) => ({
	name,
	mimeType,
	buffer,
});

export const PNG_PICTURE = file(
	"picture.png",
	"image/png",
	Buffer.from(
		"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
		"base64",
	),
);

export const GIF_PICTURE = file(
	"picture.gif",
	"image/gif",
	Buffer.from(
		"R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7",
		"base64",
	),
);

/** A page that claims to be a picture. Only its bytes give it away. */
export const PAGE_NAMED_PICTURE = file(
	"page.png",
	"image/png",
	Buffer.from("<!doctype html><script>alert(1)</script>"),
);
