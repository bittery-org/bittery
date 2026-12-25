package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Layer
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.surface

/** Stands there only while there is something to do. */
@Composable
fun Notice(
	@DrawableRes sign: Int,
	title: String,
	text: String? = null,
	modifier: Modifier = Modifier,
	/** For what somebody may want out of sight. It stays where it belongs. */
	onHide: (() -> Unit)? = null,
	content: (@Composable ColumnScope.() -> Unit)? = null,
	action: (@Composable () -> Unit)? = null,
) {
	Column(
		modifier.fillMaxWidth()
			.surface(Shapes.box, look.key, look.shadowKey)
			.padding(start = 16.dp, top = 14.dp, end = 14.dp, bottom = 14.dp)
			.semantics { liveRegion = LiveRegionMode.Polite },
		Arrangement.spacedBy(14.dp),
	) {
		Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = if (content == null) Alignment.CenterVertically else Alignment.Top) {
			Sign(sign, if (content == null) Modifier else Modifier.padding(top = 3.dp), tint = look.inkSoft)
			Column(Modifier.weight(1f)) {
				Text(title, style = Type.row.medium)
				if (text != null) Text(text, color = look.inkSoft, style = Type.small)
				content?.invoke(this)
			}
			if (onHide != null) SignButton(R.drawable.lucide_x, stringResource(R.string.ui_hide_notice), onHide, Modifier.offset(x = 10.dp, y = (-10).dp))
		}
		action?.invoke()
	}
}

/** Something here does not work, and somebody has to know what to do about it. */
@Composable
fun Trouble(@DrawableRes sign: Int, title: String, text: String, modifier: Modifier = Modifier, action: @Composable () -> Unit = {}) {
	val edge = Layer(true, 0.dp, 0.dp, 0.dp, 1.dp, look.dangerInk.copy(alpha = 0.32f))
	Column(
		modifier.fillMaxWidth().surface(Shapes.box, look.dangerInk.copy(alpha = 0.06f), listOf(edge)).padding(20.dp),
		Arrangement.spacedBy(16.dp),
	) {
		Box(Modifier.size(44.dp).surface(Shapes.mark, look.dangerInk.copy(alpha = 0.14f)), Alignment.Center) { Sign(sign, size = 20.dp, tint = look.dangerInk) }
		Column {
			Text(title, Modifier.semantics { heading() }, style = Type.lead)
			Text(text, Modifier.padding(top = 2.dp), look.inkSoft)
		}
		action()
	}
}
