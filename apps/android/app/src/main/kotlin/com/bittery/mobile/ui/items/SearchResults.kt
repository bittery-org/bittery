package com.bittery.mobile.ui.items

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ItemHit
import com.bittery.mobile.core.protocol.ItemPlace
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.QuietPlace
import com.bittery.mobile.ui.components.RowLine
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.components.foundText
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium

/** What stands in place of the list while somebody types. Core has put it in order. */
@Composable
fun SearchResults(
	found: Found,
	places: ItemPlacesProjection?,
	copies: RowCopies,
	onOpen: (itemId: String) -> Unit,
	onGo: (ItemPlace) -> Unit,
	/** Whoever has this name or address in the Team. */
	people: List<TeamPageMember>,
	onPerson: (TeamPageMember) -> Unit,
	/** Makes what nobody has yet. */
	onNew: () -> Unit,
) {
	val result = found.result
	val vaults = places?.vaults.orEmpty().associateBy(VaultProjection::vaultId)
	val isNothing =
		result.here.isEmpty() && result.elsewhere.isEmpty() && result.vaults.isEmpty() && result.tags.isEmpty() &&
			result.deleted.isEmpty() && result.near.isEmpty() && people.isEmpty()
	if (isNothing)
		return QuietPlace(
			R.drawable.lucide_search,
			Modifier.padding(horizontal = 16.dp),
			stringResource(R.string.search_nothing, found.query),
			stringResource(R.string.search_nothing_text),
		) { Button(stringResource(R.string.search_make, found.query), onNew, size = ButtonSize.Big, sign = R.drawable.lucide_plus) }
	val hit: @Composable (ItemHit) -> Unit = { hit ->
		ItemRow(
			hit.item,
			copies,
			onOpen = { onOpen(hit.item.itemId) },
			vault = vaults[hit.item.vaultId],
			hasManyVaults = vaults.size > MANY_VAULTS,
			query = result.marked,
			reason = hit.reason,
		)
	}
	LazyColumn(Modifier.fillMaxSize(), contentPadding = aboveDock) {
		val leading: LazyListScope.() -> Unit = { places(found, places, vaults, onGo) }
		if (result.isPlaceMeant) leading()
		if (result.here.isNotEmpty()) hits("here", result.here, result.hereCount.toInt(), hit)
		if (result.elsewhere.isNotEmpty()) {
			if (result.here.isNotEmpty()) item { GroupWord(stringResource(R.string.search_elsewhere)) }
			hits("elsewhere", result.elsewhere, result.elsewhereCount.toInt(), hit, hasCount = result.here.isEmpty())
		}
		if (!result.isPlaceMeant) leading()
		if (people.isNotEmpty()) {
			item { GroupWord(stringResource(R.string.search_people)) }
			items(people, key = { "person ${it.userId}" }) { person -> PlaceRow(person.name, person.email, found.query, { Avatar(person.name) }) { onPerson(person) } }
		}
		if (result.deleted.isNotEmpty()) {
			item { GroupWord(stringResource(R.string.search_deleted)) }
			items(result.deleted, key = { "deleted ${it.itemId}" }) { ItemRow(it, copies, { onOpen(it.itemId) }, query = found.query) }
		}
		if (result.near.isNotEmpty()) {
			item { GroupWord(stringResource(R.string.search_did_you_mean, found.query)) }
			items(result.near, key = { it.itemId }) { ItemRow(it, copies, { onOpen(it.itemId) }, vault = vaults[it.vaultId]) }
		}
	}
}

private fun LazyListScope.hits(
	key: String,
	hits: List<ItemHit>,
	count: Int,
	row: @Composable (ItemHit) -> Unit,
	hasCount: Boolean = true,
) {
	if (hasCount) item(key = "$key count") { GroupWord(countText(count), Modifier.semantics { liveRegion = LiveRegionMode.Polite }) }
	items(hits, key = { it.item.itemId }, contentType = { "item" }) { hit ->
		if (hit !== hits.first()) RowLine()
		row(hit)
	}
	if (count > hits.size)
		item(key = "$key more") {
			Text(stringResource(R.string.search_more, count - hits.size), Modifier.padding(12.dp), color = look.inkSoft)
		}
}

/** Vaults and tags that lead to a list. */
private fun LazyListScope.places(
	found: Found,
	places: ItemPlacesProjection?,
	vaults: Map<String, VaultProjection>,
	onGo: (ItemPlace) -> Unit,
) {
	val (hits, tags) = found.result.vaults to found.result.tags
	if (hits.isEmpty() && tags.isEmpty()) return
	item(key = "places") { GroupWord(stringResource(R.string.search_also)) }
	items(hits, key = { "vault ${it.vaultId}" }) { hit ->
		val vault = vaults[hit.vaultId]
		if (vault != null)
			PlaceRow(vault.name, countText(hit.itemCount.toInt()), found.query, { VaultSign(vault, size = 20.dp) }) { onGo(ItemPlace.Vault(vault.vaultId)) }
	}
	items(tags, key = { "tag $it" }) { tag ->
		val color = places?.tags?.find { it.name == tag }?.color?.toInt() ?: 0
		PlaceRow(tag, stringResource(R.string.tag), found.query, { TagDot(color, 10.dp) }) { onGo(ItemPlace.Tag(tag)) }
	}
}

@Composable
private fun PlaceRow(name: String, detail: String, query: String, sign: @Composable () -> Unit, onClick: () -> Unit) {
	Row(
		Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = Sizes.spacingRow).padding(horizontal = Sizes.spacingInset),
		Arrangement.spacedBy(Sizes.spacingMid),
		Alignment.CenterVertically,
	) {
		Box(Modifier.size(Sizes.spacingTile), Alignment.Center) { sign() }
		Column(Modifier.weight(1f)) {
			Text(foundText(name, query), style = Type.row.medium)
			Text(detail, color = look.inkSoft, style = Type.small)
		}
		Sign(R.drawable.lucide_chevron_right, size = 14.dp, tint = look.inkQuiet)
	}
}
