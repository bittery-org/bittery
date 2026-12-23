# 141 — A Server can send mail

Status: ready-for-agent
Blocked by: nothing

The maintainer wants this next, with any SMTP provider (2026-12-24). Found while building 134: codes only reach the development outbox, and
production refuses that. So on a real Server nobody recovers an Account by emailed code, nobody opens a share link that
is limited to email addresses, and an email address changes without a code.

- **Two settings**: `SMTP_URL` (with the user name and password) and `MAIL_FROM`. Any mail provider works with them.
  The Server refuses to start when only one is set, when the URL cannot be read, or when it would send without TLS.
- **Without them** the Server runs as today and says so to its clients. The Web then does not offer what cannot work:
  the recovery page names the reason and sends the person to whoever runs the Server, and a share link cannot be limited
  to addresses.
- **What it sends**: the three codes and the notice to the old address after a change. Plain text, in the language the
  request asks for, without links or pictures. An Invitation stays a link that somebody passes on.
- The answer to a request does not wait for the mail provider and looks the same whether an Account exists or not. A
  mail that fails is tried again a few times and then logged, without the code or the address.
- An admin sees on the admin page whether mail is set up and can send a test mail to their own address.
- `deliver_code` stays the only way out. The development outbox stays for tests.

## Done when

A Server test hands all four mails to a local mail server that the test starts, and shows that the answer comes before
the mail is sent. A browser test shows recovery and sharing on a Server without mail. The setup guide has one section
about it with an example.
