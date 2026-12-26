import {
	createRootRoute,
	HeadContent,
	Scripts,
	useRouterState,
} from "@tanstack/react-router";
import type { ReactNode } from "react";
import type { Lang } from "../site/language";
import { NotFoundPage } from "../site/pages";

/** The own choice counts, or else the system. It has to be known before the first picture. */
const THEME = `(function () {
	var theme;
	try { theme = localStorage.getItem("theme"); } catch (e) {}
	document.documentElement.dataset.theme = theme || (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
})();`;

const useLang = (): Lang =>
	useRouterState({
		select: ({ location }) =>
			/^\/de(\/|$)/.test(location.pathname) ? "de" : "en",
	});

export const Route = createRootRoute({
	head: () => ({
		meta: [
			{ charSet: "utf-8" },
			{
				name: "viewport",
				content: "width=device-width, initial-scale=1, viewport-fit=cover",
			},
			{ name: "color-scheme", content: "dark light" },
		],
		links: [
			{ rel: "icon", type: "image/svg+xml", href: "/favicon.svg" },
			{ rel: "icon", sizes: "32x32", href: "/favicon.ico" },
			{ rel: "apple-touch-icon", href: "/apple-touch-icon.png" },
			{ rel: "manifest", href: "/site.webmanifest" },
		],
	}),
	shellComponent: Document,
	notFoundComponent: () => <NotFoundPage lang={useLang()} />,
});

function Document({ children }: { children: ReactNode }) {
	return (
		<html lang={useLang()} data-theme="dark">
			<head>
				<HeadContent />
				{/* biome-ignore lint/security/noDangerouslySetInnerHtml: our own script */}
				<script dangerouslySetInnerHTML={{ __html: THEME }} />
			</head>
			<body>
				{children}
				<Scripts />
			</body>
		</html>
	);
}
