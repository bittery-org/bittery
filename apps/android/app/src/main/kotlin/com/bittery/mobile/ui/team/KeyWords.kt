package com.bittery.mobile.ui.team

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.intl.LocaleList
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.problem
import com.bittery.mobile.core.protocol.RuntimeErrorCode
import com.bittery.mobile.core.protocol.RuntimeOutcome
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.RuntimeResponse
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonKind
import com.bittery.mobile.ui.components.Problem
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.medium
import com.bittery.mobile.ui.theme.strong
import com.bittery.mobile.ui.theme.surface
import com.bittery.mobile.ui.vaults.firstNameOf

/**
 * Eight words that stand for one key, or without a person for the own one. Whoever wants to be sure compares
 * them with the other person. Bittery only shows them.
 */
@Composable
fun KeyWords(core: CoreClient, accountId: String, userId: String?, isSmall: Boolean = false) {
	val outcome by produceState<RuntimeOutcome?>(null, userId) { value = core.request(RuntimeRequest.ReadKeyWords(accountId = accountId, userId = userId)) }
	val code = outcome?.problem
	if (code != null) return Problem(stringResource(if (code == RuntimeErrorCode.ConnectionRequired || code == RuntimeErrorCode.RetryableTransport) R.string.key_words_offline else code.text))
	val words = ((outcome as? RuntimeOutcome.Succeeded)?.value as? RuntimeResponse.KeyWordsRead)?.words
	// The other person may use Bittery in the other language, and both have to see the same words.
	val own = LocalResources.current.configuration.locales[0].language
	var isGerman by remember { mutableStateOf(own == "de") }
	val shown = (if (isGerman) words?.de else words?.en) ?: List(8) { "" }
	val writing = (if (isSmall) Type.small.medium else Type.lead.strong).copy(localeList = LocaleList(if (isGerman) "de" else "en"))
	Column {
		Row(
			Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(horizontal = 16.dp, vertical = if (isSmall) 12.dp else 18.dp),
			Arrangement.spacedBy(16.dp),
		) {
			for (half in shown.withIndex().chunked(4))
				Column(Modifier.weight(1f), Arrangement.spacedBy(if (isSmall) 6.dp else 12.dp)) {
					for ((index, word) in half)
						Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
							Text("${index + 1}", Modifier.width(12.dp).clearAndSetSemantics {}, look.inkQuiet, style = Type.tiny)
							Text(word, style = writing)
						}
				}
		}
		Button(stringResource(if (isGerman) R.string.key_words_in_english else R.string.key_words_in_german), { isGerman = !isGerman }, Modifier.offset(x = (-12).dp), ButtonKind.Quiet)
	}
}

/** The words of somebody else, small, with what to do if they are not the ones that this person sees. */
@Composable
fun PersonWords(core: CoreClient, accountId: String, person: TeamPageMember) {
	KeyWords(core, accountId, person.userId, isSmall = true)
	Text(stringResource(R.string.key_words_differ, firstNameOf(person.name)), color = look.inkQuiet, style = Type.small)
}
