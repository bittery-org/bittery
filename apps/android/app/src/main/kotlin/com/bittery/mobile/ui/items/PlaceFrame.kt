package com.bittery.mobile.ui.items

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.ui.components.Avatar
import com.bittery.mobile.ui.components.Placeholder
import com.bittery.mobile.ui.components.Sign
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/** The search and the person stand above every place. */
@Composable
fun PlaceFrame(account: AccountStatus, content: @Composable () -> Unit) {
	Column(
		Modifier.fillMaxSize()
			.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)),
	) {
		Row(
			Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(horizontal = 16.dp),
			Arrangement.spacedBy(12.dp),
			Alignment.CenterVertically,
		) {
			SearchField(Modifier.weight(1f))
			Person(account)
		}
		content()
	}
}

@Composable
private fun SearchField(modifier: Modifier = Modifier) {
	val query = rememberTextFieldState()
	val ask = stringResource(R.string.search_ask)
	BasicTextField(
		query,
		modifier.surface(Shapes.round, look.lift, look.shadowFloat).semantics { contentDescription = ask },
		textStyle = Type.row.copy(color = look.ink),
		lineLimits = TextFieldLineLimits.SingleLine,
		cursorBrush = SolidColor(look.brand),
		decorator = { inner ->
			Row(
				Modifier.heightIn(min = 44.dp).padding(horizontal = 12.dp),
				Arrangement.spacedBy(10.dp),
				Alignment.CenterVertically,
			) {
				Sign(R.drawable.lucide_search, tint = look.inkQuiet)
				Box {
					if (query.text.isEmpty()) Placeholder(ask)
					inner()
				}
			}
		},
	)
}

@Composable
private fun Person(account: AccountStatus) {
	val name = account.displayIdentity?.let { it.name.ifEmpty { it.email } }.orEmpty()
	val label = stringResource(R.string.nav_account, name)
	Avatar(
		name,
		Modifier.clip(Shapes.round).clickable(role = Role.Button) {}.semantics { contentDescription = label },
		size = 44.dp,
		style = Type.small.copy(fontWeight = Type.mark.fontWeight),
		ground = look.lift,
		layers = look.shadowFloat,
	)
}
