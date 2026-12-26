package com.bittery.mobile.ui.components

import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import com.bittery.mobile.ui.theme.look

/** What answers to a finger. The same quiet surface everywhere. */
@Composable fun pressed() = ripple(color = look.ink)
