package com.bittery.mobile.ui.account

import android.text.format.DateFormat
import androidx.annotation.DrawableRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.takeOrElse
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountDisplayIdentity
import com.bittery.mobile.core.protocol.DeviceSession
import com.bittery.mobile.platform.hostOf
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.RowLine
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.items.GroupWord
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.team.agoOf
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** The ways from the settings to their own pages. */
interface SettingWays {
	fun openPerson()

	fun openPassword()

	fun openKit()

	fun openWords()

	fun openDevices()

	fun openTravel()

	fun openDelete()
}

/** Whose settings these are, on top of the page. */
@Composable
fun PersonHead(me: AccountDisplayIdentity, onOpen: () -> Unit) =
	Row(
		Modifier.padding(top = 8.dp).fillMaxWidth().clip(Shapes.box).clickable(role = Role.Button, onClick = onOpen).padding(horizontal = Sizes.spacingInset, vertical = 12.dp),
		Arrangement.spacedBy(16.dp),
		Alignment.CenterVertically,
	) {
		Avatar(me.name, size = 64.dp, style = Type.title)
		Column(Modifier.weight(1f)) {
			Text(me.name, style = Type.title)
			Text(me.email, color = look.inkSoft, style = Type.small)
			Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
				Sign(R.drawable.lucide_globe, size = 14.dp, tint = look.inkSoft)
				Text(hostOf(me.serverUrl), color = look.inkSoft, style = Type.small)
			}
		}
		Sign(R.drawable.lucide_chevron_right, size = 14.dp, tint = look.inkQuiet)
	}

/** What gives access to the Account, wherever somebody is. */
@Composable
fun AccessSettings(model: AccountViewModel, ways: SettingWays) {
	GroupWord(stringResource(R.string.settings_access))
	Column(Modifier.fillMaxWidth().surface(Shapes.box, look.paper, look.shadowPaper)) {
		val user = model.user
		val since = user?.passwordChangedAt
		SettingRow(
			R.drawable.lucide_key_round,
			stringResource(R.string.master_password),
			when {
				since == null -> stringResource(R.string.password_no_need)
				isToday(since) -> stringResource(R.string.password_changed_today)
				else -> "${stringResource(R.string.password_since, monthOf(since))} ${stringResource(R.string.password_no_need)}"
			},
			ways::openPassword,
			isGood = true,
		)
		RowLine()
		val isMissing = user?.hasRecoveryKey == false
		SettingRow(R.drawable.lucide_file_text, stringResource(R.string.kit), kitWord(model), ways::openKit, isGood = !isMissing)
		RowLine()
		SettingRow(R.drawable.lucide_message_circle, stringResource(R.string.own_words), stringResource(R.string.own_words_said), ways::openWords)
		RowLine()
		SettingRow(R.drawable.lucide_laptop, stringResource(R.string.devices), devicesWord(model.devices), ways::openDevices)
	}
}

/** What belongs to the Account as a whole. */
@Composable
fun DataSettings(isTravelling: Boolean, ways: SettingWays) {
	GroupWord(stringResource(R.string.settings_data))
	Column(Modifier.fillMaxWidth().surface(Shapes.box, look.paper, look.shadowPaper)) {
		SettingRow(R.drawable.lucide_plane, stringResource(R.string.travel), stringResource(if (isTravelling) R.string.travel_is_on else R.string.travel_what), ways::openTravel)
	}
	Text(stringResource(R.string.mobile_more_on_the_web), Modifier.padding(horizontal = Sizes.spacingInset, vertical = 12.dp), look.inkQuiet, style = Type.small)
	Column(Modifier.padding(top = 12.dp).fillMaxWidth().surface(Shapes.box, look.paper, look.shadowPaper)) {
		SettingRow(R.drawable.lucide_trash_2, stringResource(R.string.account_delete), stringResource(R.string.account_delete_what), ways::openDelete, ink = look.dangerInk)
	}
}

/** One setting. The row says already what is set. */
@Composable
private fun SettingRow(
	@DrawableRes sign: Int,
	name: String,
	state: String,
	onOpen: () -> Unit,
	/** What is fine says so, and what is worth doing says that too. */
	isGood: Boolean? = null,
	ink: Color = Color.Unspecified,
) =
	Row(
		Modifier.fillMaxWidth()
			.clickable(role = Role.Button, onClick = onOpen)
			.semantics(mergeDescendants = true) {}
			.heightIn(min = 72.dp)
			.padding(horizontal = Sizes.spacingInset, vertical = 12.dp),
		Arrangement.spacedBy(Sizes.spacingMid),
	) {
		Box(Modifier.padding(top = 2.dp).size(Sizes.spacingTile).surface(Shapes.mark, look.key, look.shadowKey), Alignment.Center) {
			Sign(sign, size = 16.dp, tint = ink.takeOrElse { look.inkSoft })
		}
		Column(Modifier.weight(1f)) {
			Text(name, color = ink, style = Type.row.medium)
			Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
				if (isGood != null) Sign(if (isGood) R.drawable.lucide_circle_check else R.drawable.lucide_circle_alert, Modifier.padding(top = 3.dp), 14.dp, if (isGood) look.good else look.symbol)
				Text(state, color = if (isGood == false) look.symbol else look.inkSoft, style = Type.small)
			}
		}
		Sign(R.drawable.lucide_chevron_right, Modifier.align(Alignment.CenterVertically), 14.dp, look.inkQuiet)
	}

private fun dayOf(moment: String): LocalDate = OffsetDateTime.parse(moment).atZoneSameInstant(ZoneId.systemDefault()).toLocalDate()

private fun isToday(moment: String) = dayOf(moment) == LocalDate.now()

/** "March 2025". Nobody needs to know the day. */
@Composable
private fun monthOf(moment: String): String {
	val locale = LocalResources.current.configuration.locales[0]
	return dayOf(moment).format(DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "MMMMyyyy"), locale))
}

@Composable
private fun kitWord(model: AccountViewModel): String {
	val user = model.user ?: return stringResource(R.string.kit_way_back)
	val (checked, made) = user.kitCheckedAt to user.recoveryKeyCreatedAt
	return when {
		!user.hasRecoveryKey -> stringResource(R.string.kit_is_missing)
		checked != null -> if (isToday(checked)) stringResource(R.string.kit_checked_today) else stringResource(R.string.kit_checked_in, monthOf(checked))
		made != null -> if (isToday(made)) stringResource(R.string.kit_made_today) else stringResource(R.string.kit_made_in, monthOf(made))
		else -> stringResource(R.string.kit_way_back)
	}
}

/** "This device, iPhone 16 12 minutes ago and workshop PC 3 days ago". With more of them one is named and the others counted. */
@Composable
private fun devicesWord(devices: List<DeviceSession>?): String {
	val others = devices?.filter { !it.isCurrentSession } ?: return stringResource(R.string.devices_what)
	val words = LocalResources.current
	if (others.isEmpty()) return stringResource(R.string.devices_only_this)
	val named =
		if (others.size > 2) listOf(words.nameOf(others.first()), stringResource(R.string.devices_more, others.size - 1))
		else others.map { stringResource(R.string.device_when, words.nameOf(it), agoOf(it.lastActiveAt)) }
	return stringResource(R.string.devices_this_and, words.peopleWord(named))
}
