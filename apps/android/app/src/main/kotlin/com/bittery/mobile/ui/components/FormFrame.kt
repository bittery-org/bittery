package com.bittery.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look

/** On a tablet a line does not become longer than somebody reads at once. */
private val WIDEST = 640.dp
private val RUNS_OUT = 24.dp

/** A page of its own for something that somebody fills in. Its [button] stays in sight. While it [isStill] nothing in it can be changed. */
@Composable
fun FormFrame(button: (@Composable () -> Unit)?, isStill: Boolean = false, content: @Composable ColumnScope.() -> Unit) =
	Frame(button, isStill) {
		Column(it.verticalScroll(rememberScrollState()).padding(start = 20.dp, end = 20.dp, bottom = 96.dp), Arrangement.spacedBy(10.dp), content = content)
	}

/** The same for a list that can be long. */
@Composable
fun FormList(button: @Composable () -> Unit, content: LazyListScope.() -> Unit) =
	Frame(button, isStill = false) {
		LazyColumn(it, contentPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 96.dp), verticalArrangement = Arrangement.spacedBy(10.dp), content = content)
	}

@Composable
private fun Frame(button: (@Composable () -> Unit)?, isStill: Boolean, content: @Composable (Modifier) -> Unit) {
	Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(look.sheet, look.sheetEnd))).safeDrawingPadding().imePadding()) {
		content(Modifier.align(Alignment.TopCenter).widthIn(max = WIDEST).fillMaxSize().then(if (isStill) Modifier.clearAndSetSemantics {} else Modifier))
		if (isStill) Box(Modifier.matchParentSize().stopsTouch())
		if (button == null) return@Box
		Box(
			Modifier.align(Alignment.BottomCenter)
				.widthIn(max = WIDEST)
				.fillMaxWidth()
				// The form runs out into the ground.
				.background(Brush.verticalGradient(listOf(look.sheetEnd.copy(alpha = 0f), look.sheetEnd), endY = with(LocalDensity.current) { RUNS_OUT.toPx() }))
				.padding(start = 20.dp, top = RUNS_OUT, end = 20.dp, bottom = 16.dp),
		) {
			button()
		}
	}
}

/** Which page this is, and the way back. */
@Composable
fun FormHead(title: String, onBack: () -> Unit) =
	Row(Modifier.fillMaxWidth().heightIn(min = 60.dp), verticalAlignment = Alignment.CenterVertically) {
		SignButton(R.drawable.lucide_chevron_left, stringResource(R.string.ui_back), onBack, Modifier.offset(x = (-15).dp), look.ink)
		Text(title, Modifier.offset(x = (-5).dp).semantics { heading() }, style = Type.lead)
	}

/** Lies above something that rests. A finger and TalkBack find nothing below it. */
fun Modifier.stopsTouch() =
	pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() } } }
