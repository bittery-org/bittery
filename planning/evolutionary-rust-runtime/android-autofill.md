# Android: autofill and passkeys

How it works, and why. Autofill works from Android 11, passkeys from Android 14, because older versions let no other app
answer for them.

## Who answers, and what it holds

- `FillService` (`AutofillService`) and `PasskeyService` (`CredentialProviderService`) run in the process of the app and use
  its one Core. Android starts the process when it is gone, and then Core is locked. No key is ever handed over or stored
  for them, and there is no second lock that could be missed.
- Each request first sends `recheckDevice`, so the time counts before anything is shown.
- Nothing of a request outlives its answer, except what somebody typed and may want to save: in memory, three minutes at
  most, gone with the answer.
- The pages (`FillActivity`, `SaveActivity`, `PasskeyActivity`) are not exported, not in the recent apps, and as private as the app.

## What they show

| | |
| --- | --- |
| Locked | One line, "Unlock Bittery". It says nothing about whether there is a login |
| Open | Title and user name of the logins that fit, at the field and in the keyboard |
| Nothing fits | "Choose in Bittery". The page there names the app or website that asks |
| In the keyboard | The same names, on a surface that Android keeps to itself: a keyboard gives them a place and cannot read them. It learns only that something was chosen |
| After a choice | Only now Core hands out the values, with `fillIn`, and only for fields that are there |

So Android gets names of logins that fit, and the password of the one that was chosen. It never gets the others: each line
carries an `authentication` that asks Core at the tap. An open Account needs no second page for that.

The other app starts that `authentication` itself and gets its result first. So the intent cannot be changed, it works
once, and it answers with one login. For the same reason unlocking leads to the page of Bittery and not to a list for
Android: the list would go through the other app, and it could fetch every login in it without anybody touching one.

## Who asks

Never the name of a package alone. Android gives the package, and the app reads its signing certificate.

- **A browser on the list.** Its certificate has to fit too. Then the address it reports counts, and Core matches it like in
  the Extension. Only fields with the same address as the one in focus are filled. The field has to name its address
  itself. Some browsers name only the one of the whole page, and then a frame of somebody else looks as if it belonged to
  it. There Bittery suggests nothing: whoever chooses by hand sees which page it is, and says that it is the right one.
- **A browser that is not on the list** is an app like any other. Its address is ignored, it gets no passkey, and a password
  only when somebody chooses it by hand on a page that says so.
- **A page inside of an app** is not the app. It gets no suggestion and nothing is remembered for it. Whoever fills it in
  by hand sees what the page says it is, and which app shows it.
- **At home** many services live at one address and differ by the port, which Android does not name. So Core suggests
  nothing there. The logins of the same machine come first, each with its address, and Bittery asks whether this is the
  right one. A new login shows the address before it is saved, so that somebody can add the port.
- **An app** belongs to a website if that website says so in its Digital Asset Links, for this package and this certificate
  (`delegate_permission/common.get_login_creds`). **Core checks it**, because it is a rule about secrets: it asks only
  websites of saved logins whose name is a part of the package, over https, without redirects, with a limit for size and time.
- **An app without such a link** gets no suggestion. Whoever chooses a login by hand sees the app and the website side by
  side. "Next time too" is a question of its own. Core then remembers the yes on this phone, for the package with its
  certificate. It stands at the login, can be taken away there, and goes with the sign-out.
- **No answer, a wrong one and one that is too long** all mean "no link", and so does having no connection: choosing by hand
  works, passkeys do not. A yes counts until the next Lock, a no is asked again. The request says nothing about Bittery or
  the person.

The list is the public one that Google Password Manager uses, without its test builds. A script copies it into the
repository, as with the public suffixes, and a person reads the difference. The app never loads it.

Browsers write a name in other letters as `xn--…`. Any other spelling counts as a page without an address, because the
rules for turning letters into that form have changed, and the old ones lead to another website.

## What comes from other apps

The structure of a form and the request for a passkey are written by the app that asks. So they are read away from the main
thread and only up to a certain length, and one that makes no sense gets no answer. A service of our own stands in front of
the one of AndroidX for that. The pages that another app can open take no touch in their first half second, and none while
something else lies above them. Which parts of Bittery other apps can start is a list in `scripts/check-exported.mjs`, and
CI compares it with the finished app.

## Passkeys

Core signs, and the host never sees a private key. The requests exist only with the feature `mobile`: the build for the
Web does not know them, so neither the Web nor the Extension can send one by mistake. They name the caller:

- `browser { origin, clientDataHash }`. The hash is signed blindly, so it is only taken together with an origin that
  `CallingAppInfo.getOrigin(list)` has returned for a browser on the list. Core still checks that the origin may speak for
  the relying party. A website that shares its passkeys with another domain ("related origins") is therefore refused.
- `app { package, certificates }`. No hash. Core writes the client data itself with the origin `android:apk-key-hash:…`, and
  the relying party has to name the app in its Digital Asset Links. No connection, no signature. If it does not, the page
  says so.
- `system { relyingParty, clientDataHash }` is for iOS, where the system has checked the origin.

**Core alone says whether the person is verified**, in the same way for both phones. It notes the moment of the last unlock
or prompt in this process, and says yes only within one minute after it and once for each of them. No request has a field in
which a host could claim it.

## Saving

Android asks whether to save, and Bittery then shows its own page: what is new, into which Vault, and who sees it. Core
decides with `findWhatToSave`. Where nothing may be suggested, nothing that is there already is replaced either. While it is locked it has to be unlocked first. A password that Bittery made for the page is
kept with `noteMadePassword` as soon as it is filled in.

## Turning it on

A line in the settings leads to the page of Android, and from Android 14 to the one that covers passkeys as well. Chrome has
a switch of its own; Bittery says so and opens that page. A line in Bittery shows whether it is on.

## In the hands of the system

- Android keeps the structure of the form, also for the services that somebody has turned on. Bittery reads it and stores
  none of it.
- The names of the logins that fit are with Android as long as they are shown. That is why a locked Bittery gives none.
- Old browsers that only work with the "compatibility mode" are left out: there the address comes from a text on the screen.

## Which apps Bittery can see

Browsers, because the manifest names them. Android hides every other app from it, and Bittery
does not ask for the permission to see them all. So a new app first gets only "Choose in Bittery". As soon as somebody opens
that page from there, Android lets Bittery read the certificate, and the page already knows which logins belong to the app.
From then on they stand below the field, until the phone starts again.
