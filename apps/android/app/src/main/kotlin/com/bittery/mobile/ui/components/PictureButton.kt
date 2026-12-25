package com.bittery.mobile.ui.components

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.layout.offset
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.bittery.mobile.R
import com.bittery.mobile.platform.OwnPicture
import com.bittery.mobile.platform.ownPicture
import kotlinx.coroutines.launch

/** The way to a picture of one's own, or away from it. */
@Composable
fun PictureButton(hasPicture: Boolean, onChoose: (OwnPicture) -> Unit, onRemove: () -> Unit) {
	val scope = rememberCoroutineScope()
	val files = LocalContext.current.contentResolver
	val messages = LocalMessages.current
	val words = LocalResources.current
	val choose = rememberLauncherForActivityResult(PickVisualMedia()) { chosen ->
		if (chosen != null)
			scope.launch { files.ownPicture(chosen)?.let(onChoose) ?: messages.say(Message(words.getString(R.string.picture_wrong_kind), isProblem = true)) }
	}
	Button(
		stringResource(if (hasPicture) R.string.picture_remove else R.string.picture_own),
		{ if (hasPicture) onRemove() else choose.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly)) },
		Modifier.offset(x = (-4).dp),
		ButtonKind.Quiet,
		sign = R.drawable.lucide_image,
	)
}
