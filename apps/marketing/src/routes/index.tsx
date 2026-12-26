import { GITHUB_REPO } from "@bittery/shared/releases";
import { createFileRoute } from "@tanstack/react-router";
import { BentoGrid } from "@/components/landing/bento-grid";
import { FAQSection, faqs } from "@/components/landing/faq-section";
import { FinalCta } from "@/components/landing/final-cta";
import { Hero } from "@/components/landing/hero";
import { HowItWorks } from "@/components/landing/how-it-works";
import { PlatformsStrip } from "@/components/landing/platforms-strip";
import { ReceiptsSection } from "@/components/landing/receipts-section";
import { TrustStrip } from "@/components/landing/trust-strip";
import { seo } from "@/lib/seo";
import { siteUrl } from "@/lib/urls";

function structuredData(data: Record<string, unknown>) {
	return {
		type: "application/ld+json",
		children: JSON.stringify({ "@context": "https://schema.org", ...data }),
	};
}

export const Route = createFileRoute("/")({
	component: LandingPage,
	head: () => ({
		meta: seo({
			title: "Bittery — Zero-Knowledge Password Manager",
			description:
				"The password manager, redesigned. End-to-end encrypted with a Rust crypto core, open source, and hosted on your own server. Import from 1Password, Bitwarden, or KeePassXC in minutes.",
		}),
		scripts: [
			structuredData({
				"@type": "Organization",
				name: "Bittery",
				url: siteUrl(),
				logo: siteUrl("/logo.png"),
				sameAs: [`https://github.com/${GITHUB_REPO}`],
			}),
			structuredData({
				"@type": "SoftwareApplication",
				name: "Bittery",
				url: siteUrl(),
				applicationCategory: "SecurityApplication",
				operatingSystem: "macOS, Windows, Linux, Web",
				description:
					"Zero-knowledge password manager with end-to-end encryption, a Rust crypto core, and apps for desktop, web, and browser extensions.",
			}),
			structuredData({
				"@type": "FAQPage",
				mainEntity: faqs.map((faq) => ({
					"@type": "Question",
					name: faq.question,
					acceptedAnswer: { "@type": "Answer", text: faq.answer },
				})),
			}),
		],
	}),
});

function LandingPage() {
	return (
		<div className="overflow-hidden">
			<Hero />
			<TrustStrip />
			<BentoGrid />
			<ReceiptsSection />
			<HowItWorks />
			<PlatformsStrip />
			<FAQSection />
			<FinalCta />
		</div>
	);
}
