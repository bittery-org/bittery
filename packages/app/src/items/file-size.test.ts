import { expect, mock, test } from "bun:test";

const error = mock((_message: string) => {});
mock.module("@bittery/ui", () => ({ toast: { error } }));
const { filesThatFit, formatFileSize } = await import("./file-size");

const file = (name: string, size: number) => ({ name, size }) as File;

test("a file that no Server takes is named at once, and the others stay", () => {
	const fits = file("report.pdf", 1_207_959_498);
	expect(filesThatFit([fits])).toEqual([fits]);
	expect(error).not.toHaveBeenCalled();

	const chosen = [file("film.mov", 1_207_959_499), fits];
	expect(filesThatFit(chosen)).toEqual([fits]);
	expect(error).toHaveBeenCalledTimes(1);
	const said = error.mock.calls[0]?.[0] ?? "";
	expect(said).toContain("film.mov");
	expect(said).toContain("1.1 GB");
	expect(said).not.toContain("report.pdf");
});

test("a size has the unit that says most", () => {
	expect(formatFileSize(12)).toBe("12 B");
	expect(formatFileSize(2048)).toBe("2 KB");
	expect(formatFileSize(3 * 1024 * 1024)).toBe("3 MB");
});
