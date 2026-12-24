package com.bittery.mobile.ui.settings

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.takeOrElse
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.BottomSheet
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.strong

/** What somebody can do with the Account that is open, or with another one. */
interface AccountActions {
	fun choose(accountId: String)

	fun add()

	fun openSettings()

	fun openTrash()

	fun lock()

	fun signOut()
}

val AccountStatus.shownName get() = displayIdentity?.let { it.name.ifEmpty { it.email } }.orEmpty()

/** The address of the person, and the Server too when the address alone would not tell. */
fun AccountStatus.label(all: List<AccountStatus>): String {
	val identity = displayIdentity ?: return ""
	val hasTwin = all.any { it.accountId != accountId && it.displayIdentity?.email == identity.email }
	return if (hasTwin) "${identity.email}, ${identity.serverUrl.substringAfter("://")}" else identity.email
}

/** The person: what belongs to them, and the way out. */
@Composable
fun AccountSheet(account: AccountStatus, all: List<AccountStatus>, actions: AccountActions, onLeave: () -> Unit) {
	fun leaving(action: () -> Unit) = {
		onLeave()
		action()
	}
	BottomSheet(onLeave) {
		Column(Modifier.padding(start = 10.dp, bottom = 8.dp).semantics(mergeDescendants = true) { heading() }) {
			Text(account.shownName, style = Type.row.strong)
			Text(account.label(all), color = look.inkQuiet, style = Type.small)
		}
		OtherAccounts(account, all, onChoose = { leaving { actions.choose(it) }() }, onAdd = leaving(actions::add))
		Entry(R.drawable.lucide_settings, R.string.settings, leaving(actions::openSettings))
		Entry(R.drawable.lucide_trash_2, R.string.trash, leaving(actions::openTrash))
		Entry(R.drawable.lucide_lock, R.string.lock, leaving(actions::lock))
		Entry(R.drawable.lucide_log_out, R.string.nav_menu_log_out, leaving(actions::signOut))
	}
}

/** Before the app: somebody else, one more, or away with this one. */
@Composable
fun OtherAccountSheet(
	account: AccountStatus,
	all: List<AccountStatus>,
	onChoose: (accountId: String) -> Unit,
	onAdd: () -> Unit,
	onRemove: () -> Unit,
	onLeave: () -> Unit,
) {
	fun leaving(action: () -> Unit) = {
		onLeave()
		action()
	}
	BottomSheet(onLeave) {
		OtherAccounts(account, all, onChoose = { leaving { onChoose(it) }() }, onAdd = leaving(onAdd))
		Entry(R.drawable.lucide_log_out, R.string.account_remove_here, leaving(onRemove), look.dangerInk)
	}
}

/** Whoever else has an Account on this phone, and the way to one more. */
@Composable
private fun OtherAccounts(account: AccountStatus, all: List<AccountStatus>, onChoose: (accountId: String) -> Unit, onAdd: () -> Unit) {
	val others = all.filter { it.accountId != account.accountId }
	if (others.isNotEmpty())
		Text(
			stringResource(R.string.accounts_other),
			Modifier.padding(horizontal = 10.dp, vertical = 6.dp).semantics { heading() },
			color = look.inkQuiet,
			style = Type.tiny.medium,
		)
	for (other in others) OtherAccount(other, all) { onChoose(other.accountId) }
	Entry(R.drawable.lucide_plus, R.string.account_add, onAdd)
}

@Composable
private fun OtherAccount(account: AccountStatus, all: List<AccountStatus>, onClick: () -> Unit) {
	Row(
		Modifier.fillMaxWidth()
			.clip(Shapes.inner)
			.clickable(role = Role.Button, onClick = onClick)
			.heightIn(min = 56.dp)
			.padding(horizontal = 10.dp, vertical = 6.dp),
		Arrangement.spacedBy(12.dp),
		Alignment.CenterVertically,
	) {
		Avatar(account.shownName)
		Column(Modifier.weight(1f)) {
			Text(account.shownName, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.row.medium)
			Text(account.label(all), color = look.inkQuiet, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.tiny)
		}
		if (account.access != AccountAccessState.Unlocked) {
			val locked = stringResource(R.string.account_is_locked)
			Sign(R.drawable.lucide_lock, Modifier.semantics { contentDescription = locked }, 14.dp, look.inkQuiet)
		}
	}
}

@Composable
private fun Entry(@DrawableRes sign: Int, @StringRes text: Int, onClick: () -> Unit, ink: Color = Color.Unspecified) {
	Row(
		Modifier.fillMaxWidth()
			.clip(Shapes.inner)
			.clickable(role = Role.Button, onClick = onClick)
			.heightIn(min = 48.dp)
			.padding(horizontal = 10.dp, vertical = 6.dp),
		Arrangement.spacedBy(14.dp),
		Alignment.CenterVertically,
	) {
		Sign(sign, tint = ink.takeOrElse { look.inkSoft })
		Text(stringResource(text), color = ink)
	}
}
