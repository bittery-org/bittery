package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Sizes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/** Something belongs here. The first thing falls into the first row. */
@Composable
fun EmptyPlace(
	title: String,
	text: String?,
	modifier: Modifier = Modifier,
	/** In the first tile: a plus, if the main button makes the first one. */
	@DrawableRes sign: Int? = null,
	/** People belong here, so the tiles are round. */
	hasPeople: Boolean = false,
	/** The very first look at Bittery. */
	isWelcome: Boolean = false,
	actions: @Composable ColumnScope.() -> Unit = {},
) {
	Column(modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
		Column(
			Modifier.fillMaxWidth().fades().surface(Shapes.box, look.paper, look.shadowPaper).clearAndSetSemantics {},
		) {
			for ((row, width) in listOf(0.34f, 0.52f, 0.41f).withIndex()) {
				if (row > 0) RowLine()
				Row(
					Modifier.height(Sizes.spacingRow).padding(horizontal = Sizes.spacingInset),
					Arrangement.spacedBy(Sizes.spacingInset),
					Alignment.CenterVertically,
				) {
					val isNew = row == 0 && sign != null
					Box(
						Modifier.size(Sizes.spacingTile)
							.background(if (isNew) look.brand.copy(alpha = 0.16f) else look.ink.copy(alpha = 0.07f), if (hasPeople) Shapes.round else Shapes.mark),
						Alignment.Center,
					) {
						if (isNew) Sign(sign, tint = look.brand)
					}
					Box(Modifier.fillMaxWidth(width).height(4.dp).dots(look.ink.copy(alpha = 0.34f)))
				}
			}
		}
		Words(title, text, isWelcome, actions)
	}
}

/** Nothing to do, and that is good. Or nothing found, which is nobody's fault. */
@Composable
fun QuietPlace(
	@DrawableRes sign: Int,
	modifier: Modifier = Modifier,
	title: String? = null,
	text: String? = null,
	isGood: Boolean = false,
	actions: @Composable ColumnScope.() -> Unit = {},
) {
	Column(modifier.fillMaxWidth().padding(top = 96.dp), horizontalAlignment = Alignment.CenterHorizontally) {
		Box(Modifier.padding(bottom = 16.dp).size(52.dp).surface(Shapes.mark, look.quiet, look.shadowTile), Alignment.Center) {
			Sign(sign, size = 24.dp, tint = if (isGood) look.good else look.inkSoft)
		}
		Words(title, text, false, actions)
	}
}

@Composable
private fun Words(title: String?, text: String?, isWelcome: Boolean, actions: @Composable ColumnScope.() -> Unit) {
	Column(
		Modifier.widthIn(max = 464.dp).fillMaxWidth().padding(horizontal = 8.dp),
		horizontalAlignment = Alignment.CenterHorizontally,
	) {
		if (title != null)
			Text(
				title,
				Modifier.semantics { heading() },
				style = (if (isWelcome) Type.hero else Type.title).copy(textAlign = TextAlign.Center, lineBreak = LineBreak.Heading),
			)
		if (text != null)
			Text(
				text,
				Modifier.padding(top = if (isWelcome) 8.dp else 6.dp),
				color = look.inkSoft,
				style = Type.row.copy(textAlign = TextAlign.Center, lineBreak = LineBreak.Heading),
			)
		Column(Modifier.padding(top = 20.dp), Arrangement.spacedBy(8.dp), content = actions)
	}
}

/** Writing that nobody can read yet. */
private fun Modifier.dots(color: Color) = drawBehind {
	val step = 8.dp.toPx()
	for (dot in 0 until (size.width / step).toInt())
		drawCircle(color, 1.75.dp.toPx(), Offset(dot * step + step / 4, size.height / 2))
}

private fun Modifier.fades() =
	graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen).drawWithContent {
		drawContent()
		drawRect(Brush.verticalGradient(0.15f to Color.Black, 0.97f to Color.Transparent), blendMode = BlendMode.DstIn)
	}
