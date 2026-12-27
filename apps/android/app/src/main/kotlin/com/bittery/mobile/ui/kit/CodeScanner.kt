package com.bittery.mobile.ui.kit

import android.Manifest
import android.content.pm.PackageManager.PERMISSION_GRANTED
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.annotation.StringRes
import androidx.camera.compose.CameraXViewfinder
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.SurfaceRequest
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.lifecycle.awaitInstance
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.bittery.mobile.R
import com.bittery.mobile.platform.openAppSettings
import com.bittery.mobile.ui.components.BottomSheet
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.ButtonSize
import com.bittery.mobile.ui.components.Spinner
import com.bittery.mobile.ui.theme.Shapes
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.theme.surface
import java.util.concurrent.Executors
import kotlinx.coroutines.channels.Channel

private enum class Camera { Asking, On, Refused, Missing }

/** What somebody holds in front of the camera, and what the sheet says about it. */
enum class Scanned(@StringRes val title: Int, @StringRes val text: Int, @StringRes val other: Int, @StringRes val refused: Int, @StringRes val missing: Int) {
	Server(R.string.kit_scan, R.string.server_scan_text, R.string.server_scan_other, R.string.server_scan_refused, R.string.server_scan_missing),
	Kit(R.string.kit_scan, R.string.kit_scan_text, R.string.kit_scan_other, R.string.mobile_scan_refused_text, R.string.kit_scan_missing_text),
	CodeKey(
		R.string.mobile_scan_key,
		R.string.mobile_scan_key_text,
		R.string.mobile_scan_key_other,
		R.string.mobile_scan_key_refused,
		R.string.mobile_scan_key_missing,
	),
}

/**
 * Looks for a code with the camera. Nothing of the picture is kept or sent. The camera is on
 * only while this sheet is open and somebody looks at the app.
 */
@Composable
fun CodeScanner(
	what: Scanned,
	/** Answers whether this was what somebody looks for. If not, the camera goes on. */
	onRead: suspend (String) -> Boolean,
	onLeave: () -> Unit,
) {
	val context = LocalContext.current
	val isAllowed = context.checkSelfPermission(Manifest.permission.CAMERA) == PERMISSION_GRANTED
	var camera by remember { mutableStateOf(if (isAllowed) Camera.On else Camera.Asking) }
	var isOther by remember { mutableStateOf(false) }
	val ask = rememberLauncherForActivityResult(RequestPermission()) { camera = if (it) Camera.On else Camera.Refused }
	LaunchedEffect(Unit) { if (camera == Camera.Asking) ask.launch(Manifest.permission.CAMERA) }

	BottomSheet(onLeave) {
		Text(
			stringResource(
				when (camera) {
					Camera.Refused -> R.string.kit_scan_refused_title
					Camera.Missing -> R.string.kit_scan_missing_title
					else -> what.title
				},
			),
			Modifier.semantics { heading() },
			style = Type.lead,
		)
		when (camera) {
			Camera.Refused -> {
				Said(what.refused)
				Button(
					stringResource(R.string.mobile_open_settings),
					{
						context.openAppSettings()
						onLeave()
					},
					Modifier.padding(top = 16.dp),
					size = ButtonSize.Wide,
				)
			}
			Camera.Missing -> Said(what.missing)
			else -> {
				Box(
					Modifier.padding(top = 14.dp).fillMaxWidth().aspectRatio(1f).surface(Shapes.inner, look.well, look.shadowWell).clip(Shapes.inner),
					Alignment.Center,
				) {
					Spinner(size = 20.dp)
					if (camera == Camera.On)
						Picture(onCode = { isOther = !onRead(it) }, onMissing = { camera = Camera.Missing })
				}
				Said(if (isOther) what.other else what.text)
			}
		}
	}
}

@Composable
private fun Said(@StringRes text: Int) {
	Text(
		stringResource(text),
		Modifier.padding(top = 10.dp).semantics { liveRegion = LiveRegionMode.Polite },
		color = look.inkSoft,
	)
}

@Composable
private fun Picture(onCode: suspend (String) -> Unit, onMissing: () -> Unit) {
	val context = LocalContext.current
	val owner = LocalLifecycleOwner.current
	val read by rememberUpdatedState(onCode)
	var picture by remember { mutableStateOf<SurfaceRequest?>(null) }
	LaunchedEffect(owner) {
		// One at a time: while one is looked at, whatever else the camera sees does not matter.
		val codes = Channel<String>()
		val worker = Executors.newSingleThreadExecutor()
		val preview = Preview.Builder().build().apply { setSurfaceProvider { picture = it } }
		val looks = ImageAnalysis.Builder().build().apply {
			setAnalyzer(worker) { image -> image.use(::codeIn)?.let(codes::trySend) }
		}
		val cameras =
			try {
				ProcessCameraProvider.awaitInstance(context).also {
					it.bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, preview, looks)
				}
			} catch (_: IllegalArgumentException) {
				worker.shutdown()
				return@LaunchedEffect onMissing()
			}
		try {
			for (code in codes) read(code)
		} finally {
			cameras.unbind(preview, looks)
			worker.shutdown()
		}
	}
	picture?.let { CameraXViewfinder(it, Modifier.fillMaxSize()) }
}
