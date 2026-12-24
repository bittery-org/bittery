import { m } from "@bittery/i18n/paraglide/messages";

/** The kinds of phone numbers are stored in English. Whatever somebody wrote themselves stays. */
export function phoneLabel(label: string): string {
	switch (label) {
		case "Mobile":
			return m.vaults_detail_items_form_identity_phone_type_mobile();
		case "Home":
			return m.vaults_detail_items_form_identity_phone_type_home();
		case "Work":
			return m.vaults_detail_items_form_identity_phone_type_work();
		case "Other":
			return m.vaults_detail_items_form_identity_phone_type_other();
		default:
			return label;
	}
}
