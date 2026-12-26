package com.bittery.mobile.autofill

import android.app.Activity
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.view.autofill.AutofillManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.lifecycleScope
import com.bittery.mobile.PrivateActivity
import com.bittery.mobile.core.answer
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.ui.filling.ChooseScreen
import com.bittery.mobile.ui.root.RootScreen
import kotlinx.coroutines.launch

/**
 * Somebody has touched a line of Bittery below a field. With an open Account nothing is seen of this window: the
 * values go into the fields at once. Otherwise somebody unlocks and chooses here.
 */
class FillActivity : PrivateActivity() {
	override val isOpenedByOthers = true
	private var isSeen by mutableStateOf(false)

	override fun onCreate(savedInstanceState: Bundle?) {
		super.onCreate(savedInstanceState)
		val order = intent.fillOrder() ?: return finish()
		// It is looked at again now. Only an app that has opened this page can be seen.
		val asking = graph.callers.asking(order.screen)
		lifecycleScope.launch {
			graph.core.answer(RuntimeRequest.RecheckDevice)
			val values = valuesFor(order, asking)
			// Locked by now, or it does not fit any more. Then somebody has to look at it.
			if (values == null) isSeen = true else fill(order, values)
		}
		show { if (isSeen) RootScreen(graph) { main -> ChooseScreen(graph, main.account, asking, order.uses, { fill(order, it) }, ::finish) } }
	}

	private suspend fun valuesFor(order: FillOrder, asking: Asking): Map<FieldUse, String>? =
		when (val task = order.task) {
			FillTask.Choose -> null
			is FillTask.Fill -> graph.logins.fill(asking, task.login, order.uses, isForeign = false)
			is FillTask.NewPassword -> graph.logins.newPassword(task.accountId, asking)?.let { mapOf(FieldUse.NewPassword to it) }
		}

	private fun fill(order: FillOrder, values: Map<FieldUse, String>) {
		graph.presence.use()
		val filled = filled(order.fields, values) ?: return finish()
		val answer = Intent().putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT, filled)
		// Android forgets the values once they are in the fields.
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) answer.putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT_EPHEMERAL_DATASET, true)
		setResult(Activity.RESULT_OK, answer)
		finish()
	}
}
