import { expect, mock, test } from "bun:test";
import { filesThatFit, formatFileSize } from "./file-size";

const error = mock((_message: unknown) => "");

const file = (name: string, size: number) => ({ name, size }) as File;

test("a file that no Server takes is named at once, and the others stay", () => {
	const fits = file("report.pdf", 104_857_600);
	expect(filesThatFit([fits], { error })).toEqual([fits]);
	expect(error).not.toHaveBeenCalled();

	const chosen = [file("film.mov", 104_857_601), fits];
	expect(filesThatFit(chosen, { error })).toEqual([fits]);
	expect(error).toHaveBeenCalledTimes(1);
	const said = String(error.mock.calls[0]?.[0]);
	expect(said).toContain("film.mov");
	expect(said).toContain("100 MB");
	expect(said).not.toContain("report.pdf");
});

test("a size has the unit that says most", () => {
	expect(formatFileSize(12)).toBe("12 B");
	expect(formatFileSize(2048)).toBe("2 KB");
	expect(formatFileSize(3 * 1024 * 1024)).toBe("3 MB");
});
