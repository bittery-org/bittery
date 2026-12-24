# 155 — Sign in where the server asks before the page

Status: ready-for-agent
Blocked by: 76, 153

Test systems of customers often ask with HTTP Basic Auth. Bittery answers before the browser shows its own window.

- `webRequest.onAuthRequired` with `asyncBlocking`, permissions `webRequest` and `webRequestAuthProvider`.
- **Only** for the page that somebody opened (`main_frame`), in a tab they see, for `basic` and `digest`, not for a
  proxy, and only if the address that asks is the address of the page. An embedded address gets nothing and the browser
  asks as always. Only logins for exactly this host and port count, not those of the same domain.
- Bittery asks in its own window at the icon, because there is no page yet to draw in. One login: Enter. Several:
  the usual list. The server's name for the area is shown as text and proves nothing.
- **Refused:** the same request asks again. Bittery never sends a second login by itself, turns "by itself" off for this
  address and offers to correct the password.
- **By itself in this browser**, for each address, only with https, and to be taken back in the settings.
- Locked, or "type it yourself": the request goes back to the browser. A closed window counts as "type it yourself".
- **The browser's window is already open**, for example because Bittery was locked: "Sign in" in the small window loads
  the page again and answers this time, so the browser's window goes away.

**A login that is not saved yet.** The decision was to read what somebody types into the browser's window from the next
request. A trial in Chrome 160 (2026-12-24) shows that this does not work: the browser sends the `Authorization` header
with this and every later request, and an extension sees it in none of them, also with `extraHeaders`. Answering the
request itself worked at once. So Bittery asks first: its window has a field for user name and password and "Save" switched on, and answers the server with them. It
saves only after the server has let the person in. Whoever wants the browser's window gets it with one click.

This needs Chrome 127, because before that an extension could not open its window by itself. Bittery asks for 127
instead of 116; the maintainer agreed.

## Done when

In real Chrome with a small server: one login, several, a refused one, a new one that is saved only after success, an
embedded address that gets nothing, and one tab that signs in by itself after a restart and an unlock.
