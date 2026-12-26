package com.bittery.mobile.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalBottomSheetProperties
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.FIRST_MOMENT_MS
import com.bittery.mobile.keepPrivate
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface
import kotlinx.coroutines.delay

/** The first moment of a question that could come up under a finger. */
@Composable
private fun isFirstMoment(): Boolean {
	val isOver by produceState(false) {
		delay(FIRST_MOMENT_MS)
		value = true
	}
	return !isOver
}

/**
 * A sheet that comes from below and follows the finger, with a little ground around it. While [isBusy] it
 * cannot be left.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BottomSheet(onLeave: () -> Unit, isBusy: Boolean = false, isCautious: Boolean = false, content: @Composable ColumnScope.() -> Unit) {
	ModalBottomSheet(
		onLeave,
		sheetState = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded)),
		sheetGesturesEnabled = !isBusy,
		properties = ModalBottomSheetProperties(shouldDismissOnBackPress = !isBusy, shouldDismissOnClickOutside = !isBusy),
		shape = RectangleShape,
		containerColor = Color.Transparent,
		scrimColor = look.veil,
		dragHandle = null,
	) {
		val view = LocalView.current
		SideEffect { view.rootView.keepPrivate() }
		Column(Modifier.navigationBarsPadding().padding(8.dp)) {
			// The page below cannot be seen now, and so neither can what is said there.
			MessageLine(LocalMessages.current, Modifier.padding(bottom = 8.dp))
			Column(
				Modifier.fillMaxWidth()
					.then(if (isCautious && isFirstMoment()) Modifier.stopsTouch() else Modifier)
					.surface(Shapes.box, look.lift, look.shadowRaise)
					.verticalScroll(rememberScrollState())
					.padding(start = 20.dp, top = 20.dp, end = 20.dp, bottom = 16.dp),
				content = content,
			)
		}
	}
}

/** Asks before something happens that nobody can take back. [confirm] says what it does, never "OK". */
@Composable
fun Question(
	title: String,
	confirm: String,
	onConfirm: () -> Unit,
	onLeave: () -> Unit,
	/** Without one there is nothing to decide, only something to know. */
	cancel: String? = null,
	text: String? = null,
	isDangerous: Boolean = false,
	/** What is going on. The question cannot be left meanwhile. */
	busy: String? = null,
	/** It decides about a secret, and somebody else can make it come up at any time. */
	isCautious: Boolean = false,
	content: (@Composable ColumnScope.() -> Unit)? = null,
) {
	BottomSheet(onLeave, isBusy = busy != null, isCautious) {
		Text(title, Modifier.semantics { heading() }, style = Type.lead)
		if (text != null) Text(text, Modifier.padding(top = 6.dp), color = look.inkSoft)
		if (content != null) Column(Modifier.padding(top = 14.dp), content = content)
		Row(Modifier.padding(top = 20.dp), Arrangement.spacedBy(8.dp)) {
			if (cancel != null) Button(cancel, onLeave, Modifier.widthIn(min = 124.dp).width(IntrinsicSize.Max), size = ButtonSize.Wide, isEnabled = busy == null)
			Button(
				confirm,
				onConfirm,
				Modifier.weight(1f),
				if (isDangerous) ButtonKind.Danger else ButtonKind.Main,
				ButtonSize.Wide,
				busy = busy,
			)
		}
	}
}
