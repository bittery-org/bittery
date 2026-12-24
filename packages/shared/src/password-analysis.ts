/** Which passwords are weak, reused or old, and what that means for the Account. */

import zxcvbn from "zxcvbn";
import type { PublicDecryptedItem } from "./types";

/**
 * Password strength levels
 */
export type PasswordStrength =
	"very-weak" | "weak" | "fair" | "strong" | "very-strong";

/**
 * Password analysis result for a single password
 */
export interface PasswordAnalysis {
	strength: PasswordStrength;
	score: number; // 0-4 from zxcvbn
	crackTime: string; // Human-readable crack time
	crackTimeSeconds: number;
	feedback: {
		warning: string;
		suggestions: string[];
	};
}

/**
 * Password issue types
 */
export type PasswordIssueType = "weak" | "reused" | "old";

/**
 * A password with an identified issue
 */
export interface PasswordIssue {
	item: PublicDecryptedItem;
	issueType: PasswordIssueType;
	analysis?: PasswordAnalysis;
	reusedCount?: number;
	daysSinceUpdate?: number;
}

/**
 * Overall security report for all passwords
 */
export interface SecurityReport {
	totalPasswords: number;
	weakPasswords: PasswordIssue[];
	reusedPasswords: PasswordIssue[];
	oldPasswords: PasswordIssue[];
	averageStrength: number; // 0-4
	securityScore: number; // 0-100
	recommendations: SecurityRecommendation[];
}

/**
 * Security recommendation
 */
export type SecurityRecommendationKey =
	| "weak_passwords"
	| "reused_passwords"
	| "old_passwords"
	| "good_practices"
	| "add_passwords";

export interface SecurityRecommendation {
	priority: "high" | "medium" | "low";
	key: SecurityRecommendationKey;
	count?: number;
	actionable: boolean;
}

/**
 * Maps zxcvbn score (0-4) to strength level
 */
function scoreToStrength(score: number): PasswordStrength {
	switch (score) {
		case 0:
			return "very-weak";
		case 1:
			return "weak";
		case 2:
			return "fair";
		case 3:
			return "strong";
		case 4:
			return "very-strong";
		default:
			return "very-weak";
	}
}

/**
 * Maps strength level to text color for UI
 */
export function strengthToTextColor(strength: PasswordStrength): string {
	switch (strength) {
		case "very-weak":
			return "text-red-500";
		case "weak":
			return "text-orange-500";
		case "fair":
			return "text-yellow-500";
		case "strong":
			return "text-lime-500";
		case "very-strong":
			return "text-green-500";
		default:
			return "text-gray-500";
	}
}

/**
 * Maps strength level to human-readable label
 */
export function strengthToLabel(strength: PasswordStrength): string {
	switch (strength) {
		case "very-weak":
			return "Very Weak";
		case "weak":
			return "Weak";
		case "fair":
			return "Fair";
		case "strong":
			return "Strong";
		case "very-strong":
			return "Very Strong";
		default:
			return "Unknown";
	}
}

/**
 * Calculate days since a date
 */
function daysSince(date: string | Date): number {
	const d = typeof date === "string" ? new Date(date) : date;
	const now = new Date();
	const diff = now.getTime() - d.getTime();
	return Math.floor(diff / (1000 * 60 * 60 * 24));
}

/**
 * Threshold for considering a password "old" (in days)
 */
const OLD_PASSWORD_THRESHOLD_DAYS = 365; // 1 year

/**
 * Threshold for weak password score
 */
const WEAK_PASSWORD_THRESHOLD = 2; // Score below 2 is considered weak

/**
 * Analyze a single password using zxcvbn
 *
 * @param password - The password to analyze
 * @returns Password analysis including strength, score, crack time, and feedback
 */
function analyzePassword(password: string): PasswordAnalysis {
	const result = zxcvbn(password);

	return {
		strength: scoreToStrength(result.score),
		score: result.score,
		crackTime: result.crack_times_display
			.offline_slow_hashing_1e4_per_second as string,
		crackTimeSeconds: result.crack_times_seconds
			.offline_slow_hashing_1e4_per_second as number,
		feedback: {
			warning: result.feedback.warning || "",
			suggestions: result.feedback.suggestions || [],
		},
	};
}

/**
 * Generate security recommendations based on the analysis
 */
/** Whether somebody could guess this password. */
export function isWeakPassword(password: string): boolean {
	return zxcvbn(password).score < WEAK_PASSWORD_THRESHOLD;
}

/** A longer one takes too long to look at, and is not easier to guess. */
const RATED_LENGTH = 72;

/** What a person reads about a password they are choosing. A strong one is long as well. */
export function ratePassword(password: string): "weak" | "fair" | "strong" {
	const { score } = zxcvbn(password.slice(0, RATED_LENGTH));
	if (score < 3) return "weak";
	return score === 4 && password.length >= 14 ? "strong" : "fair";
}

function generateRecommendations(
	weakCount: number,
	reusedCount: number,
	oldCount: number,
	totalPasswords: number,
): SecurityRecommendation[] {
	const recommendations: SecurityRecommendation[] = [];

	if (weakCount > 0) {
		recommendations.push({
			priority: "high",
			key: "weak_passwords",
			count: weakCount,
			actionable: true,
		});
	}

	if (reusedCount > 0) {
		recommendations.push({
			priority: "high",
			key: "reused_passwords",
			count: reusedCount,
			actionable: true,
		});
	}

	if (oldCount > 0) {
		recommendations.push({
			priority: "medium",
			key: "old_passwords",
			count: oldCount,
			actionable: true,
		});
	}

	if (totalPasswords > 0 && weakCount === 0 && reusedCount === 0) {
		recommendations.push({
			priority: "low",
			key: "good_practices",
			actionable: false,
		});
	}

	if (totalPasswords === 0) {
		recommendations.push({
			priority: "low",
			key: "add_passwords",
			actionable: false,
		});
	}

	return recommendations;
}

/**
 * Calculate an overall security score (0-100)
 */
function calculateSecurityScore(
	totalPasswords: number,
	weakCount: number,
	reusedCount: number,
	oldCount: number,
	averageStrength: number,
): number {
	if (totalPasswords === 0) return 100;

	// Start with base score from average strength (0-4 -> 0-50 points)
	let score = (averageStrength / 4) * 50;

	// Deduct points for weak passwords (up to 25 points)
	const weakPenalty = Math.min(25, (weakCount / totalPasswords) * 50);
	score -= weakPenalty;

	// Deduct points for reused passwords (up to 15 points)
	const reusedPenalty = Math.min(15, (reusedCount / totalPasswords) * 30);
	score -= reusedPenalty;

	// Deduct points for old passwords (up to 10 points)
	const oldPenalty = Math.min(10, (oldCount / totalPasswords) * 20);
	score -= oldPenalty;

	// Bonus for having no issues
	if (weakCount === 0 && reusedCount === 0) {
		score += 25;
	}

	return Math.max(0, Math.min(100, Math.round(score)));
}

/** The report over the passwords of all Logins. zxcvbn takes its time, so memoize the result. */
export function reportPasswordSecurity(
	items: readonly PublicDecryptedItem[],
): SecurityReport {
	// Filter to only login items with passwords
	const loginItems = items.filter(
		(item) => item.category === "login" && item.password,
	);

	if (loginItems.length === 0) {
		return {
			totalPasswords: 0,
			weakPasswords: [],
			reusedPasswords: [],
			oldPasswords: [],
			averageStrength: 0,
			securityScore: 100,
			recommendations: generateRecommendations(0, 0, 0, 0),
		};
	}

	// Analyze all passwords
	const analysisMap = new Map<string, PasswordAnalysis>();
	const passwordToItems = new Map<string, PublicDecryptedItem[]>();

	for (const item of loginItems) {
		// biome-ignore lint/style/noNonNullAssertion: We know password is defined here
		const password = item.password!;

		// Get or compute analysis
		if (!analysisMap.has(password)) {
			analysisMap.set(password, analyzePassword(password));
		}

		// Track password reuse
		const existing = passwordToItems.get(password) || [];
		existing.push(item);
		passwordToItems.set(password, existing);
	}

	// Identify weak passwords
	const weakPasswords: PasswordIssue[] = [];
	for (const item of loginItems) {
		// biome-ignore lint/style/noNonNullAssertion: We know password is defined here
		const analysis = analysisMap.get(item.password!);
		if (analysis && analysis.score < WEAK_PASSWORD_THRESHOLD) {
			weakPasswords.push({
				item,
				issueType: "weak",
				analysis,
			});
		}
	}

	// Identify reused passwords
	const reusedPasswords: PasswordIssue[] = [];
	for (const [password, items] of passwordToItems) {
		if (items.length > 1) {
			const analysis = analysisMap.get(password);
			for (const item of items) {
				reusedPasswords.push({
					item,
					issueType: "reused",
					analysis,
					reusedCount: items.length,
				});
			}
		}
	}

	// Identify old passwords
	const oldPasswords: PasswordIssue[] = [];
	for (const item of loginItems) {
		const days = daysSince(item.updatedAt);
		if (days > OLD_PASSWORD_THRESHOLD_DAYS) {
			// biome-ignore lint/style/noNonNullAssertion: We know password is defined here
			const analysis = analysisMap.get(item.password!);
			oldPasswords.push({
				item,
				issueType: "old",
				analysis,
				daysSinceUpdate: days,
			});
		}
	}

	// Calculate average strength
	let totalStrength = 0;
	for (const analysis of analysisMap.values()) {
		totalStrength += analysis.score;
	}
	const averageStrength =
		analysisMap.size > 0 ? totalStrength / analysisMap.size : 0;

	// Calculate security score
	const securityScore = calculateSecurityScore(
		loginItems.length,
		weakPasswords.length,
		reusedPasswords.length,
		oldPasswords.length,
		averageStrength,
	);

	// Generate recommendations
	const recommendations = generateRecommendations(
		weakPasswords.length,
		reusedPasswords.length,
		oldPasswords.length,
		loginItems.length,
	);

	return {
		totalPasswords: loginItems.length,
		weakPasswords,
		reusedPasswords,
		oldPasswords,
		averageStrength,
		securityScore,
		recommendations,
	};
}
