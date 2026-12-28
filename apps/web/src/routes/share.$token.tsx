import { useServerSendsMail } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { getServerUrl } from "@/lib/auth-server";
import { shareLinkApi } from "@/lib/share-link";
import { SharedLink } from "@/lib/share-recipient";

export const Route = createFileRoute("/share/$token")({
	component: Recipient,
	head: () => ({ meta: [{ title: m.share_page_meta_title() }] }),
});

function Recipient() {
	const { token } = Route.useParams();
	const sendsMail = useServerSendsMail(shareLinkApi, getServerUrl());
	return <SharedLink token={token} sendsMail={sendsMail} />;
}
