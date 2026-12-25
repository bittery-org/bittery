package com.bittery.mobile.ui.sharing

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.OwnShareLink
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.LoadingRows
import com.bittery.mobile.ui.components.PaperRow
import com.bittery.mobile.ui.components.QuietPlace
import com.bittery.mobile.ui.components.Tile
import com.bittery.mobile.ui.items.aboveDock
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import kotlinx.coroutines.launch

class OwnLinksViewModel(private val core: CoreClient, private val accountId: String) : ViewModel() {
	/** `null` until the Server has answered. */
	var links by mutableStateOf<List<OwnShareLink>?>(null)
		private set

	var problem by mutableStateOf<RuntimeErrorCode?>(null)
		private set

	init {
		load()
	}

	fun load() {
		problem = null
		viewModelScope.launch { read() }
	}

	private suspend fun read() {
		when (val outcome = core.request(RuntimeRequest.ListOwnShareLinks(accountId))) {
			is RuntimeOutcome.Failed -> problem = outcome.value.code
			is RuntimeOutcome.Succeeded -> links = (outcome.value as? RuntimeResponse.OwnShareLinks)?.links
		}
	}

	/** Answers with what went wrong. */
	suspend fun revoke(link: OwnShareLink): RuntimeErrorCode? {
		val outcome = core.request(RuntimeRequest.RevokeShareLink(accountId, link.itemId, link.link.id))
		if (outcome is RuntimeOutcome.Failed) return outcome.value.code
		read()
		return null
	}
}

/** Every link that this person has made and that still opens something, over all Vaults. */
@Composable
fun OwnLinksScreen(model: OwnLinksViewModel) {
	val links = model.links
	var revoking by remember { mutableStateOf<OwnShareLink?>(null) }
	val missing = stringResource(R.string.links_item_away)
	val untitled = stringResource(R.string.untitled)
	fun titleOf(link: OwnShareLink) = link.item?.let { it.title.ifEmpty { untitled } } ?: missing
	val problem = model.problem
	if (problem != null)
		return QuietPlace(
			R.drawable.lucide_wifi_off,
			title = stringResource(R.string.links_not_here),
			text = stringResource(if (problem == RuntimeErrorCode.ConnectionRequired) R.string.share_links_failed else problem.text),
		) { Button(stringResource(R.string.try_again), model::load, size = ButtonSize.Big) }
	if (links == null) return LoadingRows(Modifier.padding(16.dp).surface(Shapes.box, look.paper, look.shadowPaper))
	LazyColumn(Modifier.fillMaxSize(), contentPadding = aboveDock) {
		item(key = "title") {
			Text(
				stringResource(R.string.item_share_history),
				Modifier.padding(start = Sizes.spacingInset, top = 12.dp, bottom = 8.dp).semantics { heading() },
				style = Type.title,
			)
		}
		if (links.isEmpty()) item(key = "nothing") { QuietPlace(R.drawable.lucide_link, text = stringResource(R.string.links_nothing)) }
		else
			item(key = "lead") {
				Text(
					stringResource(R.string.share_links_intro),
					Modifier.padding(start = Sizes.spacingInset, bottom = 12.dp),
					color = look.inkSoft,
					style = Type.small,
				)
			}
		itemsIndexed(links, key = { _, link -> link.link.id }) { index, link ->
			PaperRow(index == 0, index == links.lastIndex, Modifier.animateItem()) { LinkRow(link, titleOf(link)) { revoking = link } }
		}
	}
	revoking?.let { link -> RevokeQuestion(titleOf(link), { model.revoke(link) }) { revoking = null } }
}

@Composable
private fun LinkRow(link: OwnShareLink, title: String, onRevoke: () -> Unit) {
	val once = if (link.link.isOneTimeUse) stringResource(R.string.share_once_word) else null
	Row(
		Modifier.fillMaxWidth().heightIn(min = 92.dp).padding(start = Sizes.spacingInset, end = 4.dp),
		Arrangement.spacedBy(Sizes.spacingMid),
		Alignment.CenterVertically,
	) {
		Tile(title, sign = R.drawable.lucide_link)
		Column(Modifier.weight(1f).padding(vertical = 8.dp).semantics(mergeDescendants = true) {}) {
			Text(title, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.row.medium)
			link.item?.let { Text(it.vaultName, color = look.inkSoft, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.small) }
			Text(whoMay(link.link), color = look.inkSoft, style = Type.small)
			Text(listOfNotNull(validityOf(link.link), openedWord(link.link.accessCount), once).joinToString(", "), color = look.inkQuiet, style = Type.tiny)
		}
		val said = stringResource(R.string.share_revoke_named, title)
		Button(stringResource(R.string.share_revoke), onRevoke, Modifier.semantics { contentDescription = said }, ButtonKind.Quiet)
	}
}
