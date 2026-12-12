// Checks every link in the built site (book/), offline: each href and src that stays on the
// site, relative or as an address on it, must name a file the build wrote, or a path a
// Function answers to GET (under /download/, only a package's name), and each #anchor an id
// in the page it points into, each resolved as a browser would, against the page's <base>.
// The Learn pages link nothing off the site, of any scheme. The start page, every page
// SUMMARY.md lists and every page the Learn panel's script links must be built.
//
//   node scripts/check-links.mjs [book] [functions] [summary]
//
// Prints each broken link and exits 1, or prints how many it checked.

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { parsePackage, stablePackage } from "../lib/release.js";

/// Every file under `dir`, as paths from it with `/` between their parts.
function files(dir) {
  return readdirSync(dir, { recursive: true })
    .filter((name) => statSync(join(dir, name)).isFile())
    .map((name) => name.split(sep).join("/"));
}

/// The paths the Functions answer to GET (`onRequest` or `onRequestGet`), as patterns:
/// `functions/download/[name].js` answers `/download/<one part>`, `[[rest]]` any number of parts.
function routes(functions) {
  if (!existsSync(functions)) return [];
  return files(functions)
    .filter((name) => /\.(js|mjs|ts)$/.test(name) && !name.split("/").pop().startsWith("_"))
    .filter((name) =>
      /\bexport\s+(?:async\s+function|function|const|let)\s+onRequest(?:Get)?\b/.test(
        readFileSync(join(functions, name), "utf8"),
      ),
    )
    .map((name) => {
      const parts = name.replace(/\.(js|mjs|ts)$/, "").split("/");
      if (parts.at(-1) === "index") parts.pop();
      const pattern = parts
        .map((part) =>
          /^\[\[.+\]\]$/.test(part)
            ? ".*"
            : /^\[.+\]$/.test(part)
              ? "[^/]+"
              : part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"),
        )
        .join("/");
      return new RegExp(`^/${pattern}/?$`);
    });
}

const decode = (text) =>
  text
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&amp;/g, "&");

/// The ids a page's elements have, `name`d anchors included.
function ids(html) {
  return new Set([...html.matchAll(/\s(?:id|name)="([^"]*)"/g)].map((m) => decode(m[1])));
}

/// The site's addresses, its own first (`update::SITE` in the app), then the Pages address it
/// was at before, which answers too: links to either are links within the site.
const SITES = ["https://tinkertone.moonlitmedow.com", "https://audio-synth.pages.dev"];
const SITE = SITES[0];

/// The pages `summary` (SUMMARY.md) lists, as the build names them.
function listed(summary) {
  if (!existsSync(summary)) return [];
  return [...readFileSync(summary, "utf8").matchAll(/\]\(([^)#]+\.md)\)/g)].map((m) =>
    m[1].replace(/\.md$/, ".html"),
  );
}

/// The broken links in the built site at `book`, whose Functions are in `functions` and
/// whose contents are `summary`, and how many links were checked. A page missing from the
/// build counts as broken: the start page, and each page the contents list.
export function check(book, functions, summary) {
  const pages = existsSync(book) ? files(book) : [];
  const known = new Set(pages);
  const answered = routes(functions);
  const anchors = new Map();
  const idsOf = (page) => {
    if (!anchors.has(page)) anchors.set(page, ids(readFileSync(join(book, page), "utf8")));
    return anchors.get(page);
  };
  const broken = [];
  for (const page of new Set(["index.html", ...listed(summary)])) {
    if (!known.has(page)) broken.push(`${page} wasn't built`);
  }
  let checked = 0;
  const origins = new Set(SITES.map((site) => new URL(site).origin));
  // The Learn panel's links (theme/toc.js.hbs) are made by its script, from the pages it
  // lists: each must be built.
  for (const script of pages.filter((name) => /^toc(-[0-9a-f]+)?\.js$/.test(name))) {
    const source = readFileSync(join(book, script), "utf8");
    for (const [, path] of source.matchAll(/\bpath: '([^']*)'/g)) {
      checked += 1;
      const page = decode(path).replace(/\.md$/, ".html");
      if (!known.has(page)) broken.push(`${script}: the Learn panel's ${page} wasn't built`);
    }
  }
  for (const page of pages.filter((name) => name.endsWith(".html"))) {
    const html = readFileSync(join(book, page), "utf8");
    // Links resolve against the page's <base>, itself resolved against the page: the 404
    // page's is the root.
    const address = new URL(page, `${SITE}/`);
    const href = html.match(/<base\s+href="([^"]*)"/)?.[1];
    const base = href === undefined ? address : new URL(decode(href), address);
    const learn = page.startsWith("learn/");
    for (const [, attribute, raw] of html.matchAll(/\s(href|src)="([^"]*)"/g)) {
      const link = decode(raw);
      checked += 1;
      let url;
      try {
        url = new URL(link, base);
      } catch {
        broken.push(`${page}: ${attribute} ${link} isn't an address`);
        continue;
      }
      if (!origins.has(url.origin)) {
        if (learn) broken.push(`${page}: ${link} leaves the site`);
        continue;
      }
      const target = decodeURIComponent(url.pathname).replace(/^\//, "");
      let file = target;
      if (file === "" || file.endsWith("/")) file += "index.html";
      if (!known.has(file) && known.has(`${file}/index.html`)) file = `${file}/index.html`;
      if (!known.has(file)) {
        // Not a file: a path one of the Functions answers, or nothing. The download Function
        // answers only a package's name and hands any other to the site's files.
        const name = target.startsWith("download/") ? target.slice("download/".length) : null;
        const ours = name === null || stablePackage(name) || parsePackage(name);
        if (!ours || !answered.some((route) => route.test(`/${target}`))) {
          broken.push(`${page}: ${attribute} ${link} names no file`);
        }
        continue;
      }
      const fragment = decodeURIComponent(url.hash.replace(/^#/, ""));
      if (fragment && file.endsWith(".html") && !idsOf(file).has(fragment)) {
        broken.push(`${page}: ${link} has no #${fragment} in ${file}`);
      }
    }
  }
  return { broken, checked };
}

if (resolve(fileURLToPath(import.meta.url)) === resolve(process.argv[1] ?? "")) {
  const here = dirname(fileURLToPath(import.meta.url));
  const book = resolve(process.argv[2] ?? join(here, "../book"));
  const functions = resolve(process.argv[3] ?? join(here, "../functions"));
  const summary = resolve(process.argv[4] ?? join(here, "../src/SUMMARY.md"));
  if (!existsSync(book)) {
    console.error(`No built site at ${relative(process.cwd(), book)}: run mdbook build first.`);
    process.exit(1);
  }
  const { broken, checked } = check(book, functions, summary);
  for (const line of broken) console.error(line);
  if (broken.length > 0) {
    console.error(`${broken.length} broken of ${checked} links.`);
    process.exit(1);
  }
  console.log(`All ${checked} links resolve.`);
}
