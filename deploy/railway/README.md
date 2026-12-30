# The template for Railway

[`template.json`](template.json) says what the template has to look like, and [`Caddyfile`](Caddyfile) is what its Caddy
runs. Railway reads neither of them: a template is made by hand in its editor. A Server test starts the configuration
with the variables of `template.json`, and `scripts/deployment-cutover.test.mjs` looks at the rest. So change the file
first, then the template.

Only Caddy is public. It takes its Caddyfile from a variable, so there is no image of our own to build.

## Make the template

`railway templates create` makes a draft from a running project, but it leaves out every fixed value, all descriptions and
the CORS rule of the bucket. Compare the draft with `template.json` afterwards.

1. In the workspace: **Templates → New Template**. Name it `Bittery`.
2. Add a **bucket** and name it `Bucket`. Add the **PostgreSQL** of Railway and name it `Postgres`.
3. Add the services `Caddy`, `Server` and `Web` from their Docker images. `X.Y.Z` is the newest release, the same
   for Server and Web.
4. Copy the variables with their descriptions, the start commands and the healthcheck paths from `template.json`.
   `CADDYFILE` gets the whole content of `Caddyfile`.
5. Turn on public networking for **Caddy** alone, over HTTP to port 8080.
6. The text of the page is [`docs/railway.md`](../../docs/railway.md).

## Before it is published

Only a real project can prove these. Make one from the unpublished template:

- [ ] It gets ready after one click, without a question.
- [ ] `BITTERY_ADDRESS` of the Server opens Bittery. The address without its last part shows the closed page.
- [ ] The first person signs up. Desktop signs in with the whole address.
- [ ] A file goes up and comes back in Web and in Desktop, and so does the picture of a Team. If Web cannot send it, look at
      **Browser access (CORS)** in the settings of the bucket: it has to allow `GET` and `PUT` from any website with the
      headers `Content-Type`, `If-None-Match` and `x-amz-checksum-sha256`. A template cannot bring that along (seen in
      December 2026), so it is a step in the guide and in `docs/railway.md`.
- [ ] The credentials of the bucket say that its URL style is virtual-hosted, as `BITTERY_STORAGE_URL_STYLE` has it.
- [ ] A share link opens in a private window.
- [ ] **The Server sees real visitors.** Sign in from two connections, for example a computer and a phone without Wi-Fi.
      **Settings → Devices** shows a different address for each, and both are the real ones.
- [ ] **A visitor cannot choose their address.** This claims another address with every request. The Server lets one visitor
      start 200 sign-ins in 15 minutes (ten times `RATE_LIMIT_LOGIN_IP`), so the last lines have to say `429`. If all of them
      say `201`, do not publish: then nobody can count the tries of one visitor. Railway says that it replaces both headers,
      and one person has reported otherwise.

      ```bash
      for i in $(seq 1 210); do
        curl -s -o /dev/null -w '%{http_code}\n' "https://$DOMAIN/api/v1/auth/login-attempts" \
          -H "X-Real-IP: 203.0.113.$i" -H "X-Forwarded-For: 203.0.113.$i" \
          -H "Bittery-Door: $BITTERY_DOOR_KEY" -H 'Content-Type: application/json' \
          -d "{\"email\":\"nobody$i@example.com\",\"clientPublicKey\":\"abcdef\",\"serverName\":\"origin:https://$DOMAIN\"}"
      done
      ```
- [ ] Change both images to another release. Accounts, files and the address stay.
- [ ] A domain of one's own at Caddy changes `BITTERY_ADDRESS`, and so does another name for the one of Railway. Railway does not
      deploy the Server again by itself. Until somebody does, it answers `SERVER_NAME_UNKNOWN` to everybody who signs up or in.
- [ ] A backup of the volume of Postgres can be made and restored. An Item that a device has saved after the backup is
      still there, and Bittery offers to save it again.

Then publish it. In `railway.md` in `apps/marketing/src/content/en/docs/self-hosting` and in `de` beside it, take out the
warning at the top and let "Open the Bittery template" lead to it. And answer the questions in the queue of the template.
Without answers Bittery gets a smaller share.

## With every release

Change the tags of Server and Web in the template. If `Caddyfile` or `template.json` changed, change the template too, and
write into the release notes what people with a project have to copy. Railway tells nobody about new Docker images.
