import type { PageValue } from "@bittery/client-runtime/client";
import type { useI18n } from "@/providers/i18n-provider";

type Messages = ReturnType<typeof useI18n>["m"];

/** So that somebody reads what goes into a page before it does. */
export function namesOf(values: readonly PageValue[], m: Messages): string {
	const names: Record<PageValue, () => string> = {
		userName: m.item_step_username,
		password: m.item_step_password,
		oneTimeCode: m.item_step_code,
		cardNumber: m.item_step_number,
		cardName: m.item_value_holder,
		cardExpiry: m.item_step_expiry,
		cardCvv: m.item_step_cvv,
		name: m.item_value_name,
		firstName: m.form_first_name,
		lastName: m.form_last_name,
		email: m.item_value_email,
		phone: m.item_value_phone,
		street: m.form_street,
		city: m.form_city,
		state: m.form_state,
		postalCode: m.form_zip,
		country: m.form_country,
		dateOfBirth: m.item_value_birthday,
	};
	return values.map((value) => names[value]()).join(", ");
}
