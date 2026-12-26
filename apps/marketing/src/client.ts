// Runs in the browser. The pages are finished HTML, so there is nothing to hydrate: this only adds what moves.
import { maybe } from "./scripts/site";
import "./site/styles";

if (maybe("#opening-stage")) import("./scripts/home");
if (maybe("#trip, #match-button")) import("./scripts/pages");
if (maybe("#query, #text")) import("./scripts/docs");
