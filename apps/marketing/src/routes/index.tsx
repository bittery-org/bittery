import { createFileRoute } from "@tanstack/react-router";
import { pageRoute } from "../site/pages";

export const Route = createFileRoute("/")(pageRoute("home", "en"));
