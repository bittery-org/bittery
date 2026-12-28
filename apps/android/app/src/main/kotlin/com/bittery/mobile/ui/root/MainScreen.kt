package com.bittery.mobile.ui.root

import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import com.bittery.mobile.AppGraph
import com.bittery.mobile.R
import com.bittery.mobile.core.CoreClient
import com.bittery.mobile.core.protocol.AccountDisplayIdentity
import com.bittery.mobile.core.protocol.AccountStatus
import com.bittery.mobile.core.protocol.AccountWaitingReason
import com.bittery.mobile.core.protocol.ItemPlace
import com.bittery.mobile.core.protocol.ItemPlacesProjection
import com.bittery.mobile.core.protocol.ListedItem
import com.bittery.mobile.core.protocol.NewPassword
import com.bittery.mobile.core.protocol.RuntimeRequest
import com.bittery.mobile.core.protocol.TeamPageInvitation
import com.bittery.mobile.core.protocol.TeamPageMember
import com.bittery.mobile.core.protocol.VaultProjection
import com.bittery.mobile.core.protocol.VaultProjectionType
import com.bittery.mobile.platform.LocalIconServer
import com.bittery.mobile.platform.iconServer
import com.bittery.mobile.ui.Words
import com.bittery.mobile.ui.account.AccountViewModel
import com.bittery.mobile.ui.account.DeletePage
import com.bittery.mobile.ui.account.DeleteViewModel
import com.bittery.mobile.ui.account.DevicesPage
import com.bittery.mobile.ui.account.JourneyFirst
import com.bittery.mobile.ui.account.KitPage
import com.bittery.mobile.ui.account.KitViewModel
import com.bittery.mobile.ui.account.PasswordPage
import com.bittery.mobile.ui.account.PasswordViewModel
import com.bittery.mobile.ui.account.PersonPage
import com.bittery.mobile.ui.account.PersonViewModel
import com.bittery.mobile.ui.account.TravelPage
import com.bittery.mobile.ui.account.TravelViewModel
import com.bittery.mobile.ui.account.WordsPage
import com.bittery.mobile.ui.components.Button
import com.bittery.mobile.ui.components.LocalMessages
import com.bittery.mobile.ui.components.MessageLine
import com.bittery.mobile.ui.components.rememberLeavingPageDecorator
import com.bittery.mobile.ui.items.Copying
import com.bittery.mobile.ui.items.ItemsScreen
import com.bittery.mobile.ui.items.ItemsViewModel
import com.bittery.mobile.ui.items.LocalDesktopServer
import com.bittery.mobile.ui.items.LocalServerUrl
import com.bittery.mobile.ui.items.MoveChooser
import com.bittery.mobile.ui.items.OpenItem
import com.bittery.mobile.ui.items.OpenItemScreen
import com.bittery.mobile.ui.items.OpenItemViewModel
import com.bittery.mobile.ui.items.PlaceFrame
import com.bittery.mobile.ui.items.SearchResults
import com.bittery.mobile.ui.items.TrashScreen
import com.bittery.mobile.ui.items.TrashViewModel
import com.bittery.mobile.ui.items.WaitingNotice
import com.bittery.mobile.ui.items.address
import com.bittery.mobile.ui.items.entry.keptForm
import com.bittery.mobile.ui.items.isSecret
import com.bittery.mobile.ui.items.placeOf
import com.bittery.mobile.ui.items.unsaved.UnsavedNotice
import com.bittery.mobile.ui.items.unsaved.UnsavedScreen
import com.bittery.mobile.ui.outside.SessionEndedQuestion
import com.bittery.mobile.ui.security.FormerMemberNotice
import com.bittery.mobile.ui.security.FormerMemberScreen
import com.bittery.mobile.ui.security.NEW_PASSWORD
import com.bittery.mobile.ui.security.NewPasswordScreen
import com.bittery.mobile.ui.security.NewPasswordViewModel
import com.bittery.mobile.ui.security.PasswordHint
import com.bittery.mobile.ui.security.SecurityScreen
import com.bittery.mobile.ui.security.SecurityViewModel
import com.bittery.mobile.ui.security.leftWithPasswords
import com.bittery.mobile.ui.settings.AccountSheet
import com.bittery.mobile.ui.settings.SettingsScreen
import com.bittery.mobile.ui.settings.SettingsViewModel
import com.bittery.mobile.ui.settings.SignOutQuestion
import com.bittery.mobile.ui.settings.shownName
import com.bittery.mobile.ui.sharing.ItemLinks
import com.bittery.mobile.ui.sharing.LinksScreen
import com.bittery.mobile.ui.sharing.LinksViewModel
import com.bittery.mobile.ui.sharing.OwnLinksScreen
import com.bittery.mobile.ui.sharing.OwnLinksViewModel
import com.bittery.mobile.ui.sharing.ShareActions
import com.bittery.mobile.ui.sharing.ShareScreen
import com.bittery.mobile.ui.sharing.ShareViewModel
import com.bittery.mobile.ui.team.INVITATION
import com.bittery.mobile.ui.team.InvitationVaultsScreen
import com.bittery.mobile.ui.team.InviteScreen
import com.bittery.mobile.ui.team.InviteViewModel
import com.bittery.mobile.ui.team.PersonScreen
import com.bittery.mobile.ui.team.TeamLookScreen
import com.bittery.mobile.ui.team.TeamScreen
import com.bittery.mobile.ui.team.TeamToday
import com.bittery.mobile.ui.team.TeamViewModel
import com.bittery.mobile.ui.team.TeamWays
import com.bittery.mobile.ui.text
import com.bittery.mobile.ui.theme.Type
import com.bittery.mobile.ui.theme.appGround
import com.bittery.mobile.ui.theme.look
import com.bittery.mobile.ui.vaults.MembersScreen
import com.bittery.mobile.ui.vaults.UnreadableQuestion
import com.bittery.mobile.ui.vaults.VaultFormScreen
import com.bittery.mobile.ui.vaults.VaultFormViewModel
import com.bittery.mobile.ui.vaults.VaultHead
import com.bittery.mobile.ui.vaults.isWritable
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/**
 * Everything behind the gate: the place that is open, and the bar below it. The ViewModels belong to this
 * screen, so a Lock ends them with all they know.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MainScreen(graph: AppGraph, root: RootViewModel, shown: Root.Main, places: NavBackStack<NavKey>) {
	val account = shown.account
	val accountId = account.accountId
	val messages = graph.messages
	var isAccountOpen by remember { mutableStateOf(false) }
	var isSigningOut by remember { mutableStateOf(false) }
	CompositionLocalProvider(
		LocalViewModelStoreOwner provides rememberViewModelStoreOwner(),
		LocalMessages provides messages,
		LocalServerUrl provides account.displayIdentity?.serverUrl.orEmpty(),
		LocalDesktopServer provides (account.displayIdentity?.usesDesktopServer == true),
		LocalIconServer provides account.iconServer,
	) {
		val items = viewModel { ItemsViewModel(graph.core, accountId, graph.settings) }
		val ways by items.places.collectAsStateWithLifecycle()
		val mine = viewModel { AccountViewModel(graph.core, accountId, messages, graph.words) }
		val team = viewModel { TeamViewModel(graph.core, accountId, messages, graph.words, graph.vaultDeeds.memoryOf(accountId)) }
		val security = viewModel { SecurityViewModel(graph.core, accountId, messages, graph.words) }
		val copies = rowCopies(graph.copying, accountId)
		// Bittery locked while somebody was writing. The form stands there again, and reads itself what was in it.
		LaunchedEffect(accountId) {
			val kept = graph.core.keptForm(accountId)
			if (kept != null) places.goOnWriting(kept.itemId, kept.form.written?.form?.vaultId)
		}
		var before by remember { mutableStateOf(places.toList()) }
		val here = places.toList()
		LaunchedEffect(here) {
			if (here.endsSearch(before)) items.query.clearText()
			// Whoever closes a form has seen the question, so nothing of it comes back. A Lock leaves it where it is.
			if (here.closesItemForm(before)) graph.scope.launch { graph.core.request(RuntimeRequest.DropDraft(accountId)) }
			before = here
		}
		// What somebody was looking for is no part of the saved state.
		var newTitle by remember { mutableStateOf("") }
		fun make(title: String) {
			newTitle = title
			places.open(Place.NewItem((items.place.value as? ItemPlace.Vault)?.vaultId))
		}
		val frame: @Composable (@Composable () -> Unit) -> Unit = { content ->
			PlaceFrame(
				items.query,
when {
					places.last() == Place.Team -> stringResource(R.string.search_ask_team)
					else -> vaultHere(items, ways)?.let { stringResource(R.string.search_in_vault, it.name) } ?: stringResource(R.string.search_ask)
				},
				account.shownName,
				onPerson = { isAccountOpen = true },
				notice = {
					Waiting(graph.core, account, root) { places.open(Place.Settings) }
					UnsavedNotice(ways?.unsaved.orEmpty(), accountId, graph.deeds) { wasLeft -> places.open(Place.Unsaved(wasLeft)) }
				},
			) {
				val found = items.found.collectAsStateWithLifecycle().value
				BackHandler(items.query.text.isNotEmpty(), items.query::clearText)
				if (found == null) content()
				else
					SearchResults(
						found,
						ways,
						copies,
						onOpen = { places.open(Place.Item(it)) },
						onGo = {
							items.query.clearText()
							places.goTo(MainPlace.Items)
							items.goTo(it)
						},
						people = team.found(found.query),
						onPerson = { places.open(Place.Person(it.userId)) },
						onNew = { make(found.query) },
					)
			}
		}
		val travel by items.isTravelling.collectAsStateWithLifecycle()
		var moving by remember { mutableStateOf<ListedItem?>(null) }
		val isWide = with(LocalDensity.current) { LocalWindowInfo.current.containerSize.width.toDp() } >= WIDE.dp
		Box(Modifier.fillMaxSize().appGround(look)) {
			NavDisplay(
				places,
				onBack = places::goBack,
				sceneStrategies = listOf(remember(isWide) { TwoPanes(isWide) }),
				entryDecorators = listOf(rememberSaveableStateHolderNavEntryDecorator(), rememberViewModelStoreNavEntryDecorator(), rememberLeavingPageDecorator()),
				entryProvider =
					entryProvider {
						entry<Place.Items>(metadata = asList) { 
							frame {
								ItemsScreen(
									items,
									account.offline,
									copies,
									onOpen = { places.open(Place.Item(it)) },
									onNew = ::make,
									onNewVault = { places.open(Place.NewVault) },
									today = { TeamToday(graph.core, team, ways?.vaults.orEmpty(), graph.vaultDeeds, accountId) { places.goTo(MainPlace.Team) } },
									vaultHead = { vault, isClosed ->
									VaultHead(
										vault,
										isClosed,
										accountId,
										account.shownName,
										graph.vaultDeeds,
										onEdit = { places.open(Place.EditVault(vault.vaultId)) },
										onMembers = { places.open(Place.Members(vault.vaultId)) },
										onLeave = { items.goTo(ItemPlace.Everything) },
									)
									},
								)
							}
						}
						entry<Place.Item>(metadata = asDetail) { place ->
							val model = viewModel { OpenItemViewModel(graph.core, accountId, place.itemId) }
							OpenItemScreen(
								model,
								ways?.vaults.orEmpty(),
								tagColor = { tag -> ways?.tags?.find { it.name == tag }?.color?.toInt() ?: 0 },
								itemActions(graph, accountId, model, ways?.vaults.orEmpty(), onUnsaved = { places.open(Place.Unsaved()) }) { tag ->
									items.query.clearText()
									items.goTo(ItemPlace.Tag(tag))
									places.goTo(MainPlace.Items)
								},
								passwordHint = {
									val report by security.report.collectAsStateWithLifecycle()
									PasswordHint(place.itemId, report) { places.open(Place.NewPassword(place.itemId)) }
								},
								onEdit = { places.open(Place.EditItem(place.itemId)) },
								onShare = { places.open(Place.ShareItem(place.itemId)) },
								more = moreActions(graph.deeds, accountId, model, places) { moving = it },
								onBack = { places.goBack() },
							)
						}
						entry<Place.ShareItem> { place ->
							val model = viewModel { ShareViewModel(graph.core, accountId, place.itemId, account.displayIdentity?.serverUrl.orEmpty()) }
							val shared by model.item.collectAsStateWithLifecycle()
							val vaults = ways?.vaults.orEmpty()
							LeavesWith(shared?.listed?.vaultId, travel, ways, places)
							val hasTeam =
								vaults.find { it.vaultId == shared?.listed?.vaultId }?.isWritable == true &&
									vaults.any { it.isWritable && it.vaultType == VaultProjectionType.Team && it.vaultId != shared?.listed?.vaultId }
							val copied by graph.copying.copied.collectAsStateWithLifecycle()
							ShareScreen(
								model,
								account.offline,
								ShareActions(
									copied,
									onCopy = { copyPlace, text -> graph.copying.copyLink(copyPlace, text) },
									onShowLinks = { places.open(Place.ItemLinks(place.itemId)) },
									onShowAllLinks = {
										places.goTo(MainPlace.Items)
										places.open(Place.Links)
									},
									onShareWithTeam = if (hasTeam) ({ moving = shared?.listed }) else null,
									onBack = { places.goBack() },
								),
							)
						}
						entry<Place.ItemLinks> { place ->
							LinksScreen(
								viewModel { LinksViewModel(graph.core, accountId, place.itemId) },
								onNew = {
									places.goBack()
									places.open(Place.ShareItem(place.itemId))
								},
								onBack = { places.goBack() },
							)
						}
						entry<Place.NewItem> { place -> ItemForm(graph, account, itemId = null, place.vaultId, ways, isTravelling = travel, places, newTitle, onNew = items.query::clearText) }
						entry<Place.EditItem> { place -> ItemForm(graph, account, place.itemId, vaultId = null, ways, isTravelling = travel, places) }
						entry<Place.Unsaved> { place -> ways?.let { UnsavedScreen(it, accountId, account.shownName, place.wasLeft, graph.deeds, graph.vaultDeeds, onOpen = { id -> places.open(Place.Item(id)) }) { places.goBack() } } }
						entry<Place.NewVault> { VaultForm(graph, accountId, vaultId = null, items.places, team, places, onNew = { items.goTo(ItemPlace.Vault(it)) }) }
						entry<Place.EditVault> { place -> VaultForm(graph, accountId, place.vaultId, items.places, team, places) }
						entry<Place.Members> { place ->
							// Somebody else may take it away meanwhile.
							val vault = ways?.vaults?.find { it.vaultId == place.vaultId }
							if (vault != null)
								MembersScreen(team, vault, accountId, graph.vaultDeeds, { FormerMembers(security, ways?.vaults.orEmpty(), places, place.vaultId) }) { places.goBack() }
							else if (ways != null) LaunchedEffect(Unit) { places.goBack() }
						}
						entry<Place.Security> {
							frame { SecurityScreen(security, ways?.vaults.orEmpty(), onOpen = { places.open(Place.NewPassword(it)) }, onDevices = { places.open(Place.Setting(AccountSetting.Devices)) }) }
						}
						entry<Place.NewPassword> { place -> NewPassword(place, graph, accountId, security, ways, isTravelling = travel, places) }
						entry<Place.Former> { place ->
							frame { FormerMemberScreen(place.userId, security, ways?.vaults.orEmpty(), onOpen = { places.open(Place.NewPassword(it)) }, onTeam = { places.goTo(MainPlace.Team) }) }
						}
						entry<Place.Team> { frame { TeamScreen(graph.core, team, ways?.vaults.orEmpty(), graph.vaultDeeds, accountId, teamWays(places, graph.copying)) { FormerMembers(security, ways?.vaults.orEmpty(), places) } } }
						entry<Place.Person> { place ->
							val person = team.page?.members?.find { it.userId == place.userId }
							OnlyWith(person, team, places) { PersonScreen(graph.core, team, it, ways ?: return@OnlyWith, graph.vaultDeeds, accountId) { places.goBack() } }
						}
						entry<Place.Invite> {
							val copied by graph.copying.copied.collectAsStateWithLifecycle()
							InviteScreen(viewModel { InviteViewModel(team) }, ways?.vaults.orEmpty(), copied, { graph.copying.copyLink(INVITATION, it) }) { places.goBack() }
						}
						entry<Place.InvitationVaults> { place ->
							val invitation = team.page?.invitations?.find { it.id == place.invitationId }
							OnlyWith(invitation, team, places) { InvitationVaultsScreen(team, it, ways?.vaults ?: return@OnlyWith) { places.goBack() } }
						}
						entry<Place.TeamLook> { OnlyWith(team.page?.team, team, places) { TeamLookScreen(team, it) { places.goBack() } } }
						entry<Place.Links> { frame { OwnLinksScreen(viewModel { OwnLinksViewModel(graph.core, accountId) }) } }
						entry<Place.Trash> { frame { TrashScreen(viewModel { TrashViewModel(graph.core, accountId) }, account.offline, ways?.vaults.orEmpty()) { item, vault -> graph.deeds.restore(accountId, item, vault) } } }
						entry<Place.Settings> {
							val colors by graph.settings.colors.collectAsStateWithLifecycle()
							frame { SettingsScreen(viewModel { SettingsViewModel(graph.core, accountId) }, mine, account.displayIdentity, !account.hidesWebsiteIcons, travel, colors, graph.settings::choose, { places.open(Place.Setting(it)) }) }
						}
						entry<Place.Setting> { place -> account.displayIdentity?.let { Setting(place.which, graph.core, mine, it, travel, ways, places) } }
					},
			)
			val movable = moving
			val vaults = ways
			if (movable != null && vaults != null)
				MoveChooser(graph.core, graph.deeds, account, shown.all, movable, vaults) { moving = null }
			val isBesideItem = isWide && (places.last() is Place.Item || places.last() == Place.Items)
			val isDockShown = (isBesideItem || places.last() !is Place.Item) && !places.last().isForm && !WindowInsets.isImeVisible
			Column(
				if (isBesideItem) Modifier.fillMaxWidth(LIST_SHARE).align(Alignment.BottomStart)
				else Modifier.widthIn(max = 480.dp).align(Alignment.BottomCenter),
			) {
				// The button of a form stays free.
				val above = if (places.last().isForm) 84.dp else 12.dp
				MessageLine(messages, if (isDockShown) Modifier else Modifier.safeDrawingPadding().padding(bottom = above))
				// Whoever writes needs the room.
				if (isDockShown)
					Dock(
						places,
						onGo = {
							items.query.clearText()
							places.goTo(it)
						},
						onNew = { make("") },
					)
			}
		}
	}
	if (isAccountOpen)
		AccountSheet(
			account,
			shown.all,
			onChoose = root::choose,
			onAdd = { root.addAccount(true) },
			onSettings = { places.open(Place.Settings) },
			onLinks = { places.open(Place.Links) },
			onTrash = { places.open(Place.Trash) },
			onLock = { root.lock(shown.all) },
			onSignOut = { isSigningOut = true },
			onLeave = { isAccountOpen = false },
		)
	if (isSigningOut) SignOutQuestion(graph.core, account) { isSigningOut = false }
	graph.vaultDeeds.unreadable?.let { UnreadableQuestion(it) }
}

/** Why nothing is sent at the moment, and what somebody can do about it. */
@Composable
private fun Waiting(core: CoreClient, account: AccountStatus, root: RootViewModel, repair: () -> Unit) {
	var isAsking by remember { mutableStateOf(false) }
	when (account.waitingReason) {
		AccountWaitingReason.ServerKeyMismatch ->
			WaitingNotice({ Text(stringResource(R.string.error_server_key_mismatch), style = Type.small) }) {
				Button(stringResource(R.string.private_routes), repair)
				Button(stringResource(R.string.private_pair_again), { root.enterNewAddress(account.accountId) })
			}
		AccountWaitingReason.ServerClosed ->
			WaitingNotice(stringResource(R.string.door_new_address), stringResource(R.string.door_new_address_action)) { root.enterNewAddress(account.accountId) }
		AccountWaitingReason.ReauthenticationRequired -> WaitingNotice(stringResource(R.string.session_ended_notice), stringResource(R.string.session_ended_action)) { isAsking = true }
		else -> Unit
	}
	if (isAsking) SessionEndedQuestion(core, account.accountId, root::noteRefusal) { isAsking = false }
}

/** The Vault that somebody looks at. */
@Composable
private fun vaultHere(items: ItemsViewModel, ways: ItemPlacesProjection?): VaultProjection? {
	val place by items.place.collectAsStateWithLifecycle()
	return (place as? ItemPlace.Vault)?.let { here -> ways?.vaults?.find { it.vaultId == here.vaultId } }
}

/** After the app began anew the Team has to be asked for first. When the answer does not name [what] any more, there is nothing to show. */
@Composable
private fun <T : Any> OnlyWith(what: T?, team: TeamViewModel, places: NavBackStack<NavKey>, content: @Composable (T) -> Unit) {
	if (what != null) return content(what)
	LaunchedEffect(team.page) { if (team.page == null) team.load() else places.goBack() }
}

private fun teamWays(places: NavBackStack<NavKey>, copying: Copying) =
	object : TeamWays {
		override fun invite() = places.open(Place.Invite)

		override fun open(person: TeamPageMember) = places.open(Place.Person(person.userId))

		override fun openTeam() = places.open(Place.TeamLook)

		override fun openVaults(invitation: TeamPageInvitation) = places.open(Place.InvitationVaults(invitation.id))

		override fun copyLink(link: String) = copying.copyLink(INVITATION, link)
	}

/** The page of one setting. */
@Composable
private fun Setting(which: AccountSetting, core: CoreClient, account: AccountViewModel, me: AccountDisplayIdentity, isTravelling: Boolean, ways: ItemPlacesProjection?, places: NavBackStack<NavKey>) {
	val vaults = (ways ?: return).vaults
	val back: () -> Unit = { places.goBack() }
	fun turnTo(next: AccountSetting) {
		places.goBack()
		places.open(Place.Setting(next))
	}
	// Whoever has just got a new sheet sees it at once.
	val toKit = { turnTo(AccountSetting.Kit) }
	val toTravel = { turnTo(AccountSetting.Travel) }
	when (which) {
		AccountSetting.Person -> PersonPage(viewModel { PersonViewModel(account, me.name, me.email) }, isTravelling, back, toKit)
		AccountSetting.Password ->
			if (isTravelling) JourneyFirst(stringResource(R.string.master_password), toTravel, back)
			else PasswordPage(viewModel { PasswordViewModel(core, account) }, back, toKit)
		AccountSetting.Kit -> KitPage(viewModel { KitViewModel(account, back) }, account, me, isTravelling, toTravel, back)
		AccountSetting.Words -> WordsPage(core, account.accountId, back)
		AccountSetting.Devices -> DevicesPage(account, { turnTo(AccountSetting.Password) }, back)
		AccountSetting.Travel -> TravelPage(viewModel { TravelViewModel(core, account, vaults, back) }, isTravelling, vaults, back)
		AccountSetting.Delete -> {
			val model = viewModel { DeleteViewModel(core, account.accountId, me.email) }
			val own = vaults.filter { it.members.size <= 1 }.map { it.vaultId }
			val count by produceState<Long?>(null, own) { value = model.countIn(own) }
			DeletePage(model, vaults, count, back)
		}
	}
}

@Composable
private fun FormerMembers(model: SecurityViewModel, vaults: List<VaultProjection>, places: NavBackStack<NavKey>, vaultId: String? = null) {
	val report by model.report.collectAsStateWithLifecycle()
	for (person in report.leftWithPasswords(vaultId))
		FormerMemberNotice(person, model, vaults, onLook = { places.open(Place.Former(person.userId)) }, Modifier.padding(bottom = 12.dp))
}

@Composable
private fun NewPassword(place: Place.NewPassword, graph: AppGraph, accountId: String, security: SecurityViewModel, ways: ItemPlacesProjection?, isTravelling: Boolean, places: NavBackStack<NavKey>) {
	val report by security.report.collectAsStateWithLifecycle()
	val model = viewModel { NewPasswordViewModel(security, place.itemId) }
	val open = viewModel { OpenItemViewModel(graph.core, accountId, place.itemId) }
	val item by open.item.collectAsStateWithLifecycle()
	val vaultId = model.reported?.item?.vaultId
	LeavesWith(vaultId, isTravelling, ways, places)
	val browser = LocalUriHandler.current
	NewPasswordScreen(
		model,
		report,
		ways?.vaults?.find { it.vaultId == vaultId },
		rowCopies(graph.copying, accountId),
		onWebsite = { (item as? OpenItem.Shown)?.item?.address?.let(browser::openUri) },
		onCopyNew = { graph.copying.copyValue(accountId, place.itemId, placeOf(place.itemId, NEW_PASSWORD), it, isSecret = true) },
		onBack = { places.remove(place) },
	)
}

@Composable
private fun VaultForm(graph: AppGraph, accountId: String, vaultId: String?, shown: StateFlow<ItemPlacesProjection?>, team: TeamViewModel, places: NavBackStack<NavKey>, onNew: (vaultId: String) -> Unit = {}) {
	val ways = shown.collectAsStateWithLifecycle().value ?: return
	val vault = ways.vaults.find { it.vaultId == vaultId }
	if (vaultId != null && vault == null) return LaunchedEffect(Unit) { places.goBack() }
	LaunchedEffect(Unit) { if (vaultId == null) team.load() }
	VaultFormScreen(
		viewModel { VaultFormViewModel(graph.core, graph.vaultDeeds, accountId, vault, shown, team) },
		ways.vaults,
		onBack = { places.goBack() },
		onSaved = {
			places.goBack()
			if (vaultId == null) onNew(it)
		},
	)
}
