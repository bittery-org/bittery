package com.bittery.mobile.ui.root

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation3.runtime.rememberNavBackStack
import com.bittery.mobile.AppGraph
import com.bittery.mobile.R
import com.bittery.mobile.core.protocol.AccountAccessState
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.platform.LocalPictures
import com.bittery.mobile.ui.components.Message
import com.bittery.mobile.ui.outside.BrokenStorageScreen
import com.bittery.mobile.ui.outside.Forgotten
import com.bittery.mobile.ui.outside.MessagePage
import com.bittery.mobile.ui.outside.RecoverScreen
import com.bittery.mobile.ui.outside.SignInScreen
import com.bittery.mobile.ui.outside.UnlockScreen
import com.bittery.mobile.ui.outside.WaitingPage
import com.bittery.mobile.ui.settings.OtherAccountSheet
import com.bittery.mobile.ui.settings.SignOutQuestion
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.look
import kotlinx.coroutines.flow.map

/**
 * The gate. Unlocking is no place somebody can go back to, so the places that were open wait behind it and
 * are there again afterwards.
 */
@Composable
fun RootScreen(
	graph: AppGraph,
	/** Something else that needs an open Account, in place of the app. */
	instead: (@Composable (Root.Main) -> Unit)? = null,
) {
	val model = viewModel { RootViewModel(graph.core, graph.settings) }
	val root by model.root.collectAsStateWithLifecycle()
	val isCovered by graph.presence.isCovered.collectAsStateWithLifecycle()
	val places = rememberNavBackStack(Place.Items)
	val behind = rememberSaveableStateHolder()
	val here = root
	// What was open belongs to one Account.
	val accountId = (here as? Root.Main)?.account?.accountId
	var opened by remember { mutableStateOf(accountId) }
	fun forget() {
		places.clear()
		places.add(Place.Items)
		opened?.let(behind::removeState)
	}
	LaunchedEffect(here) {
		graph.messages.open = (here as? Root.Main)?.all?.filter { it.access == AccountAccessState.Unlocked }?.map { it.accountId }?.toSet().orEmpty()
		if (here is Root.SignIn && !here.isOneMore) forget()
		if (accountId != null && opened != null && opened != accountId) forget()
		if (accountId != null) opened = accountId
		if (here !is Root.Main) {
			graph.pictures.forget()
			graph.messages.forget()
			graph.vaultDeeds.forget()
		}
	}
	val recovery: @Composable (Forgotten) -> Unit = { who ->
		RecoverScreen(graph.core, graph.scope, who, onLeave = model::endRecovery) { accountId ->
			if (accountId != null) {
				model.choose(accountId)
				graph.messages.say(Message(graph.words.get(R.string.recover_done)))
			}
			model.endRecovery()
		}
	}
	CompositionLocalProvider(LocalPictures provides graph.pictures) {
		AnimatedContent(
			root,
			transitionSpec = { fadeIn(tween(220)) togetherWith fadeOut(tween(120)) },
			contentKey = { it::class to (it as? Root.Main)?.account?.accountId },
			label = "root",
		) { shown ->
			when (shown) {
				Root.Loading -> WaitingPage()
				Root.BrokenStorage ->
					BrokenStorageScreen(
						graph.core,
						onRetry = model::retry,
						onReset = {
							graph.settings.forgetNotes()
							model.retry()
						},
					)
				is Root.Stopped ->
					MessagePage(
						sign = R.drawable.lucide_triangle_alert,
						title = R.string.outside_stopped_title,
						text = shown.code.text,
					)
				is Root.SignIn ->
					// Once an Account has left this phone, its address leaves the fields too.
					key(shown.account?.accountId) {
						WithOtherAccounts(graph, model, shown.account, shown.all) { onOtherAccount ->
							SignInScreen(
								graph.core,
								shown.account,
								onSignedIn = model::choose,
								onLeave = if (shown.isOneMore) ({ model.addAccount(false) }) else null,
								onOtherAccount = onOtherAccount.takeIf { shown.account != null && !shown.isOneMore },
								refusal = shown.refusal,
								recovery = recovery.takeIf { shown.isRecovering },
								onForgotten = model::startRecovery,
							)
						}
					}
				is Root.Unlock ->
					WithOtherAccounts(graph, model, shown.account, shown.all) { onOtherAccount ->
						val who = shown.account.displayIdentity
						if (shown.isRecovering && who != null) recovery(Forgotten(who.serverUrl, who.email, allowsPlainHttp = who.serverUrl.startsWith("http://")))
						else UnlockScreen(
							graph.core,
							shown.account,
							asksAtOnce = !model.isLockedByHand,
							onOpen = { password -> password?.let { graph.otherAccounts.open(shown.account.accountId, shown.all, it) } },
							onRefused = model::noteRefusal,
							onOtherAccount,
							onForgotten = model::startRecovery,
						)
					}
				is Root.Main -> // Two of them are there at once while one goes and the other comes. Once it is locked, nothing of it fades out.
					if (root is Root.Main) behind.SaveableStateProvider(shown.account.accountId) { if (instead != null) instead(shown) else MainScreen(graph, model, shown, places) }
			}
		}
		// In the moment of coming back, before Core has looked at the clock.
		if (isCovered && root is Root.Main) Box(Modifier.fillMaxSize().background(look.page))
	}
}

/** A page before the app, and the way from there to the other Accounts of this phone. */
@Composable
private fun WithOtherAccounts(
	graph: AppGraph,
	model: RootViewModel,
	account: AccountStatus?,
	all: List<AccountStatus>,
	page: @Composable (onOtherAccount: () -> Unit) -> Unit,
) {
	var isChoosing by remember { mutableStateOf(false) }
	var isLeaving by remember { mutableStateOf(false) }
	page { isChoosing = true }
	if (account == null) return
	if (isChoosing)
		OtherAccountSheet(
			account,
			all,
			onChoose = model::choose,
			onAdd = { model.addAccount(true) },
			onRemove = { isLeaving = true },
			onLeave = { isChoosing = false },
		)
	if (isLeaving) SignOutQuestion(graph.core, account) { isLeaving = false }
}
