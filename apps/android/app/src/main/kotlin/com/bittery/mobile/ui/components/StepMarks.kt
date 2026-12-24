package com.bittery.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.look

/** How far somebody is: one mark for each step. */
@Composable
fun StepMarks(done: Int, of: Int, modifier: Modifier = Modifier) {
	val said = stringResource(R.string.outside_step, done, of)
	Row(modifier.clearAndSetSemantics { contentDescription = said }, Arrangement.spacedBy(5.dp)) {
		repeat(of) { step ->
			Spacer(
				Modifier.size(22.dp, 3.dp).background(if (step < done) look.brand else look.lineStrong, Shapes.round),
			)
		}
	}
}
