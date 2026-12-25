package com.bittery.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look

/** On a tablet a line does not become longer than somebody reads at once. */
private val WIDEST = 640.dp
private val RUNS_OUT = 24.dp

/** A page of its own for something that somebody fills in. Its [button] stays in sight. */
@Composable
fun FormFrame(button: (@Composable () -> Unit)?, content: @Composable ColumnScope.() -> Unit) {
	Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(look.sheet, look.sheetEnd))).safeDrawingPadding().imePadding()) {
		Column(
			Modifier.align(Alignment.TopCenter).widthIn(max = WIDEST).fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 20.dp, end = 20.dp, bottom = 96.dp),
			Arrangement.spacedBy(10.dp),
			content = content,
		)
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
