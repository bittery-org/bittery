package com.bittery.mobile.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.look

/** A Lucide sign. It says nothing to TalkBack, because whatever carries it has words of its own. */
@Composable
fun Sign(@DrawableRes sign: Int, modifier: Modifier = Modifier, size: Dp = 18.dp, tint: Color = LocalContentColor.current) {
	Icon(painterResource(sign), contentDescription = null, modifier.size(size), tint)
}

/** The name of the app, drawn once for every size. */
@Composable
fun Wordmark(modifier: Modifier = Modifier) {
	Icon(
		painterResource(R.drawable.wordmark),
		contentDescription = stringResource(R.string.mobile_app_name),
		modifier = modifier.size(width = 78.4.dp, height = 24.dp),
		tint = look.brand,
	)
}
