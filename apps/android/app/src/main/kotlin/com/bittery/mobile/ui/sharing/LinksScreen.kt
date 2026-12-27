package com.bittery.mobile.ui.sharing

import android.text.format.DateFormat
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.ui.items.LocalDesktopServer
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.observeOpen
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.ObservationRequest
import com.bittery.mobile.core.protocol.RuntimeProjection
import com.bittery.mobile.core.protocol.ShareAccessLog
import com.bittery.mobile.core.protocol.ShareLinkStatus
import com.bittery.mobile.core.protocol.ShareLinkSummary
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.components.RowLine
import com.bittery.mobile.ui.components.Spinner
import com.bittery.mobile.ui.items.ItemSubPage
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Date
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

class LinksViewModel(core: CoreClient, accountId: String, itemId: String) : ViewModel() {
	val item: StateFlow<ListedItem?> =
		core.observeOpen(ObservationRequest.OpenItem(accountId, itemId))
			.map { (it as RuntimeProjection.OpenItem?)?.value?.item?.listed }
			.stateIn(viewModelScope, SharingStarted.Lazily, null)

	val links = ItemLinks(core, accountId, itemId, viewModelScope)
}

/** Every link that somebody has made for an Item: who may open it, how long, and who did. */
@Composable
fun LinksScreen(model: LinksViewModel, onNew: () -> Unit, onBack: () -> Unit) {
	val item by model.item.collectAsStateWithLifecycle()
	val links = model.links
	val all = links.all
	ItemSubPage(item, stringResource(R.string.item_share_history), onBack) {
		when {
			links.hasFailed -> {
				Text(stringResource(R.string.share_links_failed), color = look.inkSoft)
				Button(stringResource(R.string.try_again), links::load)
			}
			all == null ->
				Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
					Spinner()
					Text(stringResource(R.string.share_links_loading), color = look.inkSoft)
				}
			else -> {
				Text(stringResource(if (all.isEmpty()) R.string.share_links_none else R.string.share_links_intro), color = look.inkSoft)
				Column {
					all.forEachIndexed { index, link ->
						if (index > 0) RowLine()
						LinkLine(link, links, item?.title.orEmpty())
					}
				}
				if (LocalDesktopServer.current) Text(stringResource(R.string.private_links_unavailable), color = look.inkSoft)
				else Button(stringResource(R.string.share_new_link), onNew, sign = R.drawable.lucide_link)
			}
		}
	}
}

@Composable
private fun LinkLine(link: ShareLinkSummary, links: ItemLinks, title: String) {
	val scope = rememberCoroutineScope()
	val messages = LocalMessages.current
	val words = LocalResources.current
	val isActive = link.status == ShareLinkStatus.Active
	var isRevoking by remember { mutableStateOf(false) }
	Column(Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 4.dp)) {
		Text(whoMay(link), color = if (isActive) look.ink else look.inkSoft, style = Type.row.medium)
		val once = if (link.isOneTimeUse) stringResource(R.string.share_once_word) else null
		Text(
			listOfNotNull(validityOf(link), openedWord(link.accessCount), once, stringResource(R.string.share_made_on, dayAndTime(link.createdAt))).joinToString(", "),
			color = look.inkSoft,
			style = Type.small,
		)
		Row(Modifier.offset(x = (-12).dp)) {
			val isOpen = link.id in links.accesses
			Button(
				stringResource(R.string.share_accesses),
				{ scope.launch { links.toggleAccesses(link.id)?.let { messages.say(Message(words.getString(it.text), isProblem = true)) } } },
				kind = ButtonKind.Quiet,
				sign = if (isOpen) R.drawable.lucide_chevron_up else R.drawable.lucide_chevron_down,
			)
			if (isActive) Button(stringResource(R.string.share_revoke), { isRevoking = true }, kind = ButtonKind.Quiet)
		}
		if (link.id in links.accesses) Accesses(links.accesses[link.id])
	}
	if (isRevoking) RevokeQuestion(title, { links.revoke(link.id) }) { isRevoking = false }
}

@Composable
private fun Accesses(accesses: List<ShareAccessLog>?) {
	Column(Modifier.fillMaxWidth().padding(bottom = 10.dp).surface(Shapes.inner, look.quiet).padding(horizontal = 16.dp, vertical = 12.dp), Arrangement.spacedBy(6.dp)) {
		when {
			accesses == null -> Text(stringResource(R.string.share_accesses_loading), color = look.inkSoft, style = Type.small)
			accesses.isEmpty() -> Text(stringResource(R.string.share_accesses_none), color = look.inkSoft, style = Type.small)
			else ->
				for (access in accesses) {
					val word =
						when {
							access.success -> stringResource(R.string.share_access_ok)
							access.tries > 1 -> stringResource(R.string.share_access_no_often, access.tries)
							else -> stringResource(R.string.share_access_no)
						}
					val rest = listOfNotNull(dayAndTime(access.accessedAt), access.accessedByEmail).joinToString(", ")
					val ink = if (access.success) look.ink else look.dangerInk
					Text(
						buildAnnotatedString {
							withStyle(SpanStyle(ink, fontWeight = FontWeight.Medium)) { append(word) }
							append(" $rest")
						},
						color = look.inkSoft,
						style = Type.small,
					)
				}
		}
	}
}

@Composable
private fun dayAndTime(moment: String): String {
	val here = OffsetDateTime.parse(moment).atZoneSameInstant(ZoneId.systemDefault())
	val day = here.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(LocalResources.current.configuration.locales[0]))
	return "$day, ${DateFormat.getTimeFormat(LocalContext.current).format(Date.from(here.toInstant()))}"
}
