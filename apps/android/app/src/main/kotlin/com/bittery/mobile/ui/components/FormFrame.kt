package com.bittery.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.unit.dp
import com.bittery.mobile.ui.theme.look

/** On a tablet a line does not become longer than somebody reads at once. */
private val WIDEST = 640.dp

/** A page of its own for something that somebody fills in. Its [button] stays in sight. */
@Composable
fun FormFrame(button: @Composable () -> Unit, content: @Composable ColumnScope.() -> Unit) {
	Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(look.sheet, look.sheetEnd))).safeDrawingPadding().imePadding()) {
		Column(
			Modifier.align(Alignment.TopCenter).widthIn(max = WIDEST).fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 20.dp, end = 20.dp, bottom = 96.dp),
			Arrangement.spacedBy(10.dp),
			content = content,
		)
		Box(
			Modifier.align(Alignment.BottomCenter)
				.widthIn(max = WIDEST)
				.fillMaxWidth()
				// The form runs out into the ground.
				.background(Brush.verticalGradient(0f to look.sheetEnd.copy(alpha = 0f), 0.35f to look.sheetEnd))
				.padding(start = 20.dp, top = 24.dp, end = 20.dp, bottom = 16.dp),
		) {
			button()
		}
	}
}
