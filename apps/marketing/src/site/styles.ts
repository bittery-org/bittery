import geistMono from "../fonts/geist-mono.woff2?url";
import inter from "../fonts/inter.woff2?url";
import excerpts from "../styles/excerpts.css?url";
import home from "../styles/home.css?url";
import pages from "../styles/pages.css?url";
import site from "../styles/site.css?url";

/** The files that a page links to. `client.ts` imports them as well, because only its build puts them into `public`. */
export const ASSETS = { inter, geistMono, excerpts, home, pages, site };
