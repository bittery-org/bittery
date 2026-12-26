import { afterEach, expect, test } from "bun:test";
import { waitFor } from "@testing-library/react";
import {
	cleanup,
	login,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

const { ItemsProvider } = await import("../items/items-provider");
const { PasswordReportProvider, usePasswordReport } = await import(
	"./password-reports"
);

afterEach(cleanup);

function ToDo() {
	const report = usePasswordReport();
	return <output>{report ? String(report.toDo) : "still looking"}</output>;
}

test("nobody hears that all passwords are strong before Bittery has looked at each", async () => {
	const account = await openAccounts("mine");
	const strong = (index: number) =>
		login(`Shop ${index}`, "Home", {
			password: `${index}-vK7#qLw9!tRz2${index * 7919}xB`,
		});
	account.render(
		<ItemsProvider>
			<PasswordReportProvider>
				<ToDo />
			</PasswordReportProvider>
		</ItemsProvider>,
	);
	const said = () => screen.getByRole("status").textContent;
	await account.show([vault("Home")], [strong(0)]);
	await waitFor(() => expect(said()).toBe("0"));

	const many = Array.from({ length: 40 }, (_, index) => strong(index));
	const weak = login("Forum", "Home", { password: "password1" });
	await account.show([vault("Home")], [...many, weak]);
	expect(said()).toBe("still looking");
	await waitFor(() => expect(said()).toBe("1"), { timeout: 10_000 });

	// One that changes takes nothing off the page.
	const other = login("Forum", "Home", { password: "letmein" });
	await account.show([vault("Home")], [...many, other]);
	expect(said()).toBe("1");
	await account.runtime.close();
}, 20_000);
