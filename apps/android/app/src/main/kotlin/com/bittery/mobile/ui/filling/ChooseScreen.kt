package com.bittery.mobile.ui.filling

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import com.bittery.mobile.AppGraph
import com.bittery.mobile.R
import com.bittery.mobile.autofill.Asking
import com.bittery.mobile.autofill.FieldUse
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.platform.LocalIconServer
import com.bittery.mobile.platform.iconServer
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.QuietPlace
import com.bittery.mobile.ui.components.RowLine
import com.bittery.mobile.ui.components.Switch
import com.bittery.mobile.ui.components.Tile
import com.bittery.mobile.ui.components.Trouble
import com.bittery.mobile.ui.components.foundText
import com.bittery.mobile.ui.items.BackButton
import com.bittery.mobile.ui.items.GroupWord
import com.bittery.mobile.ui.items.ItemTile
import com.bittery.mobile.ui.items.ItemsViewModel
import com.bittery.mobile.ui.items.LocalServerUrl
import com.bittery.mobile.ui.items.detailOf
import com.bittery.mobile.ui.outside.nameOfServer
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface

/** Whoever asks, as a person knows it. */
val Asking.name
	get() = when (this) {
		is Asking.App -> label
		is Asking.Website -> nameOfServer(address)
		is Asking.Page -> address?.let(::nameOfServer) ?: label
	}

/** Host and port of a saved address. Somebody has typed it, so it can be anything. */
private fun placeOf(address: String) = address.substringAfter("://").substringBefore('/')

/** All Logins, for a field of another app. */
@Composable
fun ChooseScreen(graph: AppGraph, account: AccountStatus, asking: Asking, uses: Set<FieldUse>, onFill: (Map<FieldUse, String>) -> Unit, onLeave: () -> Unit) {
	val owner = rememberViewModelStoreOwner()
	val model = viewModel(owner) { ChooseViewModel(graph.logins, asking, uses, onFill) }
	val list = viewModel(owner) { ItemsViewModel(graph.core, account.accountId, graph.settings) }
	val shown by list.list.collectAsStateWithLifecycle()
	val found by list.found.collectAsStateWithLifecycle()
	val places by list.places.collectAsStateWithLifecycle()
	val result = found
	val all = if (result == null) shown?.sections.orEmpty().flatMap { it.items } else result.result.here.map { it.item } + result.result.near
	val logins = all.filter { it.category == ItemCategory.Login }.distinctBy { it.itemId }
	CompositionLocalProvider(LocalServerUrl provides account.displayIdentity?.serverUrl.orEmpty(), LocalIconServer provides account.iconServer) {
		Column(
			Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(look.sheet, look.sheetEnd))).safeDrawingPadding().imePadding().padding(horizontal = 16.dp),
		) {
			BackButton(onLeave)
			Text(stringResource(R.string.mobile_fill_choose_title), Modifier.semantics { heading() }, style = Type.title)
			Text(stringResource(R.string.window_for_page, model.asking.name), Modifier.padding(top = 2.dp, bottom = 14.dp), look.inkSoft)
			if (model.isSuspicious)
				Trouble(R.drawable.lucide_triangle_alert, stringResource(R.string.window_fake_title), stringResource(R.string.window_foreign_text), Modifier.padding(bottom = 14.dp))
			val ask = stringResource(R.string.search_ask)
			Field(list.query, ask, Modifier.padding(bottom = 8.dp), placeholder = ask, hasNameInside = false)
			LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp)) {
				val first = model.fitting.orEmpty().ifEmpty { model.sameHost }
				if (result == null && first.isNotEmpty()) {
					items(first, key = { "first ${it.accountId} ${it.itemId}" }) { login ->
						if (login !== first.first()) RowLine()
						val item = logins.find { login.accountId == account.accountId && it.itemId == login.itemId }
						// Several services of one machine differ only in their address.
						val below = listOfNotNull(login.userName, login.address.takeIf { model.isPortOpen }?.let(::placeOf), login.vaultName)
						LoginRow(login.title, "", below, { if (item != null) ItemTile(item) else Tile(login.title) }) { model.pick(login) }
					}
					item { GroupWord(stringResource(R.string.list_other)) }
				}
				if (result != null && logins.isEmpty()) item { QuietPlace(R.drawable.lucide_search, title = stringResource(R.string.search_nothing, result.query)) }
				val others = if (result == null) logins.filter { item -> first.none { it.accountId == account.accountId && it.itemId == item.itemId } } else logins
				items(others, key = { it.itemId }) { item ->
					if (item !== others.first()) RowLine()
					val vault = places?.vaults?.find { it.vaultId == item.vaultId }
					LoginRow(item.title, result?.result?.marked.orEmpty(), listOf(detailOf(item), vault?.name.orEmpty()), { ItemTile(item) }) { model.pick(account.accountId, item) }
				}
			}
		}
		model.picked?.let { ForeignQuestion(model, it) }
	}
}

@Composable
private fun LoginRow(title: String, query: String, below: List<String>, tile: @Composable () -> Unit, onChoose: () -> Unit) =
	Row(
		Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onChoose).heightIn(min = Sizes.spacingRow).padding(horizontal = 4.dp, vertical = 8.dp),
		Arrangement.spacedBy(Sizes.spacingMid),
		Alignment.CenterVertically,
	) {
		tile()
		Column(Modifier.weight(1f)) {
			Text(foundText(title.ifEmpty { stringResource(R.string.untitled) }, query), overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.row.medium)
			// What does not fit goes below, because the Vault tells two logins with the same name apart.
			FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
				for (part in below.filter(String::isNotEmpty)) Text(part, color = look.inkSoft, overflow = TextOverflow.Ellipsis, maxLines = 1, style = Type.small)
			}
		}
	}

/** Shows both side by side, so that nobody gives a password to somebody who only looks right. */
@Composable
private fun ForeignQuestion(model: ChooseViewModel, login: Picked) {
	val asking = model.asking
	val isForeign = login.isForeign
	Question(
		title =
			stringResource(
				when {
					asking is Asking.Page -> R.string.mobile_fill_page_title
					model.isPortOpen -> R.string.mobile_fill_port_title
					!isForeign -> R.string.window_http_title
					asking is Asking.App -> R.string.mobile_fill_foreign_app_title
					else -> R.string.window_foreign_title
				},
			),
		text =
			stringResource(
				when {
					asking is Asking.Page -> R.string.mobile_fill_page_text
					model.isPortOpen -> R.string.mobile_fill_port_text
					model.isReadable -> R.string.window_http_text
					asking is Asking.App -> R.string.mobile_fill_foreign_app_text
					else -> R.string.window_foreign_text
				},
			),
		confirm = stringResource(R.string.window_foreign_fill),
		cancel = stringResource(R.string.cancel),
		onConfirm = { model.fill(login) },
		onLeave = model::drop,
		busy = if (model.isWorking) stringResource(R.string.window_fill) else null,
		isCautious = true,
	) {
		Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(16.dp), Arrangement.spacedBy(12.dp)) {
			Fact(stringResource(R.string.window_saved_for), login.website?.let(::placeOf) ?: login.title.ifEmpty { stringResource(R.string.untitled) })
			WhoAsks(asking)

		}
		// Without a certificate nobody could tell this app from another one next time.
		if (isForeign && asking is Asking.App && asking.app.certificates.isNotEmpty())
			SwitchRow(stringResource(R.string.mobile_fill_remember, asking.label), model.isRemembered) { model.isRemembered = it }
		if (model.hasFailed) Problem(stringResource(R.string.save_failed))
	}
}

/** Whom somebody gives a password to. For a page that nobody vouches for, also who shows it. */
@Composable
fun WhoAsks(asking: Asking) =
	when (asking) {
		is Asking.Page -> {
			Fact(stringResource(R.string.mobile_fill_page_says), asking.address?.let(::nameOfServer) ?: stringResource(R.string.mobile_fill_page_silent))
			Fact(stringResource(R.string.mobile_fill_page_shown_by), asking.label, asking.packageName.takeIf { it != asking.label })
		}
		is Asking.App -> Fact(stringResource(R.string.window_shown_is), asking.label, asking.app.packageName.takeIf { it != asking.label })
		is Asking.Website -> Fact(stringResource(R.string.window_shown_is), asking.name)
	}

@Composable
fun Fact(name: String, value: String, note: String? = null) =
	Column(Modifier.semantics(mergeDescendants = true) {}) {
		Text(name, color = look.inkQuiet, style = Type.small)
		Text(value, style = Type.value)
		if (note != null) Text(note, color = look.inkQuiet, style = Type.small)
	}

@Composable
fun SwitchRow(text: String, isOn: Boolean, onChange: (Boolean) -> Unit) =
	Row(
		Modifier.fillMaxWidth().toggleable(isOn, role = Role.Switch, onValueChange = onChange).heightIn(min = 56.dp),
		Arrangement.spacedBy(12.dp),
		Alignment.CenterVertically,
	) {
		Text(text, Modifier.weight(1f))
		Switch(isOn)
	}
