import { createFileRoute } from "@tanstack/react-router";
import { guideRoute } from "../../../site/pages";

export const Route = createFileRoute("/de/docs/$")(guideRoute("de"));
