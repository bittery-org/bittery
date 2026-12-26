package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.platform.LocalPictures
import com.bittery.mobile.platform.loaded
import com.bittery.mobile.ui.theme.Ground
import com.bittery.mobile.ui.theme.Look
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/** The face of a Vault, alone in a line. */
@Composable
fun VaultSign(vault: VaultProjection, modifier: Modifier = Modifier, size: Dp = 16.dp) = VaultSign(vault.icon, vault.color, vault.imageUrl, modifier, size)

@Composable
fun VaultSign(icon: String?, color: VaultColor, imageUrl: String?, modifier: Modifier = Modifier, size: Dp = 16.dp) {
	val picture = vaultPicture(imageUrl)
	if (picture == null) Sign(vaultIcon(icon), modifier, size, look.of(color))
	else Image(picture, null, modifier.size(size).clip(Shapes.mark), contentScale = ContentScale.Crop)
}

/** The same on a tile in its colour. */
@Composable
fun VaultTile(icon: String?, color: VaultColor, picture: ImageBitmap?, modifier: Modifier = Modifier, size: Dp = 40.dp) {
	val ink = look.of(color)
	Box(
		modifier.size(size).surface(Shapes.mark, Ground(lerp(look.page, ink, 0.26f), lerp(look.page, ink, 0.18f), null), look.shadowTile).clip(Shapes.mark),
		Alignment.Center,
	) {
		if (picture == null) Sign(vaultIcon(icon), size = size * 0.5f, tint = ink)
		else Image(picture, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
	}
}

/** The picture that somebody chose for a Vault, as soon as it is loaded. */
@Composable
fun vaultPicture(imageUrl: String?): ImageBitmap? {
	val pictures = LocalPictures.current
	return remember(imageUrl) { imageUrl?.let(pictures::of) }.loaded()?.bitmap?.asImageBitmap()
}

fun Look.of(color: VaultColor): Color =
	when (color) {
		VaultColor.Teal -> vaultTeal
		VaultColor.Blue -> vaultBlue
		VaultColor.Green -> vaultGreen
		VaultColor.Ochre -> vaultOchre
		VaultColor.Orange -> vaultOrange
		VaultColor.Red -> vaultRed
		VaultColor.Pink -> vaultPink
		VaultColor.Gray -> vaultGray
	}

/** What is stored for each sign stays as it is. */
val vaultSigns =
	listOf(
		LookSign("person", R.string.sign_person, R.drawable.lucide_user_round),
		LookSign("heart", R.string.sign_heart, R.drawable.lucide_heart),
		LookSign("house", R.string.sign_house, R.drawable.lucide_house),
		LookSign("hammer", R.string.sign_hammer, R.drawable.lucide_hammer),
		LookSign("school", R.string.sign_school, R.drawable.lucide_graduation_cap),
		LookSign("briefcase", R.string.sign_briefcase, R.drawable.lucide_briefcase),
		LookSign("key", R.string.sign_key, R.drawable.lucide_key_round),
		LookSign("shield", R.string.sign_shield, R.drawable.lucide_shield),
		LookSign("folder", R.string.sign_folder, R.drawable.lucide_folder),
		LookSign("car", R.string.sign_car, R.drawable.lucide_car),
		LookSign("piggy_bank", R.string.sign_piggy_bank, R.drawable.lucide_piggy_bank),
		LookSign("plane", R.string.sign_plane, R.drawable.lucide_plane),
		LookSign("music", R.string.sign_music, R.drawable.lucide_music),
		LookSign("games", R.string.sign_games, R.drawable.lucide_gamepad_2),
		LookSign("leaf", R.string.sign_leaf, R.drawable.lucide_leaf),
		LookSign("square_terminal", R.string.sign_terminal, R.drawable.lucide_terminal),
	)

/** The Server gives `lock` to the first Vault, and nobody can choose it. */
@DrawableRes
fun vaultIcon(name: String?): Int = vaultSigns.find { it.value == if (name == "lock") "person" else name }?.sign ?: R.drawable.lucide_folder
