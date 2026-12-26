package com.bittery.mobile.ui.account

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.FormHead
import com.bittery.mobile.ui.theme.look

/** A page of the settings with one thing to do. */
@Composable
fun SettingPage(
	title: String,
	onBack: () -> Unit,
	action: String,
	onAction: () -> Unit,
	/** What is going on. */
	busy: String? = null,
	kind: ButtonKind = ButtonKind.Main,
	isEnabled: Boolean = true,
	content: @Composable ColumnScope.() -> Unit,
) =
	FormFrame(button = { Button(action, onAction, kind = kind, size = ButtonSize.Wide, isEnabled = isEnabled, busy = busy) }) {
		FormHead(title, onBack)
		content()
	}

/** One or two sentences. What matters most stands in front. */
@Composable
fun SettingText(text: String, lead: String? = null) =
	Text(
		buildAnnotatedString {
			if (lead != null) withStyle(SpanStyle(look.ink)) { append("$lead ") }
			append(text)
		},
		Modifier.padding(bottom = 4.dp),
		look.inkSoft,
	)

/** Always hidden, because it opens everything. */
@Composable
fun MasterPasswordField(state: TextFieldState, error: String?, modifier: Modifier = Modifier, label: String = stringResource(R.string.master_password), hint: String? = null, onDone: (() -> Unit)? = null) =
	Field(
		state,
		label,
		modifier,
		hint = hint,
		error = error,
		isSecret = true,
		keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = if (onDone == null) ImeAction.Next else ImeAction.Go),
		onDone = onDone?.let { { _ -> it() } },
	)
