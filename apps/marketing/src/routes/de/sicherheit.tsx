import { createFileRoute } from "@tanstack/react-router";
import { pageRoute } from "../../site/pages";

export const Route = createFileRoute("/de/sicherheit")(
	pageRoute("security", "de"),
);
