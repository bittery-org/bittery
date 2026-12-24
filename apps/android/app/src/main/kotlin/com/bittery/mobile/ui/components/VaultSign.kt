package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.VaultColor
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.ui.theme.Look
import com.bittery.mobile.ui.theme.look

/** The face of a Vault, alone in a line. */
@Composable
fun VaultSign(vault: VaultProjection, modifier: Modifier = Modifier, size: Dp = 16.dp) {
	Sign(vaultIcon(vault.icon), modifier, size, look.of(vault.color))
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

/** What is stored for each sign stays as it is. The Server gives `lock` to the first Vault. */
@DrawableRes
fun vaultIcon(name: String?): Int =
	when (name) {
		"lock", "person" -> R.drawable.lucide_user_round
		"heart" -> R.drawable.lucide_heart
		"house" -> R.drawable.lucide_house
		"hammer" -> R.drawable.lucide_hammer
		"school" -> R.drawable.lucide_graduation_cap
		"briefcase" -> R.drawable.lucide_briefcase
		"key" -> R.drawable.lucide_key_round
		"shield" -> R.drawable.lucide_shield
		"car" -> R.drawable.lucide_car
		"piggy_bank" -> R.drawable.lucide_piggy_bank
		"plane" -> R.drawable.lucide_plane
		"music" -> R.drawable.lucide_music
		"games" -> R.drawable.lucide_gamepad_2
		"leaf" -> R.drawable.lucide_leaf
		"square_terminal" -> R.drawable.lucide_terminal
		else -> R.drawable.lucide_folder
	}
