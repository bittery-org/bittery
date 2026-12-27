package com.bittery.mobile.ui.items

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.CardScheme
import com.bittery.mobile.core.protocol.ItemCategory
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.platform.LocalIconServer
import com.bittery.mobile.platform.LocalPictures
import com.bittery.mobile.platform.loaded
import com.bittery.mobile.ui.components.Tile
import com.bittery.mobile.ui.theme.Sizes

/** The Server of the Account that is open. */
val LocalDesktopServer = staticCompositionLocalOf { false }
val LocalServerUrl = staticCompositionLocalOf { "" }

/** The picture of an Item: the mark of its website, the sign of its kind, or its first letter. */
@Composable
fun ItemTile(item: ListedItem, modifier: Modifier = Modifier, size: Dp = Sizes.spacingTile) {
	val pictures = LocalPictures.current
	val server = LocalIconServer.current
	val picture = remember(item.website, server) { item.website?.let { pictures.ofWebsite(server, it) } }.loaded()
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
