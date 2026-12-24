package com.bittery.mobile.core

import android.content.Context

/** The native crate is not here yet, and a release must not show invented people. */
@Suppress("UNUSED_PARAMETER") fun openCore(context: Context): CoreClient = error("No Runtime in this build")
