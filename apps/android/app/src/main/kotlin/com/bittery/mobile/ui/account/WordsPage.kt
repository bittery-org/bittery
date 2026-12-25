package com.bittery.mobile.ui.account

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.FormFrame
import com.bittery.mobile.ui.components.FormHead
import com.bittery.mobile.ui.team.KeyWords

/** The own eight words. Whoever gives this person a Vault can look at the same ones. */
@Composable
fun WordsPage(core: CoreClient, accountId: String, onBack: () -> Unit) =
	FormFrame(button = { Button(stringResource(R.string.done), onBack, size = ButtonSize.Wide) }) {
		FormHead(stringResource(R.string.own_words), onBack)
		SettingText(stringResource(R.string.own_words_what))
		KeyWords(core, accountId, userId = null)
		SettingText(stringResource(R.string.own_words_no_password))
	}
