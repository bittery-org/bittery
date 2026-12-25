package com.bittery.mobile.ui.team

import android.icu.text.RelativeDateTimeFormatter
import android.icu.text.RelativeDateTimeFormatter.Direction
import android.icu.text.RelativeDateTimeFormatter.RelativeUnit
import android.text.format.DateFormat
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.TeamPageRole
import com.bittery.mobile.core.protocol.VaultMemberProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultRole
import java.time.Duration
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter

@get:StringRes
val TeamPageRole.label
	get() =
		when (this) {
			TeamPageRole.Owner -> R.string.team_role_owner
			TeamPageRole.Admin -> R.string.team_role_admin
			TeamPageRole.Member -> R.string.team_role_member
		}

@get:StringRes
val VaultRole.label
	get() =
		when (this) {
			VaultRole.Owner -> R.string.vaults_common_role_owner
			VaultRole.Admin -> R.string.vaults_common_role_admin
			VaultRole.Member -> R.string.vaults_common_role_member
			VaultRole.ReadOnly -> R.string.vaults_common_role_read_only
		}

/** The Vaults that a person has together with whoever looks at them. */
fun List<VaultProjection>.sharedWith(userId: String): List<Pair<VaultProjection, VaultMemberProjection>> =
	mapNotNull { vault -> vault.members.find { it.userId == userId }?.let { vault to it } }

/** "28 December", with the year if [hasYear]. */
@Composable
fun dayOf(moment: String, hasYear: Boolean = false): String {
	val locale = LocalResources.current.configuration.locales[0]
	val pattern = DateFormat.getBestDateTimePattern(locale, if (hasYear) "dMMMMyyyy" else "dMMMM")
	return OffsetDateTime.parse(moment).atZoneSameInstant(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern(pattern, locale))
}

/** "12 minutes ago" */
@Composable
fun agoOf(moment: String): String {
	val passed = Duration.between(OffsetDateTime.parse(moment), OffsetDateTime.now())
	val (count, unit) =
		when {
			passed.toDays() > 0 -> passed.toDays() to RelativeUnit.DAYS
			passed.toHours() > 0 -> passed.toHours() to RelativeUnit.HOURS
			passed.toMinutes() > 0 -> passed.toMinutes() to RelativeUnit.MINUTES
			else -> return stringResource(R.string.time_just_now)
		}
	return RelativeDateTimeFormatter.getInstance(LocalResources.current.configuration.locales[0]).format(count.toDouble(), Direction.LAST, unit)
}
