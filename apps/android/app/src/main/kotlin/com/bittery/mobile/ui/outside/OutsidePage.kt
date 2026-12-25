package com.bittery.mobile.ui.outside

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Spinner
import com.bittery.mobile.ui.components.StepMarks
import com.bittery.mobile.ui.components.Wordmark
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.outsideGround
import kotlinx.coroutines.delay

/** Every page before the app: a headline, one question, one button, and no box around them. */
@Composable
fun OutsidePage(
	/** Which Server this is about, if somebody knows it already. */
	serverUrl: String? = null,
	/** Lies below everything, like the list that sleeps. */
	behind: @Composable () -> Unit = {},
	/** The sheet of paper that a key stands on, above the question. */
	sheet: (@Composable () -> Unit)? = null,
	content: @Composable ColumnScope.() -> Unit,
) {
	BoxWithConstraints(Modifier.fillMaxSize().outsideGround(look)) {
		behind()
		// With large text the page is longer than the screen, and then its foot goes down with it.
		Column(
			Modifier.verticalScroll(rememberScrollState())
				.fillMaxWidth()
				.heightIn(min = maxHeight)
				.safeDrawingPadding(),
			Arrangement.SpaceBetween,
			Alignment.CenterHorizontally,
		) {
			Column(horizontalAlignment = Alignment.CenterHorizontally) {
				Box(Modifier.height(60.dp), Alignment.Center) { Wordmark() }
				sheet?.invoke()
				Column(
					Modifier.widthIn(max = 472.dp).fillMaxWidth().padding(start = 36.dp, top = if (sheet == null) 24.dp else 20.dp, end = 36.dp, bottom = 24.dp),
					content = content,
				)
			}
			if (serverUrl != null)
				Text(
					// One without encryption says so.
					if (serverUrl.startsWith("http://")) "http://" + nameOfServer(serverUrl) else nameOfServer(serverUrl),
					Modifier.padding(horizontal = 36.dp, vertical = 20.dp),
					color = look.inkQuiet,
					textAlign = TextAlign.Center,
					style = Type.tiny,
				)
		}
	}
}

@Composable
fun PageHead(title: String, text: String? = null, step: Pair<Int, Int>? = null) {
	Column(Modifier.padding(bottom = 28.dp)) {
		if (step != null) StepMarks(step.first, step.second, Modifier.padding(bottom = 20.dp))
		Text(
			title,
			Modifier.semantics { heading() },
			style = Type.hero.copy(lineBreak = LineBreak.Heading),
		)
		if (text != null)
			Text(
				text,
				Modifier.padding(top = 10.dp),
				color = look.inkSoft,
				style = Type.row.copy(lineHeight = 24.sp, lineBreak = LineBreak.Paragraph),
			)
	}
}

@Composable
fun MainButton(@StringRes text: Int, onClick: () -> Unit, isWorking: Boolean, @StringRes busy: Int, isEnabled: Boolean = true) =
	Button(
		stringResource(text),
		onClick,
		Modifier.padding(top = 12.dp),
		ButtonKind.Main,
		ButtonSize.Wide,
		isEnabled = isEnabled,
		busy = if (isWorking) stringResource(busy) else null,
	)

/** Below the main button: at most two ways to go on, one at each end. */
@Composable
fun QuietLinks(
	modifier: Modifier = Modifier,
	horizontalArrangement: Arrangement.Horizontal = Arrangement.SpaceBetween,
	content: @Composable () -> Unit,
) {
	FlowRow(modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement) { content() }
}

/** Something that concerns the whole app, in the place of the question. */
@Composable
fun MessagePage(
	@DrawableRes sign: Int,
	@StringRes title: Int,
	@StringRes text: Int,
	content: @Composable ColumnScope.() -> Unit = {},
) {
	OutsidePage {
		Avatar("", Modifier.padding(bottom = 16.dp), size = 44.dp, sign = sign)
		PageHead(stringResource(title), stringResource(text))
		content()
	}
}

/** The table while nobody knows yet what belongs on it. The ring only comes if it takes a while. */
@Composable
fun WaitingPage() {
	var takesLong by remember { mutableStateOf(false) }
	LaunchedEffect(Unit) {
		delay(600)
		takesLong = true
	}
	val said = stringResource(R.string.outside_waiting)
	OutsidePage {
		if (takesLong)
			Spinner(
				Modifier.align(Alignment.CenterHorizontally).padding(top = 180.dp).semantics { contentDescription = said },
				20.dp,
			)
	}
}
