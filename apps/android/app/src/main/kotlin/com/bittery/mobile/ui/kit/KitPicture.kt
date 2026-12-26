package com.bittery.mobile.ui.kit

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Secret
import com.bittery.mobile.ui.theme.BitteryTheme
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface

/**
 * The top of the sheet as it lies in the drawer, with the key that somebody has to type. It is paper, so it
 * is white in the dark too, and as a picture it does not grow with the text of the phone.
 */
@Composable
fun KitPicture(
	/** The start of the key, if the Server knows it: whoever has two kits sees which one it is. */
	begins: String?,
	modifier: Modifier = Modifier,
	asked: PrintedKey = PrintedKey.Secret,
) {
	val density = LocalDensity.current
	BitteryTheme(isDark = false) {
		CompositionLocalProvider(LocalDensity provides Density(density.density, fontScale = 1f)) {
			Box(modifier.requiredWidth(412.dp).height(if (asked == PrintedKey.Recovery) 208.dp else 184.dp).runsOut().clearAndSetSemantics {}, Alignment.TopCenter) {
				Column(
					Modifier.wrapContentHeight(Alignment.Top, unbounded = true)
						.padding(top = 12.dp)
						.requiredWidth(304.dp)
						.rotate(-2f)
						.surface(Shapes.inner, look.leaf, look.shadowLeaf)
						.padding(start = 12.dp, top = 24.dp, end = 12.dp, bottom = 34.dp),
				) {
					Row(Modifier.padding(start = 10.dp, bottom = 12.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
						Icon(painterResource(R.drawable.logo_sign), null, Modifier.size(width = 18.6.dp, height = 24.dp), look.brand)
						Text(stringResource(R.string.kit), style = Type.lead.copy(fontSize = 18.sp))
					}
					Key(R.string.kit_secret_key, begins?.let { "$it-••••••-…" } ?: "A3-••••••-••••••-…", R.string.kit_secret_key_use, isAsked = asked == PrintedKey.Secret)
					Key(R.string.kit_recovery_key, "R1-••••••-••••••-…", R.string.kit_recovery_key_use, isAsked = asked == PrintedKey.Recovery)
				}
			}
		}
	}
}

/** Nothing below 72 % of it is needed, so it fades into the page. */
private fun Modifier.runsOut() =
	graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen).drawWithContent {
		drawContent()
		drawRect(Brush.verticalGradient(0.72f to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn)
	}

@Composable
private fun Key(@StringRes name: Int, key: String, @StringRes use: Int, isAsked: Boolean) {
	val frame = if (isAsked) Modifier.surface(Shapes.inner, look.brand.copy(alpha = 0.13f), look.shadowRing) else Modifier.alpha(0.4f)
	Column(frame.fillMaxWidth().padding(10.dp)) {
		Text(stringResource(name), style = Type.tiny.copy(fontSize = 12.sp, fontWeight = FontWeight.SemiBold))
		Text(key, Modifier.padding(vertical = 3.dp), style = Type.secret.medium.copy(fontSize = 13.sp, lineHeight = 20.sp))
		Text(stringResource(use), color = look.inkSoft, style = Type.tiny.copy(fontSize = 11.sp))
	}
}
