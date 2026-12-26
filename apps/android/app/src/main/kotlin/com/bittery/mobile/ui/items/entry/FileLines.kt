package com.bittery.mobile.ui.items.entry

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.platform.fileSize
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.NameAbove
import com.bittery.mobile.ui.components.Question
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.components.SignButton
import com.bittery.mobile.ui.list
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look

/** The files of an Item. What somebody does with them happens when the form is saved. */
@Composable
fun FileLines(form: EntryForm) {
	if (form.files.isEmpty()) return
	NameAbove(stringResource(if (form.files.size == 1) R.string.item_value_file else R.string.item_value_files)) {
		Column { for (file in form.files) FileLine(form, file) }
	}
}

@Composable
private fun FileLine(form: EntryForm, file: AttachedFile) {
	var isNaming by remember { mutableStateOf(false) }
	val name = file.name.text.toString()
	val isRemoved = file in form.removed
	if (isNaming && !isRemoved) return FileName(file) { isNaming = false }
	Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
		Column(Modifier.weight(1f)) {
			Text(name, color = if (isRemoved) look.inkQuiet else look.ink, style = if (isRemoved) Type.row.copy(textDecoration = TextDecoration.LineThrough) else Type.row)
			Text(
				if (isRemoved) stringResource(R.string.form_goes_when_saved) else fileSize(file.size, LocalResources.current.configuration.locales[0]),
				color = look.inkQuiet,
				style = Type.small,
			)
		}
		if (isRemoved) Button(stringResource(R.string.form_bring_back), { form.bringBack(file) })
		else {
			SignButton(R.drawable.lucide_pencil, stringResource(R.string.form_file_rename, name), { isNaming = true }, tint = look.inkQuiet)
			SignButton(R.drawable.lucide_circle_minus, stringResource(R.string.form_remove, name), { form.remove(file) }, tint = look.inkQuiet)
		}
	}
}

@Composable
private fun FileName(file: AttachedFile, onDone: () -> Unit) {
	val focus = remember { FocusRequester() }
	var hadFocus by remember { mutableStateOf(false) }
	LaunchedEffect(Unit) { focus.requestFocus() }
	Field(
		file.name,
		stringResource(R.string.form_file_name),
		Modifier.focusRequester(focus).onFocusChanged {
			if (hadFocus && !it.hasFocus) onDone()
			hadFocus = it.hasFocus
		},
		onDone = { onDone() },
	)
}

/** Bittery locked before these had arrived, or before somebody had saved them. */
@Composable
fun FilesMissing(names: List<String>, onChoose: () -> Unit) =
	Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(10.dp)) {
		Text(if (names.size == 1) stringResource(R.string.form_file_missing, names.single()) else stringResource(R.string.form_files_missing, LocalResources.current.list(names)), color = look.inkSoft)
		Button(stringResource(R.string.form_files_again), onChoose, sign = R.drawable.lucide_paperclip)
	}

/** In place of the form, once the Item is saved and a file of it is not. */
@Composable
fun FilesLeftPage(left: FilesLeft, onSend: () -> Unit, onGoWithout: () -> Unit) {
	var isLeaving by remember { mutableStateOf(false) }
	BackHandler { isLeaving = !left.isSending }
	Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(look.sheet, look.sheetEnd))).safeDrawingPadding().padding(20.dp)) {
		Column(Modifier.padding(top = 36.dp).semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(12.dp)) {
			val title = left.item.title
			Text(
				if (left.files.size == 1) stringResource(R.string.files_left_title, title) else stringResource(R.string.files_left_title_many, title, left.files.size),
				Modifier.semantics { heading() },
				style = Type.title,
			)
			Text(left.problem.from(LocalResources.current), color = look.inkSoft)
			for (file in left.files)
				Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
					Sign(R.drawable.lucide_paperclip, tint = look.inkQuiet)
					Text(file.name.text.toString())
				}
		}
		Column(Modifier.align(Alignment.BottomCenter), Arrangement.spacedBy(8.dp)) {
			Button(
				stringResource(R.string.files_left_again),
				onSend,
				kind = ButtonKind.Main,
				size = ButtonSize.Wide,
				busy = if (left.isSending) stringResource(R.string.files_left_sending) else null,
			)
			Button(stringResource(R.string.files_left_without), onGoWithout, size = ButtonSize.Wide, isEnabled = !left.isSending)
		}
	}
	if (isLeaving)
		Question(
			stringResource(R.string.files_left_leave_title),
			stringResource(R.string.files_left_without),
			onConfirm = onGoWithout,
			onLeave = { isLeaving = false },
			cancel = stringResource(R.string.form_stay),
			text = stringResource(R.string.files_left_leave_text),
		)
}
