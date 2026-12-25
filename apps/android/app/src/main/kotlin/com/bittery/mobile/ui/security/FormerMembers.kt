package com.bittery.mobile.ui.security

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.FormerMember
import com.bittery.mobile.core.protocol.PasswordProblem
import com.bittery.mobile.core.protocol.PasswordReportProjection
import com.bittery.mobile.core.protocol.ReportedPassword
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Notice
import com.bittery.mobile.ui.components.PaperRow
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.QuietPlace
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.items.GroupWord
import com.bittery.mobile.ui.items.aboveDock
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.vaults.firstNameOf
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** "Oskar could see 28 passwords": for everybody who left, or only for those who left this Vault. */
fun PasswordReportProjection?.leftWithPasswords(vaultId: String? = null): List<FormerMember> =
	this?.formerMembers.orEmpty().filter { person -> person.passwords.isNotEmpty() && (vaultId == null || person.vaults.any { it.vaultId == vaultId }) }

@Composable
fun FormerMemberNotice(person: FormerMember, model: SecurityViewModel, vaults: List<VaultProjection>, onLook: () -> Unit, modifier: Modifier = Modifier) {
	var isAsking by remember { mutableStateOf(false) }
	var isHiding by remember { mutableStateOf(false) }
	val scope = rememberCoroutineScope()
	Notice(
		R.drawable.lucide_eye,
		couldSee(person, vaults),
		if (person.handled > 0) stringResource(R.string.former_some_done, person.handled, person.passwords.size) else stringResource(R.string.former_change_these),
		modifier,
		onHide = { isAsking = true },
	) {
		Button(stringResource(R.string.former_look), onLook, size = ButtonSize.Wide)
	}
	if (isAsking)
		Question(
			stringResource(R.string.former_hide_question),
			stringResource(R.string.former_hide),
			onConfirm = {
				isHiding = true
				scope.launch {
					if (model.hide(person)) isAsking = false
					isHiding = false
				}
			},
			onLeave = { isAsking = false },
			cancel = stringResource(R.string.cancel),
			text = stringResource(R.string.former_hide_text, firstNameOf(person.name)),
			isDangerous = true,
			busy = if (isHiding) stringResource(R.string.former_hiding) else null,
		)
}

/** What of the passwords belongs together: what they open, those in danger already, and the rest. */
enum class SeenKind(@StringRes val label: Int) {
	Money(R.string.former_money),
	Home(R.string.former_home),
	Server(R.string.former_server),
	Domain(R.string.former_domain),
	Accounts(R.string.former_accounts),
	Code(R.string.former_code),
	Person(R.string.former_person),
	Files(R.string.former_files),
	Unsafe(R.string.former_unsafe),
	Rest(R.string.former_rest),
}

/** What matters most comes first. Inside a group Vaults stay together, in the order of the app. */
fun PasswordReportProjection.seenBy(person: FormerMember, vaults: List<VaultProjection>): Map<SeenKind, List<ReportedPassword>> {
	val ids = person.passwords.map { it.itemId }.toSet()
	val places = vaults.withIndex().associate { (index, vault) -> vault.vaultId to index }
	return seen
		.filter { it.item.itemId in ids }
		.sortedWith(compareBy({ places[it.item.vaultId] ?: vaults.size }, { it.item.title.lowercase() }))
		.groupBy { password ->
			// Both name the same things in the same order.
			password.protects?.let { SeenKind.entries[it.ordinal] } ?: if (groupOf(password.item.itemId) != null) SeenKind.Unsafe else SeenKind.Rest
		}
		.toSortedMap()
}

/** Which passwords somebody could see before they lost access, until each of them is changed or ticked off. */
@Composable
fun FormerMemberScreen(userId: String, model: SecurityViewModel, vaults: List<VaultProjection>, onOpen: (itemId: String) -> Unit, onTeam: () -> Unit) {
	val report = model.report.collectAsStateWithLifecycle().value ?: return
	val person = report.formerMembers.find { it.userId == userId }
	if (person == null || person.passwords.isEmpty())
		return QuietPlace(
			R.drawable.lucide_circle_check,
			title = stringResource(R.string.former_all_done),
			text = if (person == null) stringResource(R.string.former_all_done_nobody) else stringResource(R.string.former_all_done_text, firstNameOf(person.name)),
			isGood = true,
		) {
			Button(stringResource(R.string.import_to_team), onTeam, size = ButtonSize.Big)
		}
	val groups = remember(report, vaults) { report.seenBy(person, vaults) }
	val rest = groups[SeenKind.Rest].orEmpty().size
	val important = person.passwords.size - rest
	LazyColumn(Modifier.fillMaxSize(), contentPadding = aboveDock) {
		item(key = "title") {
			PageTitle(couldSee(person, vaults))
			val begin =
				when (important) {
					0 -> stringResource(R.string.former_begin_anywhere)
					1 -> stringResource(R.string.former_begin_one)
					else -> stringResource(R.string.former_begin, important)
				}
			val end = if (important == 0) "" else if (rest > 0) stringResource(R.string.former_rest_waits) else "."
			val done = if (person.handled > 0) " " + stringResource(R.string.former_done, person.handled) else ""
			PageLead(begin + end + done)
		}
		for ((kind, passwords) in groups) {
			item(key = kind) {
				val name = stringResource(if (kind == SeenKind.Rest && groups.size == 1) R.string.former_only else kind.label)
				val canWait = if (kind == SeenKind.Rest && important > 0) " · " + stringResource(R.string.former_can_wait) else ""
				GroupWord("$name  ${passwords.size}$canWait")
			}
			itemsIndexed(passwords, key = { _, it -> it.item.itemId }) { index, reported ->
				PaperRow(index == 0, index == passwords.lastIndex, Modifier.animateItem()) {
					SeenRow(reported, person, report, vaults, onTick = { model.tickOff(reported.item) }) { onOpen(reported.item.itemId) }
				}
			}
		}
		item(key = "moved") { Text(stringResource(R.string.former_moved), Modifier.padding(horizontal = Sizes.spacingInset, vertical = 20.dp), look.inkQuiet, style = Type.small) }
	}
}

@Composable
private fun SeenRow(reported: ReportedPassword, person: FormerMember, report: PasswordReportProjection, vaults: List<VaultProjection>, onTick: () -> Unit, onOpen: () -> Unit) {
	val item = reported.item
	val title = item.title.ifEmpty { stringResource(R.string.untitled) }
	val group = report.groupOf(item.itemId)
	val twin =
		person.passwords.find { it.itemId == item.itemId }?.sameAs?.let(report::passwordOf)
			?: report.alike(reported).firstOrNull().takeIf { group?.problem == PasswordProblem.Reused }
	val danger =
		when {
			twin != null -> stringResource(R.string.former_same_as, twin.item.title)
			group?.problem == PasswordProblem.Leaked -> stringResource(R.string.security_in_leak)
			group != null -> stringResource(R.string.security_guessable)
			else -> null
		}
	ReportRow(item, title, onOpen, end = { SignButton(R.drawable.lucide_circle, stringResource(R.string.former_tick, title), onTick, tint = look.inkQuiet) }) {
		val vault = vaults.find { it.vaultId == item.vaultId }?.name.orEmpty()
		Text(danger ?: vault, color = if (danger == null) look.inkSoft else look.dangerInk, overflow = TextOverflow.Ellipsis, maxLines = 2, style = Type.small)
	}
}
