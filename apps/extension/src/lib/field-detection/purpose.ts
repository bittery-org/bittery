/** What a form is filled in for. */
export type Purpose =
	| "signIn"
	| "signUp"
	| "changePassword"
	| "pay"
	| "deliver"
	| "contact"
	| "code"
	| "newsletter";

/** What belongs into a field. Only what an Item can hold has a name here. */
export type FieldValue =
	| "username"
	| "currentPassword"
	| "newPassword"
	| "code"
	| "cardNumber"
	| "cardName"
	| "cardExpiry"
	| "cardExpiryMonth"
	| "cardExpiryYear"
	| "cardCvv"
	| "name"
	| "firstName"
	| "lastName"
	| "email"
	| "phone"
	| "street"
	| "city"
	| "state"
	| "postalCode"
	| "country"
	| "dateOfBirth";

export interface FieldMeaning {
	purpose: Purpose;
	value: FieldValue;
}

export interface FieldDescription {
	/** The type of the control, like `password` or `select-one`. */
	type: string;
	/** What the page wrote, before anybody changed it. */
	autocomplete: string;
	/** Name, id, label and placeholder. */
	words: string;
	/** Not set is -1, as in the DOM. */
	maxLength: number;
	/** Whether a person can see the field and type into it. */
	/** Takes a browser by far the most time, so nobody asks before it matters. */
	isVisible: () => boolean;
}

export interface FormDescription {
	/** Name, id, class and address of the form, its headings and the text of its buttons. */
	words: string;
	/** The text of the button that sends the form. */
	send: string;
	/** In the order of the page. */
	fields: FieldDescription[];
}

/** The names of the HTML standard, as far as an Item has something for them. */
const AUTOCOMPLETE: Record<string, FieldValue> = {
	username: "username",
	"current-password": "currentPassword",
	"new-password": "newPassword",
	"one-time-code": "code",
	"cc-number": "cardNumber",
	"cc-name": "cardName",
	"cc-exp": "cardExpiry",
	"cc-exp-month": "cardExpiryMonth",
	"cc-exp-year": "cardExpiryYear",
	"cc-csc": "cardCvv",
	name: "name",
	"given-name": "firstName",
	"family-name": "lastName",
	email: "email",
	tel: "phone",
	"tel-national": "phone",
	"street-address": "street",
	"address-line1": "street",
	"address-level2": "city",
	"address-level1": "state",
	"postal-code": "postalCode",
	country: "country",
	"country-name": "country",
	bday: "dateOfBirth",
};

/** Names of the standard for which no Item has a value. The page has said so, nobody has to guess. */
const NOTHING_FOR_IT =
	/^(additional-name|honorific-|nickname|organization|address-line[23]|address-level[34]|cc-(given|additional|family)-name|cc-type|transaction-|tel-|bday-|language|sex|url|photo|impp)/;

/**
 * All patterns see lower case words with single spaces and without umlauts, see `plain`.
 * The first one that fits decides, so what is special stands before what is common.
 */
const NO_VALUE =
	/\b(search|suche?n?|suchbegriff|query|filter|captcha|coupon|gutschein\w*|voucher|promo|rabatt\w*|discount|gift ?card|geschenk\w*|einladungs?\w*|invit\w*|referral|comment|kommentar|message|nachricht|subject|betreff|menge|quantity|company|firma|firmen\w*|organi[sz]ation|ust\w*|vat|iban|bic|website|url|domain|anrede|salutation|apartment|address ?(line ?)?2|adresszusatz)\b|^(?!.*\bstr(eet|asse)).*\b(hausn\w*|house ?(number|no))\b/;
/** Fields that only robots fill in. */
const TRAP = /\b(honeypot|leave .*(empty|blank)|leer lassen)\b/;
const NAMES: [FieldValue, RegExp][] = [
	["cardCvv", /\b(cvv2?|cvc2?|csc|cvn|pruefziffer|kartenpruef\w*)\b/],
	[
		"code",
		/\b(otp|totp|2fa|mfa|tan|one ?time|einmal\w*|(verification|authentication|confirmation|security|access|sms|login) ?code|(bestaetigungs|sicherheits|verifizierungs|zugangs|anmelde)code|enter (the |your )?code)\b|^code\b/,
	],
	[
		"cardName",
		/\b(card ?(holder|owner)\w*|name on (the )?card|card ?name|cc ?name|(karten)?inhaber\w*)\b|name auf der karte/,
	],
	[
		"cardExpiryMonth",
		/\b(exp\w*|ablauf\w*|cc|card) ?(month|mm|monat)\b|\bablaufmonat\b/,
	],
	[
		"cardExpiryYear",
		/\b(exp\w*|ablauf\w*|cc|card) ?(year|yyyy|yy|jahr)\b|\bablaufjahr\b/,
	],
	[
		"cardExpiry",
		/\b(expiry|expiration|expires|exp date|cc ?exp|valid (thru|until)|gueltig bis|ablaufdatum|mm (yy|jj)(yy|jj)?)\b/,
	],
	[
		"cardNumber",
		/\b((credit|debit)? ?card ?(number|num|no)|cc ?(number|num)|kartennummer|kreditkarte\w*)\b/,
	],
	[
		"dateOfBirth",
		/\b(birth ?(day|date)?|date of birth|dob|geburts\w*|geb ?dat\w*)\b/,
	],
	[
		"username",
		/\b(user ?(name|id)?|login( ?(name|id|mail))?|benutzer\w*|nutzer\w*|kennung|anmeldename|kunden ?(nummer|nr)|customer (number|id)|member ?(id|number)|mitgliedsnummer|account (name|number|id)|kontonummer)\b/,
	],
	["email", /\b(e ?mail\w*|mail)\b/],
	[
		"phone",
		/\b(phone\w*|tel|telefon\w*|telephone|mobile?( ?\w*nummer)?|mobil\w*|handy\w*|cell)\b/,
	],
	["name", /\b(vor (und )?(nachname|zuname)|first (and )?last name)\b/],
	["firstName", /\b(f ?name|first ?name|given ?name|forename|vorname)\b/],
	[
		"lastName",
		/\b(l ?name|last ?name|family ?name|surname|nachname|familienname)\b/,
	],
	["postalCode", /\b(zip( ?code)?|post(al)? ?code|plz|postleitzahl)\b/],
	["city", /\b(city|town|ort|stadt|wohnort)\b/],
	["state", /\b(state|province|region|county|bundesland|kanton)\b/],
	["country", /\b(country( ?(code|id))?|land)\b/],
	[
		"street",
		/\b(street( ?address)?|strassen?\w*|address( ?(line ?)?1)?|adresse|anschrift)\b/,
	],
	["name", /\b((full|your|ihr|dein) ?name|name)\b/],
];

const OLD_PASSWORD =
	/\b(old|current|existing|alte?s?|aktuelle?s?|bisherige?s?|derzeitige?s?)\b/;
const REPEATED_PASSWORD =
	/\b(confirm\w*|repeat|again|retype|verify|bestaetig\w*|wiederhol\w*|erneut|nochmal\w*)\b/;
const NEW_WORD = /\b(new|neue?s?|create|choose|erstellen|waehlen|festlegen)\b/;

const SIGN_IN = /\b(log ?in|log ?on|sign ?in|anmelde\w*|einloggen)\b/;
const SIGN_UP =
	/\b(sign ?up|get started|free trial|kostenlos testen|regist\w*|join|(create|new|open) (an? |your )?(\w+ )?(account|user|customer)|(konto|account) (anlegen|erstellen|eroeffnen)|neukund\w*)\b/;
const NEXT = /\b(next|continue|weiter|fortfahren)\b/;
const PASSWORD_LOST =
	/\b((lost|forgot(ten)?|reset|recover|change|update) ?(your )?(password|pass)|password ?(reset|recovery)|passwort (vergessen|zuruecksetzen|aendern)|neues passwort)\b/;
const NEWSLETTER =
	/\b(newsletter|subscribe|abonnieren|mailing ?list|rundbrief|infomail)\b/;
const CHECKOUT =
	/\b(checkout|billing|shipping|delivery|kasse|bestell\w*|zahlungspflichtig|liefer\w*|rechnungs\w*)\b/;

const ADDRESS: FieldValue[] = [
	"street",
	"city",
	"state",
	"postalCode",
	"country",
];
const PERSON: FieldValue[] = [
	"name",
	"firstName",
	"lastName",
	"phone",
	"dateOfBirth",
];
const CONTACT: FieldValue[] = [
	"name",
	"firstName",
	"lastName",
	"email",
	"phone",
];

/** Makes `billing[firstName]`, `billing_first_name` and `Straße` readable for the patterns. */
function plain(words: string): string {
	return words
		.replace(/([a-z])([A-Z])/g, "$1 $2")
		.toLowerCase()
		.replaceAll("ä", "ae")
		.replaceAll("ö", "oe")
		.replaceAll("ü", "ue")
		.replaceAll("ß", "ss")
		.replace(/[^a-z0-9]+/g, " ")
		.replace(/([a-z])(\d)/g, "$1 $2")
		.trim();
}

interface Field extends FieldDescription {
	/** What the field says about itself. The form can still decide otherwise. */
	value: FieldValue | "password" | null;
	/** The page named it with `autocomplete`. */
	isNamed: boolean;
	/** It may be a user name without saying so. */
	isUnclear: () => boolean;
	/** The page asks for a new one, so what an Item holds does not belong here. */
	isNew: boolean;
}

function read(description: FieldDescription): Field {
	const { type, autocomplete, isVisible } = description;
	const words = plain(description.words);
	const field: Field = {
		...description,
		words,
		value: null,
		isNamed: false,
		isUnclear: () => false,
		isNew: NEW_WORD.test(words),
	};
	if (type === "search" || TRAP.test(words)) return field;
	const known = (found: Partial<Field>): Field =>
		isVisible() ? { ...field, ...found } : field;

	const tokens = autocomplete.toLowerCase().split(/\s+/);
	const named = tokens.map((token) => AUTOCOMPLETE[token]).find(Boolean);
	const isPassword = type === "password";
	// Some pages write `new-password` at any field, only to keep browsers away.
	const isBelievable = named?.endsWith("Password")
		? isPassword || /\b(pass\w*|kennwort)\b/.test(words)
		: !isPassword || named === "code" || named === "cardCvv";
	if (named && isBelievable) return known({ value: named, isNamed: true });
	if (tokens.some((token) => NOTHING_FOR_IT.test(token))) return field;

	const guess = NAMES.find(([, pattern]) => pattern.test(words))?.[0];
	if (isPassword) {
		const isOther = guess === "code" || guess === "cardCvv";
		return known({ value: isOther ? guess : "password" });
	}
	if (type === "email") return known({ value: "email" });
	if (NO_VALUE.test(words)) return field;
	if (guess) return known({ value: guess });
	if (type === "tel" && !words) return known({ value: "phone" });
	if (!["text", "tel", "number"].includes(type)) return field;
	return { ...field, isUnclear: isVisible };
}

/** Whether somebody could sign in with this field, although the page does not say so. */
export function mayBeLogin(description: FieldDescription): boolean {
	const { value, isUnclear } = read(description);
	return (
		isUnclear() ||
		value === "username" ||
		value === "email" ||
		value === "phone" ||
		value === "password" ||
		value === "currentPassword"
	);
}

/** Four to eight fields in a row that take one character each are one code. */
function findSplitCode(fields: Field[]): void {
	let row: Field[] = [];
	for (const field of [...fields, null]) {
		if (field?.maxLength === 1 && field.isVisible()) {
			row.push(field);
			continue;
		}
		if (row.length >= 4 && row.length <= 8) {
			for (const digit of row) digit.value = "code";
		}
		row = [];
	}
}

/** Says of each password whether it is the one that exists or a new one. */
function tellPasswordsApart(passwords: Field[], isSignUp: boolean): void {
	const unclear: Field[] = [];
	let hasRepeated = false;
	for (const field of passwords) {
		if (field.isNamed) continue;
		if (OLD_PASSWORD.test(field.words)) field.value = "currentPassword";
		else if (REPEATED_PASSWORD.test(field.words) && passwords.length > 1) {
			field.value = "newPassword";
			hasRepeated = true;
		} else if (field.isNew) field.value = "newPassword";
		else unclear.push(field);
	}
	const hasCurrent = passwords.some(({ value }) => value === "currentPassword");
	const isPair =
		passwords.length === 2 && (hasRepeated || unclear.length === 2);
	for (const field of unclear) {
		// Somebody who changes a password gives the old one first.
		const isCurrent =
			!isSignUp && !hasCurrent && !isPair && field === passwords[0];
		field.value = isCurrent ? "currentPassword" : "newPassword";
	}
}

/** The field for the user name stands before the password. The better it says so, the better. */
function findUserName(fields: Field[], passwords: Field[]): Field | undefined {
	const first = passwords.at(0);
	const before = (
		first ? fields.slice(0, fields.indexOf(first)).reverse() : fields
	).filter(({ isNew }) => !isNew);
	return (
		before.find(({ value, isNamed }) => value === "username" && isNamed) ??
		before.find(({ value }) => value === "username") ??
		before.find(({ value }) => value === "email") ??
		before.find(({ value }) => value === "phone") ??
		(first && before.find(({ isUnclear }) => isUnclear()))
	);
}

/**
 * Says for each field of a form what it is for, or `null` for nothing.
 *
 * What the page says itself counts first, then the type, then name and label. The form decides the
 * rest: next to a new password an email address belongs to a new Account and not to a login. This
 * decides nothing about secrets.
 */
export function fieldPurposes(form: FormDescription): (FieldMeaning | null)[] {
	const words = plain(form.words);
	const fields = form.fields.map(read);
	findSplitCode(fields);

	const has = (...values: FieldValue[]) =>
		new Set(
			fields
				.map(({ value }) => value)
				.filter((value) => values.includes(value as FieldValue)),
		).size;
	const isPayment = has("cardNumber") > 0;
	if (isPayment) {
		for (const field of fields) {
			// "Sicherheitscode" is the number on a card and also the code of a second factor.
			if (field.value === "code" && !field.isNamed) field.value = "cardCvv";
			else if (field.value === "name" && !has(...ADDRESS))
				field.value = "cardName";
		}
	}

	const passwords = fields.filter(
		({ value }) => value === "password" || value?.endsWith("Password"),
	);
	const isSignUp =
		SIGN_UP.test(plain(form.send)) ||
		(SIGN_UP.test(words) && !SIGN_IN.test(words)) ||
		(passwords.length > 0 &&
			has(...PERSON) - has("phone") + has(...ADDRESS) > 0);
	tellPasswordsApart(passwords, isSignUp);

	const isCheckout = CHECKOUT.test(words) || isPayment;
	const isNewsletter = !passwords.length && NEWSLETTER.test(words);
	const hasAddress = has(...ADDRESS) >= 2;
	const isChange =
		PASSWORD_LOST.test(words) ||
		(has("currentPassword") > 0 && has("newPassword") > 0);
	const userName = findUserName(fields, passwords);
	// One field alone says too little: it can be a newsletter that does not say so.
	const isContact = !passwords.length && has(...CONTACT) >= 2;

	let account: Purpose | null = null;
	if (has("newPassword")) {
		account =
			isChange || !(userName || has(...CONTACT, ...ADDRESS, "dateOfBirth"))
				? "changePassword"
				: "signUp";
	} else if (has("currentPassword")) account = "signIn";
	else if (isNewsletter || hasAddress || isPayment || has("code"))
		account = null;
	else if (userName) {
		const isAlone = fields.every(
			({ value, isUnclear }) =>
				(!value || value === userName.value) && !isUnclear(),
		);
		if (PASSWORD_LOST.test(words)) account = "changePassword";
		else if (isSignUp) account = "signUp";
		else if (userName.isNamed && userName.value === "username")
			account = "signIn";
		else if (isAlone && (SIGN_IN.test(words) || NEXT.test(words)))
			account = "signIn";
	}

	return fields.map((field) => {
		const { value } = field;
		if (value?.endsWith("Password") && account) {
			return { purpose: account, value: value as FieldValue };
		}
		const isLogin =
			account === "signIn" || (account === "changePassword" && value);
		if (account && isLogin && field === userName) {
			return { purpose: account, value: "username" };
		}
		if (value === "username") {
			return account === "signUp" ? { purpose: "signUp", value } : null;
		}
		if (!value || value === "password") return null;
		if (value === "code") return { purpose: "code", value };
		if (value.startsWith("card")) return { purpose: "pay", value };
		if (isNewsletter || NEWSLETTER.test(field.words)) {
			return { purpose: "newsletter", value };
		}
		if (account === "signUp" && !isCheckout)
			return { purpose: "signUp", value };
		if (hasAddress) return { purpose: "deliver", value };
		return isContact && CONTACT.includes(value)
			? { purpose: "contact", value }
			: null;
	});
}
