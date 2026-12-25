package com.bittery.mobile.ui.items

import androidx.activity.compose.BackHandler
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ItemHeading
import com.bittery.mobile.core.protocol.ItemListProjection
import com.bittery.mobile.core.protocol.ItemPlace
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.ItemSection
import com.bittery.mobile.core.protocol.ItemSorting
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.OfflineStatus
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.NothingHereYet
import com.bittery.mobile.ui.OfflineLine
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.EmptyPlace
import com.bittery.mobile.ui.components.LoadingRows
import com.bittery.mobile.ui.components.Opener
import com.bittery.mobile.ui.components.PaperRow
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.peopleWord
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.theme.tabular
import com.bittery.mobile.ui.vaults.firstNameOf
import com.bittery.mobile.ui.vaults.isWritable
import java.time.Month
import java.time.Year
import java.time.format.TextStyle

/** So few are in sight at once, and nobody has to sort them. */
private const val WORTH_SORTING = 4

/** From here on the name of a Vault says more than its sign. */
const val MANY_VAULTS = 8

/** The bar for the thumb lies above the end of every list. */
val aboveDock: PaddingValues
	@Composable
	get() {
		val below = WindowInsets.navigationBars.union(WindowInsets.ime).asPaddingValues().calculateBottomPadding()
		return PaddingValues(start = 16.dp, end = 16.dp, bottom = below + 100.dp)
	}

/** The list of one place, or what somebody searches in it. */
@Composable
fun ItemsScreen(
	model: ItemsViewModel,
	offline: OfflineStatus?,
	copies: RowCopies,
	onOpen: (itemId: String) -> Unit,
	onNew: (title: String) -> Unit,
	onNewVault: () -> Unit,
	/** Which Vault this is, above what lies in it. */
	vaultHead: @Composable (vault: VaultProjection, itemCount: Int, isClosed: Boolean) -> Unit,
) {
	val place by model.place.collectAsStateWithLifecycle()
	val list by model.list.collectAsStateWithLifecycle()
	val places by model.places.collectAsStateWithLifecycle()
	val found by model.found.collectAsStateWithLifecycle()
	val rows = rememberLazyListState()
	LaunchedEffect(place) { rows.scrollToItem(0) }
	BackHandler(place != ItemPlace.Everything) { model.goTo(ItemPlace.Everything) }
	if (found != null) return SearchResults(checkNotNull(found), places, copies, onOpen, model::goTo) { onNew(checkNotNull(found).query) }
	val shown = list
	val ways = places
	if (offline != null && offline.completeAt == null && ways?.itemCount == 0L) return NothingHereYet()
	Filters(place, places, model::goTo, onNewVault)
	OfflineLine(offline)
	when {
		shown == null || ways == null ->
			LoadingRows(Modifier.padding(start = 16.dp, top = 46.dp, end = 16.dp).surface(Shapes.box, look.paper, look.shadowPaper))
		else -> {
			val vault = (place as? ItemPlace.Vault)?.let { here -> ways.vaults.find { it.vaultId == here.vaultId } }
			val count = shown.sections.sumOf { it.items.size }
			// Not one Item of it opens, so it is the key that is missing here.
			val isClosed = vault != null && count == 0 && shown.unreadable > 0
			val head: (@Composable () -> Unit)? = vault?.let { { vaultHead(it, count, isClosed) } }
			if (count == 0 && (isClosed || shown.unreadable == 0L))
				Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(aboveDock)) {
					head?.invoke()
					if (!isClosed) Nothing(place, ways, onNew = { onNew("") }, onLeave = { model.goTo(ItemPlace.Everything) })
				}
			else ItemRows(shown, place, ways, rows, copies, onOpen, model::sort, model::goTo, head)
		}
	}
}

@Composable
private fun ItemRows(
	list: ItemListProjection,
	place: ItemPlace,
	places: ItemPlacesProjection,
	rows: LazyListState,
	copies: RowCopies,
	onOpen: (itemId: String) -> Unit,
	onSort: (ItemSorting) -> Unit,
	onGo: (ItemPlace) -> Unit,
	head: (@Composable () -> Unit)?,
) {
	val vaults = remember(places) { places.vaults.associateBy(VaultProjection::vaultId) }
	val count = list.sections.sumOf { it.items.size }
	LazyColumn(Modifier.fillMaxSize(), rows, aboveDock) {
		if (head != null) item(key = "head") { head() }
		// The order shares the line of the first heading.
		val order: @Composable (Modifier) -> Unit = { Order(list, isInVault = place is ItemPlace.Vault, onSort, it) }
		val hasHeadings = list.sections.firstOrNull()?.heading != null
		if (count > WORTH_SORTING && !hasHeadings)
			item(key = "order") {
				Row(Modifier.fillMaxWidth().heightIn(min = 46.dp), verticalAlignment = Alignment.CenterVertically) {
					Text(countText(count), Modifier.weight(1f).padding(start = Sizes.spacingInset), look.inkQuiet, style = Type.tiny.medium.tabular)
					order(Modifier)
				}
			}
		list.sections.forEachIndexed { index, section ->
			if (index > 0 && index == list.usedSections.toInt())
				item(key = "others") { GroupWord(stringResource(R.string.vaults_others), Modifier.padding(top = 28.dp)) }
			val heading = section.heading
			if (heading != null)
				item(key = "heading $index") {
					Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
						Box(Modifier.weight(1f)) {
							if (heading is ItemHeading.InVault) {
								val vault = vaults[heading.vaultId]
								if (vault != null) VaultHeading(vault) { onGo(ItemPlace.Vault(vault.vaultId)) }
							} else GroupWord(headingText(heading))
						}
						if (index == 0 && count > WORTH_SORTING) order(Modifier.padding(top = 8.dp))
					}
				}
			val saysVault = place !is ItemPlace.Vault && heading !is ItemHeading.InVault
			paper(section) { item ->
				ItemRow(
					item,
					copies,
					onOpen = { onOpen(item.itemId) },
					vault = if (saysVault) vaults[item.vaultId] else null,
					hasManyVaults = vaults.size > MANY_VAULTS,
				)
			}
		}
		val unreadable = list.unreadable.toInt()
		items(unreadable) { index ->
			PaperRow(index == 0, index == unreadable - 1, Modifier.padding(top = if (index == 0) 12.dp else 0.dp)) { UnreadableRow() }
		}
	}
}

private fun LazyListScope.paper(
	section: ItemSection,
	row: @Composable (ListedItem) -> Unit,
) {
	itemsIndexed(section.items, key = { _, item -> item.itemId }, contentType = { _, _ -> "item" }) { index, item ->
		PaperRow(index == 0, index == section.items.lastIndex, Modifier.animateItem()) { row(item) }
	}
}

@Composable
private fun UnreadableRow() {
	Row(
		Modifier.heightIn(min = Sizes.spacingRow).padding(horizontal = Sizes.spacingInset + 8.dp),
		Arrangement.spacedBy(18.dp),
		Alignment.CenterVertically,
	) {
		Sign(R.drawable.lucide_triangle_alert, tint = look.inkSoft)
		Text(stringResource(R.string.vaults_detail_items_unreadable), color = look.inkSoft)
	}
}

@Composable
fun GroupWord(text: String, modifier: Modifier = Modifier) {
	Text(
		text,
		modifier.padding(start = Sizes.spacingInset, top = 16.dp, bottom = 8.dp).semantics { heading() },
		color = look.inkQuiet,
		style = Type.tiny.medium,
	)
}

@Composable
private fun VaultHeading(vault: VaultProjection, onClick: () -> Unit) {
	Row(
		Modifier.padding(top = 8.dp)
			.clip(Shapes.round)
			.clickable(onClickLabel = stringResource(R.string.vault_open), role = Role.Button, onClick = onClick)
			.semantics { heading() }
			.heightIn(min = 48.dp)
			.padding(start = Sizes.spacingInset, end = 8.dp),
		Arrangement.spacedBy(10.dp),
		Alignment.CenterVertically,
	) {
		VaultSign(vault, size = 18.dp)
		Text(vault.name, Modifier.weight(1f, fill = false), maxLines = 1, style = Type.row.medium)
		Sign(R.drawable.lucide_chevron_right, size = 14.dp, tint = look.inkQuiet)
	}
}

@StringRes
private fun nameOf(sorting: ItemSorting) =
	when (sorting) {
		ItemSorting.ByVault -> R.string.sort_by_vault
		ItemSorting.ByUse -> R.string.sort_by_use
		ItemSorting.ByName -> R.string.sort_by_name
		ItemSorting.ByChange -> R.string.sort_by_change
	}

/** In which order the list is, and the way to another one. */
@Composable
private fun Order(list: ItemListProjection, isInVault: Boolean, onSort: (ItemSorting) -> Unit, modifier: Modifier = Modifier) {
	var isChoosing by remember { mutableStateOf(false) }
	val name = stringResource(nameOf(list.sorting))
	Opener(name, stringResource(R.string.sort_current, name), { isChoosing = true }, modifier)
	if (isChoosing)
		ChoiceSheet(
			stringResource(R.string.sort),
			ItemSorting.entries.filter { !isInVault || it != ItemSorting.ByVault }.map { Choice(it, stringResource(nameOf(it))) },
			list.sorting,
			onSort,
			onLeave = { isChoosing = false },
		)
}

@Composable
fun countText(count: Int) =
	if (count == 1) stringResource(R.string.items_count_one) else stringResource(R.string.items_count, count)

@Composable
private fun headingText(heading: ItemHeading): String =
	when (heading) {
		is ItemHeading.InVault -> ""
		is ItemHeading.Letter -> heading.letter
		ItemHeading.Today -> stringResource(R.string.time_today)
		ItemHeading.Yesterday -> stringResource(R.string.time_yesterday)
		ItemHeading.LastWeek -> stringResource(R.string.time_last_week)
		ItemHeading.NeverUsed -> stringResource(R.string.used_never)
		is ItemHeading.Month -> {
			val month = Month.of(heading.month.toInt()).getDisplayName(TextStyle.FULL_STANDALONE, LocalResources.current.configuration.locales[0])
			when {
				heading.isNow -> stringResource(R.string.time_earlier_in, month)
				heading.year == Year.now().value -> month
				else -> "$month ${heading.year}"
			}
		}
	}

/** What stands where a list would be. */
@Composable
private fun Nothing(place: ItemPlace, places: ItemPlacesProjection, onNew: () -> Unit, onLeave: () -> Unit) {
	val around = Modifier.padding(vertical = 8.dp)
	val toAll: @Composable () -> Unit = {
		Button(stringResource(R.string.all_items), onLeave, size = ButtonSize.Big)
	}
	when (place) {
		ItemPlace.Everything ->
			EmptyPlace(stringResource(R.string.welcome), stringResource(R.string.welcome_text), around, R.drawable.lucide_plus, isWelcome = true) {
				if (places.vaults.any(VaultProjection::isWritable))
					Button(stringResource(R.string.item_first), onNew, kind = ButtonKind.Main, size = ButtonSize.Big, sign = R.drawable.lucide_plus)
			}
		ItemPlace.Favorites ->
			EmptyPlace(stringResource(R.string.favorites_none), stringResource(R.string.favorites_none_text), around) { toAll() }
		is ItemPlace.Tag ->
			EmptyPlace(stringResource(R.string.tag_none, place.tag), stringResource(R.string.tag_none_text), around) { toAll() }
		is ItemPlace.Vault -> {
			val vault = places.vaults.find { it.vaultId == place.vaultId }
			if (vault == null)
				EmptyPlace(stringResource(R.string.vault_missing), stringResource(R.string.vault_missing_text), around) { toAll() }
			else
				EmptyPlace(stringResource(R.string.vault_empty), whoSeesIt(vault), around, R.drawable.lucide_plus.takeIf { vault.isWritable }) {
					if (vault.isWritable)
						Button(stringResource(R.string.item_first_login), onNew, kind = ButtonKind.Main, size = ButtonSize.Big, sign = R.drawable.lucide_plus)
				}
		}
		ItemPlace.Trash -> Unit
	}
}

@Composable
private fun whoSeesIt(vault: VaultProjection): String {
	val others = vault.members.filter { !it.isYou }.map { firstNameOf(it.name) }
	return when (others.size) {
		0 -> stringResource(R.string.vault_empty_only_you)
		1 -> stringResource(R.string.vault_empty_one_other, others[0])
		else -> stringResource(R.string.vault_empty_others, LocalResources.current.peopleWord(others))
	}
}
