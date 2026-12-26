package com.bittery.mobile.ui.items

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.ItemPlace
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.components.Choice
import com.bittery.mobile.ui.components.ChoiceSheet
import com.bittery.mobile.ui.components.Chosen
import com.bittery.mobile.ui.components.SheetEntry
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.VaultSign
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.quiet
import com.bittery.mobile.ui.theme.surface

/** So many of the ones used last or most stand on top where somebody chooses. */
const val MOST_RECENT = 6
private const val MOST_USED = 5

private enum class Choosing { Vault, Tag }

/** The ways into the list: all of it, the favourites, one Vault, one tag. */
@Composable
fun Filters(place: ItemPlace, places: ItemPlacesProjection?, onGo: (ItemPlace) -> Unit, onNewVault: () -> Unit, modifier: Modifier = Modifier) {
	var choosing by remember { mutableStateOf<Choosing?>(null) }
	val vault = (place as? ItemPlace.Vault)?.let { here -> places?.vaults?.find { it.vaultId == here.vaultId } }
	val tag = (place as? ItemPlace.Tag)?.let { here -> places?.tags?.find { it.name == here.tag } }
	Row(
		modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp).selectableGroup(),
		Arrangement.spacedBy(4.dp),
	) {
		Filter(stringResource(R.string.all), place == ItemPlace.Everything) { onGo(ItemPlace.Everything) }
		Filter(stringResource(R.string.favorites), place == ItemPlace.Favorites) { onGo(ItemPlace.Favorites) }
		Filter(
			stringResource(R.string.vault),
			isChosen = vault != null,
			opens = true,
			sign = vault?.let { { VaultSign(it) } },
		) {
			choosing = Choosing.Vault
		}
		Filter(
			stringResource(R.string.tag),
			isChosen = tag != null,
			opens = true,
			isEnabled = places?.tags?.isNotEmpty() == true,
			sign = tag?.let { { TagDot(it.color.toInt()) } },
		) {
			choosing = Choosing.Tag
		}
	}
	if (tag != null) {
		val name = stringResource(R.string.tag_named, tag.name)
		Chosen(name, stringResource(R.string.filter_remove, name), { onGo(ItemPlace.Everything) }, Modifier.padding(start = 28.dp, top = 4.dp, bottom = 4.dp)) { TagDot(tag.color.toInt()) }
	}
	if (places != null)
		when (choosing) {
			Choosing.Vault -> VaultSheet(places, vault, onGo, onNewVault) { choosing = null }
			Choosing.Tag -> TagSheet(places, tag?.name, onGo) { choosing = null }
			null -> Unit
		}
}

@Composable
private fun VaultSheet(places: ItemPlacesProjection, chosen: VaultProjection?, onGo: (ItemPlace) -> Unit, onNew: () -> Unit, onLeave: () -> Unit) {
	val waits = stringResource(R.string.vault_waits)
	fun choice(vault: VaultProjection) =
		Choice(vault.vaultId, vault.name, note = waits.takeIf { vault.isWaiting }, alias = vault.shortForm, sign = { VaultSign(vault, size = 18.dp) })
	ChoiceSheet(
		stringResource(R.string.vault_open),
		places.vaults.map(::choice),
		chosen?.vaultId,
		onChoose = { onGo(ItemPlace.Vault(it)) },
		onLeave,
		ask = stringResource(R.string.vault_find),
		usual = places.recentVaultIds.take(MOST_RECENT).mapNotNull { id -> places.vaults.find { it.vaultId == id }?.let(::choice) },
		usualTitle = stringResource(R.string.ui_choice_recent),
	) {
		SheetEntry(R.drawable.lucide_plus, R.string.vault_new, {
			onLeave()
			onNew()
		})
	}
}

@Composable
private fun TagSheet(places: ItemPlacesProjection, chosen: String?, onGo: (ItemPlace) -> Unit, onLeave: () -> Unit) {
	val choices = places.tags.map { tag -> Choice(tag.name, tag.name, sign = { TagDot(tag.color.toInt(), 10.dp) }) }
	ChoiceSheet(
		stringResource(R.string.tag_choose),
		choices.sortedBy { it.label.lowercase() },
		chosen,
		onChoose = { onGo(ItemPlace.Tag(it)) },
		onLeave,
		ask = stringResource(R.string.tag_find),
		usual = choices.take(MOST_USED),
		usualTitle = stringResource(R.string.used_often),
	)
}

@Composable
fun TagDot(color: Int, size: Dp = 8.dp) {
	Box(Modifier.size(size).background(look.tags[color], Shapes.round))
}

@Composable
private fun Filter(
	text: String,
	isChosen: Boolean,
	opens: Boolean = false,
	isEnabled: Boolean = true,
	sign: (@Composable () -> Unit)? = null,
	onClick: () -> Unit,
) {
	val ink = if (isChosen) look.ink else look.inkSoft
	Row(
		Modifier.minimumInteractiveComponentSize()
			.alpha(if (isEnabled) 1f else 0.45f)
			.then(if (isChosen) Modifier.surface(Shapes.round, look.key, look.shadowKey) else Modifier)
			.clip(Shapes.round)
			.selectable(isChosen, enabled = isEnabled, role = Role.Tab, onClick = onClick)
			.heightIn(min = 36.dp)
			.padding(horizontal = 12.dp),
		Arrangement.spacedBy(8.dp),
		Alignment.CenterVertically,
	) {
		sign?.invoke()
		Text(text, color = ink, maxLines = 1, style = if (isChosen) Type.small.medium else Type.small.quiet)
		if (opens) Sign(R.drawable.lucide_chevron_down, size = 14.dp, tint = ink)
	}
}
