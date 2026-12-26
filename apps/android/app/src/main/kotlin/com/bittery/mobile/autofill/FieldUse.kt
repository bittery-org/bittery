package com.bittery.mobile.autofill

/** What a Login has for a field of another app or of a website. */
enum class FieldUse {
	UserName,
	Password,
	Code,
	NewPassword,

	/** For a new Account. Nothing is filled in there, but it belongs to what is saved. */
	NewUserName,
}

/** A field as Android describes it, whether a browser or an app has made it. */
class AskedField(
	/** Name, id, label and placeholder. */
	val words: String,
	val kind: Kind = Kind.Text,
	/** What the app or the website says itself: `autocomplete`, or the hints of Android. */
	val named: List<String> = emptyList(),
	/** 0 when nobody says it. */
	val maxLength: Int = 0,
) {
	enum class Kind { Text, Email, Password, Search, Other }
}

private val USER_NAMES = setOf("username", "newusername", "webauthn")
private val PASSWORDS = setOf("password", "currentpassword")
private val NEW_PASSWORDS = setOf("newpassword")
private val CODES = setOf("onetimecode", "smsotpcode", "2faappotpcode", "emailotpcode", "smsotp")
private val CONTACTS = setOf("email", "emailaddress", "tel", "telnational", "phone", "phonenumber")

/** As in the Extension, all patterns see lower case words with single spaces and without umlauts. */
private val NO_VALUE =
	Regex("""\b(search|suche?n?|suchbegriff|query|filter|captcha|coupon|gutschein\w*|voucher|promo|rabatt\w*|discount|gift ?card|invit\w*|einladungs?\w*|referral|comment|kommentar|message|nachricht|subject|betreff|company|firma|iban|bic|url|domain|cvv2?|cvc2?|csc|kartenpruef\w*|pruefziffer)\b""")
private val TRAP = Regex("""\b(honeypot|leave .*(empty|blank)|leer lassen)\b""")
private val CODE =
	Regex("""\b(otp|totp|2fa|mfa|tan|one ?time|einmal\w*|(verification|authentication|confirmation|security|access|sms|login) ?code|(bestaetigungs|sicherheits|verifizierungs|zugangs|anmelde)code|enter (the |your )?code)\b|^code\b""")
private val USER_NAME =
	Regex("""\b(user ?(name|id)?|login( ?(name|id|mail))?|benutzer\w*|nutzer\w*|kennung|anmeldename|kunden ?(nummer|nr)|customer (number|id)|member ?(id|number)|mitgliedsnummer|account (name|number|id)|kontonummer)\b""")
private val CONTACT = Regex("""\b(e ?mail\w*|mail|phone\w*|tel|telefon\w*|telephone|mobile?|mobil\w*|handy\w*)\b""")
private val PERSON =
	Regex("""\b(first ?name|given ?name|vorname|last ?name|family ?name|surname|nachname|birth ?(day|date)?|geburts\w*|street|strasse|zip|plz|postleitzahl|city|ort|stadt)\b""")
private val OLD = Regex("""\b(old|current|existing|alte?s?|aktuelle?s?|bisherige?s?|derzeitige?s?)\b""")
private val REPEATED = Regex("""\b(confirm\w*|repeat|again|retype|verify|bestaetig\w*|wiederhol\w*|erneut|nochmal\w*)\b""")
private val NEW = Regex("""\b(new|neue?s?|create|choose|erstellen|waehlen|festlegen)\b""")
private val SIGN_IN = Regex("""\b(log ?in|log ?on|sign ?in|anmelde\w*|einloggen)\b""")
private val SIGN_UP =
	Regex("""\b(sign ?up|get started|free trial|kostenlos testen|regist\w*|join|(create|new|open) (an? |your )?(\w+ )?(account|user|customer)|(konto|account) (anlegen|erstellen|eroeffnen)|neukund\w*)\b""")
private val NEXT = Regex("""\b(next|continue|weiter|fortfahren)\b""")
private val PASSWORD_LOST =
	Regex("""\b((lost|forgot(ten)?|reset|recover|change|update) ?(your )?(password|pass)|password ?(reset|recovery)|passwort (vergessen|zuruecksetzen|aendern)|neues passwort)\b""")
private val NEWSLETTER = Regex("""\b(newsletter|subscribe|abonnieren|mailing ?list|rundbrief|infomail)\b""")

private enum class Guess { UserName, Contact, Person, Unclear, Password, Current, New, Code }

private class Field(asked: AskedField) {
	val maxLength = asked.maxLength
	val words = plain(asked.words)
	private val names = asked.named.map { name -> name.lowercase().filter(Char::isLetterOrDigit) }
	private val said =
		when {
			names.any(USER_NAMES::contains) -> Guess.UserName
			names.any(PASSWORDS::contains) -> Guess.Current
			names.any(NEW_PASSWORDS::contains) -> Guess.New
			names.any(CODES::contains) -> Guess.Code
			names.any(CONTACTS::contains) -> Guess.Contact
			else -> null
		}

	/** Some pages write `new-password` at any field, only to keep browsers away. */
	val isNamed = said != null && (said != Guess.New || asked.kind == AskedField.Kind.Password)
	val isNew = NEW.containsMatchIn(words)
	var guess: Guess? =
		when {
			asked.kind == AskedField.Kind.Search || asked.kind == AskedField.Kind.Other || TRAP.containsMatchIn(words) -> null
			isNamed -> said
			asked.kind == AskedField.Kind.Password -> if (CODE.containsMatchIn(words)) Guess.Code else if (NO_VALUE.containsMatchIn(words)) null else Guess.Password
			asked.kind == AskedField.Kind.Email -> Guess.Contact
			NO_VALUE.containsMatchIn(words) || names.any { it.startsWith("cc") || it.startsWith("creditcard") } -> null
			CODE.containsMatchIn(words) -> Guess.Code
			USER_NAME.containsMatchIn(words) -> Guess.UserName
			CONTACT.containsMatchIn(words) -> Guess.Contact
			PERSON.containsMatchIn(words) -> Guess.Person
			else -> Guess.Unclear
		}
	val isPassword
		get() = guess == Guess.Password || guess == Guess.Current || guess == Guess.New
}

/** Makes `billing[firstName]`, `user_name` and `Straße` readable for the patterns. */
private fun plain(words: String) =
	words
		.replace(Regex("([a-z])([A-Z])"), "$1 $2")
		.lowercase()
		.replace("ä", "ae")
		.replace("ö", "oe")
		.replace("ü", "ue")
		.replace("ß", "ss")
		.replace(Regex("[^a-z0-9]+"), " ")
		.replace(Regex("([a-z])(\\d)"), "$1 $2")
		.trim()

/**
 * Says for each field of a page what a Login has for it, or `null` for nothing. The rules are those of the
 * Extension (`field-detection/purpose.ts`), without cards and addresses, and one table of pages tests both. It decides nothing about secrets: who
 * asks is proved elsewhere, and a person chooses.
 */
fun usesOf(asked: List<AskedField>, pageWords: String = ""): List<FieldUse?> {
	val words = plain(pageWords)
	val fields = asked.map(::Field)
	findSplitCode(fields)
	val passwords = fields.filter(Field::isPassword)
	val hasPerson = fields.any { it.guess == Guess.Person }
	val isSignUp = SIGN_UP.containsMatchIn(words) && !SIGN_IN.containsMatchIn(words) || passwords.isNotEmpty() && hasPerson
	tellPasswordsApart(passwords, isSignUp)

	val userName = findUserName(fields, passwords)
	val hasCurrent = passwords.any { it.guess == Guess.Current }
	val isUserNameWanted =
		when {
			hasCurrent -> true
			// A new Account gets a new one, and an address alone may be for a newsletter.
			passwords.isNotEmpty() || isSignUp || hasPerson || NEWSLETTER.containsMatchIn(words + " " + userName?.words) -> false
			userName?.guess == Guess.UserName -> true
			else -> fields.all { it === userName || it.guess == null } && listOf(SIGN_IN, NEXT, PASSWORD_LOST).any { it.containsMatchIn(words) }
		}
	return fields.map { field ->
		when {
			field === userName && isUserNameWanted -> FieldUse.UserName
			field === userName && passwords.isNotEmpty() -> FieldUse.NewUserName
			field.guess == Guess.Current -> FieldUse.Password
			field.guess == Guess.New -> FieldUse.NewPassword
			field.guess == Guess.Code -> FieldUse.Code
			else -> null
		}
	}
}

/** Four to eight fields in a row that take one character each are one code. */
private fun findSplitCode(fields: List<Field>) {
	val row = mutableListOf<Field>()
	for (field in fields + null) {
		if (field?.maxLength == 1) {
			row += field
			continue
		}
		if (row.size in 4..8) row.forEach { it.guess = Guess.Code }
		row.clear()
	}
}

/** Says of each password whether it is the one that exists or a new one. */
private fun tellPasswordsApart(passwords: List<Field>, isSignUp: Boolean) {
	val open = passwords.filter { !it.isNamed }
	var hasRepeated = false
	for (field in open)
		when {
			OLD.containsMatchIn(field.words) -> field.guess = Guess.Current
			REPEATED.containsMatchIn(field.words) && passwords.size > 1 -> {
				field.guess = Guess.New
				hasRepeated = true
			}
			field.isNew -> field.guess = Guess.New
		}
	val unclear = open.filter { it.guess == Guess.Password }
	val hasCurrent = passwords.any { it.guess == Guess.Current }
	val isPair = passwords.size == 2 && (hasRepeated || unclear.size == 2)
	for (field in unclear) {
		// Somebody who changes a password gives the old one first.
		val isCurrent = !isSignUp && !hasCurrent && !isPair && field === passwords.first()
		field.guess = if (isCurrent) Guess.Current else Guess.New
	}
}

/**
 * The field for the user name stands before the password. The better it says so, the better. Firefox names the
 * fields in any order and without a place, so one that comes later counts as well when there is no doubt.
 */
private fun findUserName(fields: List<Field>, passwords: List<Field>): Field? {
	val first = passwords.firstOrNull()
	val open = fields.filter { !it.isNew }
	val before = if (first == null) open else open.filter { fields.indexOf(it) < fields.indexOf(first) }.reversed()
	return before.find { it.guess == Guess.UserName && it.isNamed }
		?: before.find { it.guess == Guess.UserName }
		?: before.find { it.guess == Guess.Contact }
		?: before.find { it.guess == Guess.Unclear }.takeIf { first != null }
		?: open.find { it.guess == Guess.UserName }
		?: open.find { it.guess == Guess.Contact && fields.size == 2 && !NEWSLETTER.containsMatchIn(it.words) }
}
