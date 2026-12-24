package com.bittery.mobile.ui.items

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.CardScheme
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.platform.LocalPictures
import com.bittery.mobile.platform.Picture
import com.bittery.mobile.ui.components.Tile
import com.bittery.mobile.ui.theme.Sizes
import kotlinx.coroutines.ExperimentalCoroutinesApi

/** The Server of the Account that is open. The pictures of websites come from there. */
val LocalServerUrl = staticCompositionLocalOf { "" }

/** The picture of an Item: the mark of its website, the sign of its kind, or its first letter. */
@OptIn(ExperimentalCoroutinesApi::class)
@Composable
fun ItemTile(item: ListedItem, modifier: Modifier = Modifier, size: Dp = Sizes.spacingTile) {
	val pictures = LocalPictures.current
	val serverUrl = LocalServerUrl.current
	val loading = remember(item.website, serverUrl) { item.website?.let { pictures.ofWebsite(serverUrl, it) } }
	// What is known already is there at once, so that a row that comes back does not blink.
	var picture by remember(loading) { mutableStateOf<Picture?>(loading?.takeIf { it.isCompleted && !it.isCancelled }?.getCompleted()) }
	LaunchedEffect(loading) { picture = loading?.await() }
	Tile(
		item.title,
		modifier,
		size,
		picture,
		sign =
			when (item.category) {
				ItemCategory.Login -> null
				ItemCategory.SecureNote -> R.drawable.lucide_file_text
				ItemCategory.CreditCard -> R.drawable.lucide_credit_card
				ItemCategory.Identity -> R.drawable.lucide_id_card
				ItemCategory.Authenticator -> R.drawable.lucide_smartphone
			},
		drawn =
			when (item.card) {
				CardScheme.Visa -> R.drawable.card_visa
				CardScheme.Mastercard -> R.drawable.card_mastercard
				null -> null
			},
	)
}
