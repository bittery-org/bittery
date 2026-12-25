package com.bittery.mobile.ui.security

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.LeakProgress
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.PasswordProblem
import com.bittery.mobile.core.protocol.PasswordReportProjection
import com.bittery.mobile.core.protocol.ReportedPassword
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.LoadingRows
import com.bittery.mobile.ui.components.Notice
import com.bittery.mobile.ui.components.PaperRow
import com.bittery.mobile.ui.components.QuietLink
import com.bittery.mobile.ui.components.QuietPlace
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.items.GroupWord
import com.bittery.mobile.ui.items.ItemTile
import com.bittery.mobile.ui.items.aboveDock
import com.bittery.mobile.ui.items.detailOf
import com.bittery.mobile.ui.team.dayOf
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.firstNameOf
import kotlinx.coroutines.flow.first

/** Which passwords somebody should change, and the way to change each of them. */
@Composable
fun SecurityScreen(model: SecurityViewModel, vaults: List<VaultProjection>, onOpen: (itemId: String) -> Unit, onDevices: () -> Unit) {
	val report = model.report.collectAsStateWithLifecycle().value
	if (report == null || !report.isRated && report.toChange == 0L)
		return Column {
			PageTitle(stringResource(R.string.security))
			LoadingRows(Modifier.padding(horizontal = 16.dp).surface(Shapes.box, look.paper, look.shadowPaper))
		}
	val leaks = report.leaks
	// Only then the page may say that no password is in a leak.
	val isChecked = leaks.isOn && leaks.checkedAt != null && leaks.unchecked == 0L
	val hasNothingToDo = report.toChange == 0L
	LazyColumn(Modifier.fillMaxSize(), contentPadding = aboveDock) {
		when {
			report.total == 0L -> {
				item(key = "title") { PageTitle(stringResource(R.string.security)) }
				item(key = "nothing") { QuietPlace(R.drawable.lucide_shield, text = stringResource(R.string.security_nothing)) }
				return@LazyColumn
			}
			hasNothingToDo && isChecked -> {
				item(key = "good") {
					QuietPlace(
						R.drawable.lucide_shield_check,
						title = stringResource(R.string.security_all_good),
						text = if (report.total == 1L) stringResource(R.string.security_all_checked_one) else stringResource(R.string.security_all_checked, report.total),
						isGood = true,
					)
				}
				item(key = "leaks") { LeakState(leaks, model) }
				return@LazyColumn
			}
			hasNothingToDo ->
				item(key = "title") {
					PageTitle(stringResource(R.string.security_all_strong))
					PageLead(if (report.total == 1L) stringResource(R.string.security_all_good_one) else stringResource(R.string.security_all_good_text, report.total))
				}
			else ->
				item(key = "title") {
					PageTitle(if (report.toChange == 1L) stringResource(R.string.security_change_one) else stringResource(R.string.security_change, report.toChange))
					PageLead(stringResource(if (isChecked) R.string.security_lead_checked else R.string.security_lead, report.total))
				}
		}
		if (!leaks.isOn) item(key = "leaks off") { LeakQuestion(model) }
		for (group in report.groups) {
			val passwords = group.passwords
			item(key = "group ${passwords.first().item.itemId}") { GroupWord(headingOf(group, vaults)) }
			itemsIndexed(passwords, key = { _, it -> it.item.itemId }) { index, reported ->
				PaperRow(index == 0, index == passwords.lastIndex, Modifier.animateItem()) {
					PasswordRow(reported, group.problem == PasswordProblem.Leaked, model.waitingFor(reported) != null, passwords, vaults) { onOpen(reported.item.itemId) }
				}
			}
		}
		item(key = "foot") {
			if (leaks.isOn) LeakState(leaks, model)
			LostDevice(onDevices)
		}
	}
}

@Composable
fun PageTitle(text: String) =
	Text(text, Modifier.padding(start = Sizes.spacingInset, top = 20.dp, end = Sizes.spacingInset, bottom = 4.dp).semantics { heading() }, style = Type.title)

@Composable
fun PageLead(text: String) = Text(text, Modifier.padding(start = Sizes.spacingInset, end = Sizes.spacingInset, bottom = 16.dp), look.inkSoft)

@Composable
private fun PasswordRow(reported: ReportedPassword, isLeaked: Boolean, waits: Boolean, beside: List<ReportedPassword>, vaults: List<VaultProjection>, onOpen: () -> Unit) {
	val item = reported.item
	val twins = beside.filter { it.item.title == item.title && it !== reported }
	val isTwinHere = twins.any { it.item.vaultId == item.vaultId }
	val vault = vaults.find { it.vaultId == item.vaultId }?.name.takeIf { twins.isNotEmpty() && !isTwinHere }
	val title = item.title.ifEmpty { stringResource(R.string.untitled) }
	ReportRow(item, if (vault == null) title else "$title ${stringResource(R.string.trash_in, vault)}", onOpen) {
		when {
			waits -> Text(stringResource(R.string.change_waits), style = Type.small)
			isLeaked ->
				Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
					Sign(R.drawable.lucide_triangle_alert, size = 14.dp, tint = look.dangerInk)
					Text(stringResource(R.string.security_in_leak), color = look.dangerInk, style = Type.small.medium)
				}
			else -> {
				val detail = if (isTwinHere) detailOf(item) else ""
				Text(listOf(detail, protectionWord(reported)).filter(String::isNotEmpty).joinToString(", "), color = look.inkSoft, overflow = TextOverflow.Ellipsis, maxLines = 2, style = Type.small)
			}
		}
	}
}

/** An Item with something to do about its password. The whole row leads there. */
@Composable
fun ReportRow(item: ListedItem, title: String, onOpen: () -> Unit, end: (@Composable () -> Unit)? = null, detail: @Composable () -> Unit) {
	Row(
		Modifier.fillMaxWidth()
			.clickable(onClickLabel = stringResource(R.string.security_change_it), role = Role.Button, onClick = onOpen)
			.heightIn(min = Sizes.spacingRow)
			.padding(start = Sizes.spacingInset, end = if (end == null) 16.dp else 4.dp),
		Arrangement.spacedBy(Sizes.spacingMid),
		Alignment.CenterVertically,
	) {
		ItemTile(item)
		Column(Modifier.weight(1f).padding(vertical = 8.dp)) {
			Text(title, overflow = TextOverflow.Ellipsis, maxLines = 2, style = Type.row.medium)
			detail()
		}
		end?.invoke()
		Text(stringResource(R.string.security_change_it), Modifier.clearAndSetSemantics {}, look.inkSoft, style = Type.small.medium)
		if (end != null) Spacer(Modifier.width(8.dp))
	}
}

/** Asks before anything leaves this phone, and says what the service learns. */
@Composable
private fun LeakQuestion(model: SecurityViewModel) =
	Notice(R.drawable.lucide_shield, stringResource(R.string.leaks_off), stringResource(R.string.leaks_what_leaves), Modifier.padding(bottom = 8.dp)) {
		Button(
			stringResource(R.string.leaks_turn_on),
			{ model.turnLeaks(true) },
			size = ButtonSize.Wide,
			busy = if (model.isTurningLeaks) stringResource(R.string.leaks_turning_on) else null,
		)
	}

/** When the passwords were checked, how many were not, and the way to end it. */
@Composable
private fun LeakState(leaks: LeakProgress, model: SecurityViewModel) {
	val checked = leaks.checkedAt?.let { stringResource(R.string.leaks_checked, dayOf(it, hasYear = true)) } ?: stringResource(R.string.leaks_not_yet)
	val open =
		when (leaks.unchecked) {
			0L -> null
			1L -> stringResource(R.string.leaks_open_one)
			else -> stringResource(R.string.leaks_open, leaks.unchecked)
		}
	Column(Modifier.padding(start = Sizes.spacingInset, top = 20.dp, end = Sizes.spacingInset)) {
		Text(
			buildAnnotatedString {
				append("$checked ")
				if (open != null) withStyle(SpanStyle(look.ink, fontWeight = FontWeight.Medium)) { append("$open ") }
				append(stringResource(R.string.leaks_what_leaves))
			},
			color = look.inkQuiet,
			style = Type.small,
		)
		QuietLink(stringResource(R.string.leaks_turn_off), { model.turnLeaks(false) }, Modifier.offset(x = (-8).dp), isEnabled = !model.isTurningLeaks)
	}
}

/** Somebody who comes here because something went wrong may look for this. */
@Composable
private fun LostDevice(onDevices: () -> Unit) =
	FlowRow(Modifier.padding(start = Sizes.spacingInset, top = 8.dp), Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
		Sign(R.drawable.lucide_laptop, size = 16.dp, tint = look.inkQuiet)
		Text(stringResource(R.string.security_lost_device), color = look.inkQuiet, style = Type.small)
		QuietLink(stringResource(R.string.security_sign_out_there), onDevices)
	}

/** In an open Login: what is wrong with its password, and the way to a better one. */
@Composable
fun PasswordHint(itemId: String, report: PasswordReportProjection?, onChange: () -> Unit) {
	val group = report?.groupOf(itemId)
	val former = report?.whoSaw(itemId)
	val text =
		when {
			group?.problem == PasswordProblem.Leaked -> stringResource(R.string.password_leaked)
			group?.problem == PasswordProblem.Reused -> stringResource(R.string.password_reused)
			group != null -> stringResource(R.string.password_guessable)
			former != null -> stringResource(R.string.password_seen, firstNameOf(former.name))
			else -> return
		}
	Row(Modifier.fillMaxWidth().padding(start = 16.dp, top = 4.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
		Sign(R.drawable.lucide_triangle_alert, size = 16.dp, tint = look.dangerInk)
		Text(text, Modifier.weight(1f), look.inkSoft, style = Type.small)
		Text(
			stringResource(R.string.password_change_now),
			Modifier.clip(Shapes.inner).clickable(role = Role.Button, onClick = onChange).heightIn(min = 48.dp).padding(horizontal = 10.dp, vertical = 14.dp),
			look.brand,
			style = Type.small.medium,
		)
	}
}
