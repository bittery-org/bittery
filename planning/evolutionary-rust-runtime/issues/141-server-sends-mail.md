# 141 — A Server can send mail

Status: resolved
Blocked by: nothing

Built: the Server hands the three codes and the notice to any SMTP server, after its answer and in the language of the
request (`integrations/smtp.rs`). It names `mail` in the capabilities of `/api/meta`, and the Web offers recovery and
links for certain addresses only then. The admin page shows whether mail is set up and sends a test mail through Core's
`sendTestMail`, which answers with one of seven outcomes.

The maintainer wants this next, with any SMTP provider (2026-12-24). Found while building 134: codes only reach the
development outbox, and production refuses that. So on a real Server nobody recovers an Account by emailed code, nobody
opens a share link that is limited to email addresses, and an email address changes without a code.

- **Settings** as every provider lists them: `SMTP_HOST`, `SMTP_PORT` (587 by default), `SMTP_USERNAME`,
  `SMTP_PASSWORD` and `MAIL_FROM`. User name and password may both be missing, for a mail server that knows the Server
  by its address. Port 465 speaks TLS from the start, every other port has to switch to it before anything is sent.
  Only `SMTP_TLS=none` sends without, for a mail server in the same private network; the Server warns about it when it
  starts. It refuses to start with half of the settings, and never logs the password.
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
