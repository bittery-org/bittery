package com.bittery.mobile.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/** Farther than any shadow of a paper reaches, and than its corners are round. */
private val BEYOND = 60.dp

/**
 * One row of a paper that is too long to be drawn at once. Each draws its part of the same sheet, so the
 * corners are only at the ends and nothing shows between two rows.
 */
@Composable
fun PaperRow(isFirst: Boolean, isLast: Boolean, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
	val above = if (isFirst) 0.dp else BEYOND
	val below = if (isLast) 0.dp else BEYOND
	Box(
		modifier.drawWithContent {
			val beyond = BEYOND.toPx()
			clipRect(-beyond, if (isFirst) -beyond else 0f, size.width + beyond, if (isLast) size.height + beyond else size.height) {
				this@drawWithContent.drawContent()
			}
		},
	) {
		Box(
			Modifier.matchParentSize()
				.layout { measurable, constraints ->
					val height = constraints.maxHeight + above.roundToPx() + below.roundToPx()
					val sheet = measurable.measure(Constraints.fixed(constraints.maxWidth, height))
					layout(constraints.maxWidth, constraints.maxHeight) { sheet.place(0, -above.roundToPx()) }
				}
				.surface(Shapes.box, look.paper, look.shadowPaper),
		)
		content()
		if (!isFirst) RowLine()
	}
}
