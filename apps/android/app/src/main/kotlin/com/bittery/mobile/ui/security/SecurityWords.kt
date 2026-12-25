package com.bittery.mobile.ui.security

import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.FormerMember
import com.bittery.mobile.core.protocol.PasswordGroup
import com.bittery.mobile.core.protocol.PasswordProblem
import com.bittery.mobile.core.protocol.PasswordReportProjection
import com.bittery.mobile.core.protocol.Protects
import com.bittery.mobile.core.protocol.ReportedPassword
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.vaults.firstNameOf
import java.time.Duration
import java.time.OffsetDateTime
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.map

private const val DAYS_OF_A_YEAR = 365.0

/** Why this password matters. If Bittery does not know, it says how long the password is, and how old. */
@Composable
fun protectionWord(reported: ReportedPassword): String =
	when (reported.protects) {
		Protects.Money -> stringResource(R.string.protects_money)
		Protects.Home -> stringResource(R.string.protects_home)
		Protects.Server -> stringResource(R.string.protects_server)
		Protects.Domain -> stringResource(R.string.protects_domain)
		Protects.Accounts -> stringResource(R.string.protects_accounts)
		Protects.Code -> stringResource(R.string.protects_code)
		Protects.Person -> stringResource(R.string.protects_person)
		Protects.Files -> stringResource(R.string.protects_files)
		null -> "${stringResource(R.string.password_length, reported.length)}, ${ageWord(reported.since)}"
	}

@Composable
private fun ageWord(since: String): String {
	val years = (Duration.between(OffsetDateTime.parse(since), OffsetDateTime.now()).toDays() / DAYS_OF_A_YEAR).roundToInt()
	return when {
		years < 1 -> stringResource(R.string.password_since_this_year)
		years == 1 -> stringResource(R.string.password_since_one_year)
		else -> stringResource(R.string.password_since_years, years)
	}
}

@Composable
fun headingOf(group: PasswordGroup, vaults: List<VaultProjection>): String {
	if (group.problem == PasswordProblem.Leaked) return stringResource(R.string.security_leaked)
	if (group.problem == PasswordProblem.Weak) return stringResource(R.string.security_guessable)
	val count = group.passwords.size
	// Inside one Vault the heading says it, and the rows do not have to.
	val vaultId = group.passwords.map { it.item.vaultId }.distinct().singleOrNull()
	val vault = vaults.find { it.vaultId == vaultId }?.name
	val same = if (vault == null) stringResource(R.string.security_same, count) else stringResource(R.string.security_same_in, count, vault)
	return same +
		when {
			group.isAlsoWeak -> stringResource(R.string.security_same_weak)
			count == 2 -> stringResource(R.string.security_same_one_is_enough)
			else -> "."
		}
}

/** What is wrong with it, in one sentence or two. The worst alone is reason enough. */
@Composable
fun reasonOf(reported: ReportedPassword, report: PasswordReportProjection): String {
	val itemId = reported.item.itemId
	val group = report.groupOf(itemId)
	val former = report.whoSaw(itemId)
	if (group?.problem == PasswordProblem.Leaked) return stringResource(R.string.change_why_leaked)
	if (group == null && former != null) return stringResource(R.string.change_why_seen, firstNameOf(former.name))
	val others = report.alike(reported)
	val isWeak = group?.problem == PasswordProblem.Weak || group?.isAlsoWeak == true
	return listOfNotNull(
		if (isWeak) stringResource(R.string.change_why_weak) else null,
		if (others.isNotEmpty()) stringResource(R.string.change_why_reused, LocalResources.current.peopleWord(others.map { it.item.title }, shown = 3)) else null,
		if (isWeak || others.isEmpty()) null else stringResource(if (others.size == 1) R.string.change_why_one else R.string.change_why_many),
	).joinToString(" ")
}

/** "Oskar could see 28 passwords", with the Vault if it was only one. */
@Composable
fun couldSee(person: FormerMember, vaults: List<VaultProjection>): String {
	val name = firstNameOf(person.name)
	val count = person.passwords.size + person.handled.toInt()
	val vaultId = person.vaults.singleOrNull()?.vaultId
	val vault = vaults.find { it.vaultId == vaultId }?.name
	return when {
		vault != null && count == 1 -> stringResource(R.string.former_could_see_one_in, name, vault)
		vault != null -> stringResource(R.string.former_could_see_in, name, count, vault)
		count == 1 -> stringResource(R.string.members_could_see_one, name)
		else -> stringResource(R.string.members_could_see, name, count)
	}
}
