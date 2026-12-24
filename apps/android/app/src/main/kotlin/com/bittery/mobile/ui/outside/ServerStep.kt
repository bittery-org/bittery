package com.bittery.mobile.ui.outside

import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Field

/** The first question of an app that did not come from a Server: where is it? */
@Composable
fun ServerStep() {
	val address = rememberTextFieldState()
	OutsidePage {
		PageHead(stringResource(R.string.server_step_title), stringResource(R.string.server_step_text), step = 1 to 4)
		Field(
			address,
			stringResource(R.string.server_step_address),
			placeholder = stringResource(R.string.server_step_placeholder),
			keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
		)
		Button(
			stringResource(R.string.outside_continue),
			onClick = {},
			Modifier.padding(top = 12.dp),
			ButtonKind.Main,
			ButtonSize.Wide,
		)
	}
}
