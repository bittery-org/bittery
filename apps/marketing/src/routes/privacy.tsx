import { createFileRoute } from "@tanstack/react-router";
import { Shield } from "lucide-react";
import { motion } from "motion/react";
import { seo } from "@/lib/seo";

export const Route = createFileRoute("/privacy")({
	component: PrivacyPage,
	head: () => ({
		meta: seo({
			title: "Privacy Policy — Bittery",
			description:
				"Bittery's privacy policy. Your data stays on your own server, and this website collects next to nothing.",
		}),
	}),
});

const lastUpdated = "December 23, 2026";

const sections = [
	{
		title: "1. Introduction",
		content: `Bittery is a zero-knowledge password manager made by Bittery Software ("we", "us", "our"), a sole proprietorship registered in Germany. Bittery is software that people run on their own server. We do not run a hosted service.

This Privacy Policy covers this website and the messages you send us.`,
	},
	{
		title: "2. Your data in Bittery",
		content: `Your account, your vaults and everything in them stay on your devices and on the server you use. None of it reaches us, and we collect nothing about you or your server.

Whoever runs your server is responsible for the data on it. Ask them about how it is stored, how long it is kept and how to delete it.

What the server stores of your vaults cannot be read there:

• All vault data (passwords, secure notes, credit cards, identities, TOTP secrets) is encrypted on your device using AES-256-GCM before it is sent to the server.
• Your Master Password and Secret Key never leave your device in plaintext. Authentication uses the SRP-6a protocol, which verifies your identity without ever seeing your password.
• When you share a vault, the server tells your app the key of the other person. Somebody who controls the server at that moment could misuse this to read that vault. The documentation explains how two people can check it.
• Nobody can reset your Master Password for you.`,
	},
	{
		title: "3. Information we collect",
		content: `This website: To deliver a page, the web server processes technical data of your request, such as your IP address, the time and your browser.

Messages: If you write to us, we receive your email address and what you write, and use it to answer you.

We do not sell, rent, or share your personal information with third parties for their marketing purposes.`,
	},
	{
		title: "4. Cookies and tracking",
		content:
			"This website stores one cookie, which remembers whether you chose the light or the dark theme. We do not use tracking cookies, analytics trackers, or advertising pixels.",
	},
	{
		title: "5. Third-party services",
		content: `• Infrastructure providers host this website and our email on our behalf and are bound by data processing agreements.
• Downloads, source code, issues and discussions are on GitHub. If you follow such a link, the privacy policy of GitHub applies.`,
	},
	{
		title: "6. Your rights",
		content: `Under the EU General Data Protection Regulation (GDPR) and applicable laws, you have the right to:

• Access: Request a copy of the personal data we hold about you.
• Rectification: Request correction of inaccurate personal data.
• Erasure: Request deletion of your personal data.
• Restriction: Request that we restrict processing of your personal data.
• Objection: Object to processing of your personal data.
• Withdraw consent: Where processing is based on consent, you may withdraw it at any time.

To exercise any of these rights, contact us at privacy@bittery.com. We will respond within 30 days as required by GDPR.`,
	},
	{
		title: "7. Changes to this policy",
		content:
			"We may update this Privacy Policy from time to time. The date at the top of this page shows when it changed last.",
	},
	{
		title: "8. Contact us",
		content: `If you have questions or concerns about this Privacy Policy or our data practices, please contact us:

Bittery Software
Email: privacy@bittery.com
Website: https://bittery.com

You also have the right to lodge a complaint with your local data protection authority.`,
	},
];

function PrivacyPage() {
	return (
		<>
			{/* ─── Hero ─────────────────────────────────────────────── */}
			<section className="relative overflow-hidden pt-28 pb-16 sm:pt-36 sm:pb-20">
				<div className="pointer-events-none absolute inset-0 overflow-hidden">
					<div className="absolute top-0 right-0 h-150 w-150 translate-x-1/3 -translate-y-1/3 rounded-full bg-primary/4 blur-3xl" />
					<div className="absolute bottom-0 left-0 h-100 w-100 -translate-x-1/3 translate-y-1/3 rounded-full bg-primary/3 blur-3xl" />
				</div>

				<div className="relative mx-auto max-w-3xl px-4">
					<motion.div
						className="text-center"
						initial={{ opacity: 0, y: 20 }}
						animate={{ opacity: 1, y: 0 }}
						transition={{ duration: 0.6, ease: "easeOut" }}
					>
						<div className="mb-4 inline-flex items-center gap-2 rounded-full border border-primary/15 bg-primary/8 px-3 py-1 font-medium text-primary text-xs">
							<Shield className="size-3.5" />
							Privacy Policy
						</div>
						<h1 className="font-bold font-display text-3xl tracking-tight sm:text-4xl lg:text-5xl">
							Your privacy, <span className="text-primary">our priority.</span>
						</h1>
						<p className="mx-auto mt-4 max-w-lg text-base text-muted-foreground leading-relaxed sm:text-lg">
							Your data stays on your own server. Here's what this website
							handles.
						</p>
						<p className="mt-4 text-muted-foreground text-sm">
							Last updated: {lastUpdated}
						</p>
					</motion.div>
				</div>
			</section>

			{/* ─── Policy content ──────────────────────────────────── */}
			<section className="px-4 pt-8 pb-16 sm:pt-12 sm:pb-20">
				<div className="mx-auto max-w-3xl">
					<div className="space-y-8">
						{sections.map((section, i) => (
							<motion.div
								key={section.title}
								className="rounded-2xl border border-border/60 bg-card p-6 sm:p-8"
								initial={{ opacity: 0, y: 12 }}
								whileInView={{ opacity: 1, y: 0 }}
								viewport={{ once: true, margin: "-60px" }}
								transition={{ duration: 0.4, delay: Math.min(i * 0.03, 0.2) }}
							>
								<h2 className="mb-4 font-display font-semibold text-foreground text-lg sm:text-xl">
									{section.title}
								</h2>
								<div className="space-y-3 text-muted-foreground text-sm leading-relaxed sm:text-base">
									{section.content.split("\n\n").map((paragraph) => {
										const lines = paragraph.split("\n");
										const bulletLines = lines.filter((l) => l.startsWith("•"));
										const textLines = lines.filter((l) => !l.startsWith("•"));

										if (bulletLines.length === 0) {
											return <p key={paragraph.slice(0, 40)}>{paragraph}</p>;
										}

										return (
											<div key={paragraph.slice(0, 40)}>
												{textLines.length > 0 && (
													<p className="mb-2">{textLines.join(" ")}</p>
												)}
												<ul className="list-disc space-y-1.5 pl-5">
													{bulletLines.map((line) => (
														<li key={line.slice(2, 42)}>
															{line.replace(/^• ?/, "")}
														</li>
													))}
												</ul>
											</div>
										);
									})}
								</div>
							</motion.div>
						))}
					</div>
				</div>
			</section>
		</>
	);
}
