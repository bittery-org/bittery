package com.bittery.mobile.ui.theme

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerBasedShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.draw.innerShadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.toRect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathOperation
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp

object Shapes {
	/** What you press, what floats, and people. */
	val round = CircleShape

	/** What holds something: paper, card, dialog, menu. */
	val box = RoundedCornerShape(Sizes.radiusBox)

	/** What lies in a box: field, menu entry, a row that is pressed. */
	val inner = RoundedCornerShape(Sizes.radiusIn)

	/** The picture of an Item or a Vault, however large. */
	val mark = RoundedCornerShape(percent = Sizes.radiusMarkPercent)
}

/** Fills [shape] and gives it the light and the shadow of [layers]. */
fun Modifier.surface(shape: CornerBasedShape, color: Color, layers: List<Layer> = emptyList()): Modifier =
	surface(shape, Ground(color, color, null), layers)

fun Modifier.surface(shape: CornerBasedShape, ground: Ground, layers: List<Layer> = emptyList()): Modifier {
	val (inner, outer) = layers.partition { it.isInner }
	// CSS names the uppermost layer first.
	val below = outer.asReversed().fold(this) { all, layer ->
		if (layer.blur == 0.dp) all.edge(shape, layer) else all.dropShadow(shape, layer.asShadow())
	}
	val filled = below.drawBehind { drawOutline(shape.createOutline(size, layoutDirection, this), ground.brush(this)) }
	return inner.asReversed().fold(filled) { all, layer ->
		if (layer.blur == 0.dp) all.edge(shape, layer) else all.innerShadow(shape, layer.asShadow())
	}
}

private fun Layer.asShadow() = Shadow(radius = blur, color = color, spread = spread, offset = DpOffset(x, y))

private fun Ground.brush(scope: DrawScope): Brush =
	with(scope) { Brush.verticalGradient(listOf(top, bottom), endY = height?.toPx() ?: size.height) }

/** A layer without blur is a line with a sharp edge, and drawing it as one costs no picture in memory. */
private fun Modifier.edge(shape: CornerBasedShape, layer: Layer) = drawWithCache {
	val own =
		when (val outline = shape.createOutline(size, layoutDirection, this)) {
			is Outline.Rounded -> outline.roundRect
			else -> RoundRect(size.toRect())
		}
	val spread = if (layer.isInner) -layer.spread.toPx() else layer.spread.toPx()
	val moved = own.grown(spread, Offset(layer.x.toPx(), layer.y.toPx()))
	val (whole, hole) = if (layer.isInner) own to moved else moved to own
	val line =
		Path.combine(
			PathOperation.Difference,
			Path().apply { addRoundRect(whole) },
			Path().apply { addRoundRect(hole) },
		)
	if (layer.isInner)
		onDrawWithContent {
			drawContent()
			drawPath(line, layer.color)
		}
	else onDrawBehind { drawPath(line, layer.color) }
}

private fun RoundRect.grown(by: Float, move: Offset): RoundRect {
	fun CornerRadius.grown() = CornerRadius((x + by).coerceAtLeast(0f), (y + by).coerceAtLeast(0f))
	return RoundRect(
		left - by + move.x,
		top - by + move.y,
		right + by + move.x,
		bottom + by + move.y,
		topLeftCornerRadius.grown(),
		topRightCornerRadius.grown(),
		bottomRightCornerRadius.grown(),
		bottomLeftCornerRadius.grown(),
	)
}

/** The table that everything lies on, with one light above it. */
fun Modifier.appGround(look: Look) = drawBehind {
	drawRect(look.page)
	drawLight(look.glow, 960.dp, 352.dp, (-128).dp)
}

/** The same table before the app, with a lamp where the person sits. */
fun Modifier.outsideGround(look: Look) = drawBehind {
	drawRect(look.page)
	drawLight(look.glow, 992.dp, 544.dp, 0.dp)
	drawLight(look.lamp, 608.dp, 320.dp, 240.dp)
}

private fun DrawScope.drawLight(color: Color, width: Dp, height: Dp, top: Dp) {
	val center = Offset(size.width / 2, top.toPx())
	val light = Brush.radialGradient(listOf(color, color.copy(alpha = 0f)), center, width.toPx())
	scale(1f, height / width, center) { drawCircle(light, width.toPx(), center) }
}
