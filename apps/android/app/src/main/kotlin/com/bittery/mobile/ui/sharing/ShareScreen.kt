package com.bittery.mobile.ui.sharing

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.OfflineStatus
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.ShareLinkStatus
import com.bittery.mobile.core.protocol.ShareLinkSummary
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.Segmented
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.components.Spinner
import com.bittery.mobile.ui.components.Switch
import com.bittery.mobile.platform.Copied
import com.bittery.mobile.ui.items.ItemSubPage
import com.bittery.mobile.ui.items.entry.NameAbove
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface
import java.time.OffsetDateTime
import kotlinx.coroutines.launch

/** What the page can do outside of itself. */
class ShareActions(
	val copied: Copied?,
	/** [place] is where the copy is said. */
	val onCopy: (place: String, text: String) -> Unit,
	val onShowLinks: () -> Unit,
	val onShowAllLinks: () -> Unit,
	/** Nothing when there is no Vault of the Team that this Item could go to. */
	val onShareWithTeam: (() -> Unit)?,
	val onBack: () -> Unit,
)

@Composable
fun ShareScreen(model: ShareViewModel, offline: OfflineStatus?, actions: ShareActions) {
	val item by model.item.collectAsStateWithLifecycle()
	var isLeaving by remember { mutableStateOf(false) }
	val lost = model.links.filter { it.url != null && !it.isCopied }
	var goOn by remember { mutableStateOf(actions.onBack) }
	fun leave(go: () -> Unit) {
		goOn = go
		if (lost.isEmpty()) go() else isLeaving = true
	}
	BackHandler(lost.isNotEmpty()) { leave(actions.onBack) }
	ItemSubPage(item?.listed, stringResource(R.string.item_share_with_link), { leave(actions.onBack) }) {
		if (model.links.isEmpty()) LinkForm(model, item?.content?.hasTotp == true, offline, actions) else NewLinks(model, actions, ::leave)
	}
	if (isLeaving) {
		val isForMany = model.links.size > 1
		Question(
			stringResource(if (isForMany) R.string.share_leave_many_title else R.string.share_leave_title),
			stringResource(R.string.share_leave),
			onConfirm = goOn,
			onLeave = { isLeaving = false },
			cancel = stringResource(if (isForMany) R.string.share_stay_many else R.string.share_stay),
			text =
				if (isForMany) stringResource(R.string.share_leave_many_text, lost.joinToString(", ") { it.email.orEmpty() })
				else stringResource(R.string.share_leave_text),
		)
	}
}

@Composable
private fun LinkForm(model: ShareViewModel, hasTotp: Boolean, offline: OfflineStatus?, actions: ShareActions) {
	Text(stringResource(R.string.share_intro), color = look.inkSoft)
	OpenLinks(model.earlier, model.item.collectAsStateWithLifecycle().value?.listed?.title.orEmpty(), actions.onShowLinks)
	NameAbove(stringResource(R.string.share_who)) {
		if (model.sendsMail)
			Segmented(
				listOf(false to stringResource(R.string.share_anyone), true to stringResource(R.string.share_certain_people)),
				model.isForPeople,
				{ model.isForPeople = it },
			)
		else Hint(stringResource(R.string.share_no_mail))
	}
	if (model.isForPeople) Addresses(model)
	NameAbove(stringResource(R.string.share_valid)) {
		Segmented(ShareTime.entries.map { it to stringResource(it.label) }, model.time, { model.time = it })
		val ends = remember(model.time) { OffsetDateTime.now().plus(model.time.length) }
		Hint(stringResource(R.string.share_ends, momentOf(ends)))
	}
	Column {
		Choice(R.string.share_once, stringResource(R.string.share_once_hint).takeIf { model.isOnce }, model.isOnce) { model.isOnce = it }
		Choice(R.string.share_name, stringResource(if (model.isNamed) R.string.share_name_on else R.string.share_name_off), model.isNamed) { model.isNamed = it }
		if (hasTotp && !model.isOnlyCode)
			Choice(R.string.share_code, stringResource(if (model.hasCode) R.string.share_code_on else R.string.share_code_off), model.hasCode) { model.hasCode = it }
	}
	if (model.hasCode) WithSign(R.drawable.lucide_circle_alert, stringResource(R.string.share_code_warning))
	if (offline != null) WithSign(R.drawable.lucide_wifi_off, stringResource(R.string.share_offline))
	model.problem?.let { Problem(stringResource(it)) }
	val count = if (model.isForPeople) model.addresses.size else 1
	Button(
		if (count > 1) stringResource(R.string.share_create_many, count) else stringResource(R.string.share_create),
		model::create,
		Modifier.padding(top = 4.dp),
		ButtonKind.Main,
		ButtonSize.Wide,
		isEnabled = offline == null,
		busy = if (model.isCreating) stringResource(R.string.share_creating) else null,
	)
	if (actions.onShareWithTeam != null)
		Button(stringResource(R.string.share_with_team), actions.onShareWithTeam, Modifier.fillMaxWidth(), ButtonKind.Quiet, sign = R.drawable.lucide_users)
}

@Composable
private fun Hint(text: String) = Text(text, Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp), look.inkQuiet, style = Type.small)

@Composable
private fun WithSign(sign: Int, text: String) {
	Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
		Sign(sign, Modifier.padding(top = 3.dp), tint = look.inkQuiet)
		Text(text, color = look.inkSoft)
	}
}

@Composable
private fun Choice(name: Int, note: String?, isOn: Boolean, onChange: (Boolean) -> Unit) {
	Row(
		Modifier.fillMaxWidth().toggleable(isOn, role = Role.Switch, onValueChange = onChange).heightIn(min = 48.dp),
		Arrangement.spacedBy(12.dp),
		Alignment.CenterVertically,
	) {
		Text(stringResource(name), Modifier.weight(1f), look.inkSoft)
		if (note != null) Text(note, Modifier.widthIn(max = 180.dp), look.inkQuiet, textAlign = TextAlign.End, style = Type.small)
		Switch(isOn)
	}
}

/** The people who may open a link. Each of them gets one of their own. */
@Composable
private fun Addresses(model: ShareViewModel) {
	Column {
		if (model.addresses.isNotEmpty())
			FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
				for (address in model.addresses) {
					val remove = stringResource(R.string.form_remove, address)
					Row(
						Modifier.padding(vertical = 4.dp)
							.surface(Shapes.round, look.quiet)
							.clip(Shapes.round)
							.clickable(role = Role.Button) { model.addresses -= address }
							.clearAndSetSemantics { contentDescription = remove }
							.heightIn(min = 40.dp)
							.padding(horizontal = 14.dp),
						Arrangement.spacedBy(8.dp),
						Alignment.CenterVertically,
					) {
						Text(address, style = Type.small)
						Sign(R.drawable.lucide_x, size = 14.dp, tint = look.inkQuiet)
					}
				}
			}
		Field(
			model.address,
			stringResource(R.string.item_value_email),
			hint = stringResource(if (model.addresses.size > 1) R.string.share_people_hint else R.string.share_one_person_hint),
			error = model.addressProblem?.let { if (it == R.string.share_too_many) stringResource(it, MOST_ADDRESSES) else stringResource(it) },
			keyboard = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Email, imeAction = ImeAction.Done),
			onDone = { model.takeAddress() },
		)
	}
}

/** Whoever makes another link should know about the ones that are open. */
@Composable
private fun OpenLinks(links: ItemLinks, title: String, onShow: () -> Unit) {
	val open = links.all.orEmpty().filter { it.status == ShareLinkStatus.Active }
	val first = open.firstOrNull() ?: return
	var revoking by remember { mutableStateOf<ShareLinkSummary?>(null) }
	Row(
		Modifier.fillMaxWidth().surface(Shapes.inner, look.quiet).padding(start = 16.dp, top = 6.dp, end = 4.dp, bottom = 6.dp),
		Arrangement.spacedBy(12.dp),
		Alignment.CenterVertically,
	) {
		Sign(R.drawable.lucide_link, tint = look.inkQuiet)
		Text(
			if (open.size == 1) stringResource(R.string.share_link_open, whoMay(first), validityOf(first), openedWord(first.accessCount))
			else stringResource(R.string.share_links_open, open.size, open.map { it.allowedEmail ?: stringResource(R.string.share_anyone) }.distinct().joinToString(", ")),
			Modifier.weight(1f).padding(vertical = 6.dp),
			look.inkSoft,
			style = Type.small,
		)
		if (open.size == 1) Button(stringResource(R.string.share_revoke), { revoking = first }, kind = ButtonKind.Quiet)
		else Button(stringResource(R.string.share_links_show), onShow, kind = ButtonKind.Quiet)
	}
	revoking?.let { link -> RevokeQuestion(title, { links.revoke(link.id) }) { revoking = null } }
}

/** Asks before a link opens nothing any more, because nobody can take that back. */
@Composable
fun RevokeQuestion(title: String, revoke: suspend () -> RuntimeErrorCode?, onLeave: () -> Unit) {
	val messages = LocalMessages.current
	val words = LocalResources.current
	val scope = rememberCoroutineScope()
	var isRevoking by remember { mutableStateOf(false) }
	Question(
		stringResource(R.string.share_revoke_title, title),
		stringResource(R.string.share_revoke),
		onConfirm = {
			isRevoking = true
			scope.launch {
				val problem = revoke()
				messages.say(Message(words.getString(problem?.text ?: R.string.share_revoked), isProblem = problem != null))
				onLeave()
			}
		},
		onLeave,
		cancel = stringResource(R.string.cancel),
		text = stringResource(R.string.share_revoke_text),
		isDangerous = true,
		busy = if (isRevoking) stringResource(R.string.share_revoking) else null,
	)
}

/** The links stand here once. What nobody has copied is gone with the page. */
@Composable
private fun NewLinks(model: ShareViewModel, actions: ShareActions, onLeave: (go: () -> Unit) -> Unit) {
	val made = model.links.filter { it.url != null }
	val first = made.firstOrNull()
	if (model.links.size > 1) ManyLinks(model, made, actions)
	else if (first != null)
		Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(16.dp)) {
			Text(stringResource(R.string.share_link_only_now), color = look.inkQuiet, style = Type.tiny)
			Text(first.url.orEmpty(), Modifier.padding(top = 4.dp, bottom = 14.dp), style = Type.secret.copy(fontSize = Type.small.fontSize))
			CopyButton("link", actions, R.string.share_copy) {
				actions.onCopy("link", first.url.orEmpty())
				model.markCopied(listOf(first.email))
			}
		}
	if (first?.endsAt != null) Text(whatHolds(model, first), color = look.inkSoft)
	Button(stringResource(R.string.done), { onLeave(actions.onBack) }, Modifier.padding(top = 4.dp), size = ButtonSize.Wide)
	Button(stringResource(R.string.share_links_all), { onLeave(actions.onShowAllLinks) }, Modifier.fillMaxWidth(), ButtonKind.Quiet)
}

/** Who may open it, how often and how long, in one breath. */
@Composable
private fun whatHolds(model: ShareViewModel, first: MadeLink): String {
	val isForMany = model.links.size > 1
	val moment = momentOf(checkNotNull(first.endsAt))
	val who =
		when {
			isForMany -> stringResource(R.string.share_says_people)
			first.email == null -> stringResource(R.string.share_says_anyone)
			else -> stringResource(R.string.share_says_person, first.email)
		}
	val once =
		if (!model.isOnce) stringResource(if (isForMany) R.string.share_says_end_many else R.string.share_says_end, moment)
		else if (isForMany) stringResource(R.string.share_says_once_each) + " " + stringResource(R.string.share_says_once_end_many, moment)
		else stringResource(R.string.share_says_once) + " " + stringResource(R.string.share_says_once_end, moment)
	return "$who $once"
}

@Composable
private fun CopyButton(place: String, actions: ShareActions, text: Int, onClick: () -> Unit) {
	val isCopied = actions.copied?.place == place
	Button(
		stringResource(if (isCopied) R.string.share_is_copied else text),
		onClick,
		kind = ButtonKind.Main,
		size = ButtonSize.Wide,
		sign = if (isCopied) R.drawable.lucide_check else R.drawable.lucide_copy,
	)
}

/** One link for each person. Each of them goes to somebody else. */
@Composable
private fun ManyLinks(model: ShareViewModel, made: List<MadeLink>, actions: ShareActions) {
	Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(16.dp), Arrangement.spacedBy(8.dp)) {
		Text(stringResource(R.string.share_links_only_now), color = look.inkQuiet, style = Type.small)
		CopyButton("links", actions, R.string.share_copy_all) {
			actions.onCopy("links", made.joinToString("\n") { "${it.email} ${it.url}" })
			model.markCopied(made.map(MadeLink::email))
		}
		for (link in model.links)
			Row(Modifier.heightIn(min = 56.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
				Sign(
					if (link.problem != null) R.drawable.lucide_circle_alert else if (link.isCopied) R.drawable.lucide_check else R.drawable.lucide_mail,
					tint = if (link.problem != null) look.dangerInk else if (link.isCopied) look.good else look.inkQuiet,
				)
				Column(Modifier.weight(1f)) {
					Text(link.email.orEmpty())
					if (link.problem != null) Text(stringResource(link.problem), color = look.dangerInk, style = Type.small)
				}
				when {
					link.problem != null -> Button(stringResource(R.string.share_again), { model.retry(link.email) })
					link.url == null -> Spinner()
					else -> {
						val place = "link ${link.email}"
						// The address needs the room.
						SignButton(
							if (actions.copied?.place == place) R.drawable.lucide_check else R.drawable.lucide_copy,
							stringResource(R.string.share_copy_for, link.email.orEmpty()),
							{
								actions.onCopy(place, link.url)
								model.markCopied(listOf(link.email))
							},
						)
					}
				}
			}
	}
}
