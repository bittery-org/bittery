package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/**
 * A question during which two people speak to each other. No answer is violet, because whoever hurries must
 * not pass by accident.
 */
@Composable
fun Conversation(
	people: Pair<String, String>,
	title: String,
	text: String,
	onLeave: () -> Unit,
	/** What the two are talking about. */
	@DrawableRes sign: Int = R.drawable.lucide_message_circle,
	/** They have found out that something is not right. */
	isWrong: Boolean = false,
	isBusy: Boolean = false,
	content: @Composable ColumnScope.() -> Unit,
) {
	BottomSheet(onLeave, isBusy) {
		Row(Modifier.padding(bottom = 18.dp).clearAndSetSemantics {}, verticalAlignment = Alignment.CenterVertically) {
			Avatar(people.first, size = 44.dp, style = Type.row)
			Dots()
			val ground = if (isWrong) look.dangerInk.copy(alpha = 0.12f) else look.quiet
			Box(Modifier.size(36.dp).surface(Shapes.round, ground), Alignment.Center) {
				Sign(if (isWrong) R.drawable.lucide_x else sign, tint = if (isWrong) look.dangerInk else look.inkSoft)
			}
			Dots()
			Avatar(people.second, size = 44.dp, style = Type.row)
		}
		Text(title, Modifier.semantics { heading() }, style = Type.big)
		Text(text, Modifier.padding(top = 6.dp, bottom = 18.dp), look.inkSoft)
		Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), content = content)
	}
}

@Composable
private fun Dots() {
	val color = look.lineStrong
	Box(
		Modifier.padding(horizontal = 4.dp).width(20.dp).height(2.dp).drawBehind {
			for (dot in 0 until 5) drawCircle(color, size.height / 2, Offset(size.width / 5 * (dot + 0.5f), size.height / 2))
		},
	)
}
