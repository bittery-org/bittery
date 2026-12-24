import { expect, test } from "bun:test";
import { knockAt } from "./knock";

const answers = (status: number, body: unknown) => async () =>
	typeof body === "string"
		? new Response(body, { status })
		: Response.json(body, { status });

test("only the answer of the lock means that the Server is closed", async () => {
	for (const [answer, expected] of [
		[answers(403, { code: "SERVER_CLOSED" }), "closed"],
		[answers(200, { allowPublicSignup: false }), "open"],
		[answers(403, { code: "FORBIDDEN" }), "unclear"],
		[answers(403, "<h1>Forbidden</h1>"), "unclear"],
		[answers(200, "<h1>Welcome to this Wi-Fi</h1>"), "unclear"],
		[answers(200, {}), "unclear"],
		[answers(502, { code: "SERVER_CLOSED" }), "unclear"],
		[() => Promise.reject(new TypeError("Failed to fetch")), "unclear"],
	] as const) {
		const asked: string[] = [];
		const knocked = await knockAt("https://bittery.example", (request) => {
			asked.push(request.url);
			return answer();
		});
		expect(knocked).toBe(expected);
		expect(asked).toEqual([
			"https://bittery.example/api/v1/auth/registration-status",
		]);
	}
});
