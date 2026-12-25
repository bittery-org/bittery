package com.bittery.mobile.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface

/** A link that somebody sends to another person, with the one button for that. */
@Composable
fun LinkToCopy(url: String, isCopied: Boolean, label: String? = null, onCopy: () -> Unit) {
	Column(Modifier.fillMaxWidth().surface(Shapes.inner, look.well, look.shadowWell).padding(16.dp)) {
		if (label != null) Text(label, Modifier.padding(bottom = 4.dp), look.inkQuiet, style = Type.tiny)
		Text(url, Modifier.padding(bottom = 14.dp), style = Type.secret.copy(fontSize = Type.small.fontSize))
		CopyButton(stringResource(R.string.share_copy), isCopied, onCopy)
	}
}

@Composable
fun CopyButton(text: String, isCopied: Boolean, onClick: () -> Unit) =
	Button(
		if (isCopied) stringResource(R.string.share_is_copied) else text,
		onClick,
		kind = ButtonKind.Main,
		size = ButtonSize.Wide,
		sign = if (isCopied) R.drawable.lucide_check else R.drawable.lucide_copy,
	)
