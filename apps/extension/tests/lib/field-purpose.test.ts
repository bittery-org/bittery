import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { recognizeFields } from "../../src/lib/field-detection/recognize";
import { openPage } from "../page";

const FORMS = `${import.meta.dir}/forms`;

/** For each page the fields that mean something. Every other field on it means nothing. */
const EXPECTED: Record<string, Record<string, string>> = {
	"wordpress-login": {
		user_login: "signIn username",
		user_pass: "signIn currentPassword",
	},
	"wordpress-register": {
		user_login: "signUp username",
		user_email: "signUp email",
	},
	"wordpress-lost-password": { user_login: "changePassword username" },
	"wordpress-reset-password": { pass1: "changePassword newPassword" },
	"wordpress-comment": { author: "contact name", email: "contact email" },
	"woocommerce-account": {
		username: "signIn username",
		password: "signIn currentPassword",
		reg_email: "signUp email",
		reg_password: "signUp newPassword",
	},
	"woocommerce-checkout": {
		billing_first_name: "deliver firstName",
		billing_last_name: "deliver lastName",
		billing_country: "deliver country",
		billing_address_1: "deliver street",
		billing_postcode: "deliver postalCode",
		billing_city: "deliver city",
		billing_phone: "deliver phone",
		billing_email: "deliver email",
		account_password: "signUp newPassword",
	},
	"shopware-login": {
		loginMail: "signIn username",
		loginPassword: "signIn currentPassword",
	},
	"shopware-register": {
		personalFirstName: "signUp firstName",
		personalLastName: "signUp lastName",
		personalMail: "signUp email",
		personalPassword: "signUp newPassword",
		billingAddressAddressStreet: "signUp street",
		billingAddressAddressZipcode: "signUp postalCode",
		billingAddressAddressCity: "signUp city",
		billingAddressAddressCountry: "signUp country",
	},
	"shopify-login": {
		CustomerEmail: "signIn username",
		CustomerPassword: "signIn currentPassword",
	},
	"shopify-checkout": {
		email: "deliver email",
		Select0: "deliver country",
		TextField0: "deliver firstName",
		TextField1: "deliver lastName",
		"shipping-address1": "deliver street",
		TextField3: "deliver city",
		TextField4: "deliver postalCode",
	},
	"magento-login": {
		email: "signIn username",
		pass: "signIn currentPassword",
	},
	"magento-register": {
		firstname: "signUp firstName",
		lastname: "signUp lastName",
		email_address: "signUp email",
		password: "signUp newPassword",
		"password-confirmation": "signUp newPassword",
	},
	"steps-1-user-name": { identifierId: "signIn username" },
	"steps-2-password": { Passwd: "signIn currentPassword" },
	"steps-3-code": { totpPin: "code code" },
	"steps-all-in-one-page": { i0116: "signIn username" },
	"german-user-name-first": { kennung: "signIn username" },
	"google-beside-password": {
		session_email: "signIn username",
		session_password: "signIn currentPassword",
	},
	"code-in-six-fields": {
		d1: "code code",
		d2: "code code",
		d3: "code code",
		d4: "code code",
		d5: "code code",
		d6: "code code",
	},
	"code-in-six-fields-without-form": {
		z1: "code code",
		z2: "code code",
		z3: "code code",
		z4: "code code",
	},
	"code-by-sms": { feld7: "code code" },
	"login-with-code": {
		u: "signIn username",
		p: "signIn currentPassword",
		t: "code code",
	},
	"change-password": {
		old: "changePassword currentPassword",
		new: "changePassword newPassword",
		again: "changePassword newPassword",
	},
	"change-password-german": {
		pw_a: "changePassword currentPassword",
		pw_b: "changePassword newPassword",
		pw_c: "changePassword newPassword",
	},
	"change-password-without-words": {
		x1: "changePassword currentPassword",
		x2: "changePassword newPassword",
		x3: "changePassword newPassword",
	},
	"reset-password": {
		email: "changePassword username",
		password: "changePassword newPassword",
		"password-confirm": "changePassword newPassword",
	},
	"confirm-password": { sudo_password: "signIn currentPassword" },
	"newsletter-beside-login": {
		kunde: "signIn username",
		kennwort: "signIn currentPassword",
		"nl-email": "newsletter email",
	},
	"newsletter-with-name": {
		FNAME: "newsletter firstName",
		EMAIL: "newsletter email",
	},
	"search-fields": {},
	"search-beside-login-without-form": {
		"dlg-user": "signIn username",
		"dlg-pass": "signIn currentPassword",
		"foot-mail": "newsletter email",
	},
	"one-form-for-everything": {
		ctl00_Main_UserName: "signIn username",
		ctl00_Main_Password: "signIn currentPassword",
		ctl00_Foot_txtMail: "newsletter email",
	},
	"card-and-address": {
		full: "deliver name",
		mail: "deliver email",
		adr: "deliver street",
		city: "deliver city",
		state: "deliver state",
		zip: "deliver postalCode",
		cname: "pay cardName",
		ccnum: "pay cardNumber",
		expmonth: "pay cardExpiryMonth",
		expyear: "pay cardExpiryYear",
		cvv: "pay cardCvv",
	},
	"card-german": {
		k1: "pay cardName",
		k2: "pay cardNumber",
		k3: "pay cardExpiry",
		k4: "pay cardCvv",
	},
	"card-by-autocomplete": {
		f1: "pay cardName",
		f2: "pay cardNumber",
		f3: "pay cardExpiryMonth",
		f4: "pay cardExpiryYear",
		f5: "pay cardCvv",
	},
	"gift-card": {},
	"delivery-german": {
		a1: "deliver firstName",
		a2: "deliver lastName",
		a3: "deliver street",
		a5: "deliver postalCode",
		a6: "deliver city",
		a7: "deliver phone",
		a8: "deliver dateOfBirth",
	},
	"without-labels": {
		feld_a: "signIn username",
		feld_b: "signIn currentPassword",
	},
	"without-any-words": {
		i1: "signIn username",
		i2: "signIn currentPassword",
	},
	"trap-beside-login": {
		login: "signIn username",
		secret: "signIn currentPassword",
	},
	"trap-at-sign-up": { mail: "signUp email", pw: "signUp newPassword" },
	bank: { b1: "signIn username", b2: "signIn currentPassword" },
	contact: { c1: "contact name", c2: "contact email", c3: "contact phone" },
	"phone-login": { phone: "signIn username", pass: "signIn currentPassword" },
	"sign-up-german": {
		r1: "signUp username",
		r2: "signUp email",
		r3: "signUp newPassword",
		r4: "signUp newPassword",
	},
	"sign-up-with-one-field": { e: "signUp email" },
	"change-email": { p: "signIn currentPassword" },
	"checkout-as-guest": {
		m: "deliver email",
		n: "deliver name",
		s: "deliver street",
		z: "deliver postalCode",
		o: "deliver city",
	},
	"reset-password-with-code": {
		c: "code code",
		p: "changePassword newPassword",
	},
};

test("every page has a line in the table", () => {
	const pages = readdirSync(FORMS).map((file) => file.replace(".html", ""));
	expect(pages.sort()).toEqual(Object.keys(EXPECTED).sort());
});

for (const [page, expected] of Object.entries(EXPECTED)) {
	test(page, () => {
		openPage(readFileSync(`${FORMS}/${page}.html`, "utf8"));
		const found = recognizeFields(document).map(
			({ input, meaning }) =>
				[input.id, `${meaning.purpose} ${meaning.value}`] as const,
		);
		expect(Object.fromEntries(found)).toEqual(expected);
	});
}
