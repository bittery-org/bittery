import { createFileRoute } from "@tanstack/react-router";
import { legalRoute } from "../../site/pages";

export const Route = createFileRoute("/de/datenschutz")(
	legalRoute("privacy", "de"),
);
