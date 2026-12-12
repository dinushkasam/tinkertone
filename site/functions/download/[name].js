// GET or HEAD /download/<name>: a package from the bucket.
// - <prefix>-<package>, such as tinkertone-linux-x86_64.tar.gz, redirects to the newest
//   version's package, so the links on the download page and in the app never go stale.
// - <prefix>-v<version>-<package> is that version's package, with Range for resuming.
// The prefix is tinkertone, or audio-synth, the name before the rename: both kinds of link
// take either, and the newest version's package is under whichever name it was released.
// - Any other name, such as index.html (the download page, which every page links to), is
//   the site's own file: on Pages a Function shadows a static file at its path (#281).
import { PREFIXES, parsePackage, stablePackage } from "../../lib/release.js";

const TYPES = [
  [".tar.gz", "application/gzip"],
  [".flatpak", "application/vnd.flatpak"],
  [".zip", "application/zip"],
];

export async function onRequest({ request, env, params, next }) {
  const name = params.name;
  const newest = stablePackage(name);
  if (!newest && !parsePackage(name)) return next();
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response("Only GET and HEAD.\n", {
      status: 405,
      headers: { allow: "GET, HEAD", "cache-control": "no-store" },
    });
  }
  if (newest) {
    const latest = await env.DOWNLOADS.get("latest.json");
    if (!latest) return notFound();
    const { version } = await latest.json();
    for (const prefix of PREFIXES) {
      const file = `${prefix}-v${version}-${newest}`;
      if (!(await env.DOWNLOADS.head(file))) continue;
      const url = new URL(`/download/${file}`, request.url);
      return new Response(null, {
        status: 302,
        headers: { location: url.href, "cache-control": "no-store" },
      });
    }
    return notFound();
  }

  const head = await env.DOWNLOADS.head(name);
  if (!head) return notFound();
  const headers = new Headers({
    "content-type": TYPES.find(([ext]) => name.endsWith(ext))[1],
    "content-disposition": `attachment; filename="${name}"`,
    "accept-ranges": "bytes",
    etag: head.httpEtag,
    "last-modified": head.uploaded.toUTCString(),
  });
  const range = byteRange(request.headers.get("range"), head.size);
  if (range === "unsatisfiable") {
    return new Response(null, {
      status: 416,
      headers: { "content-range": `bytes */${head.size}`, "cache-control": "no-store" },
    });
  }
  headers.set("content-length", range ? range.length : head.size);
  if (range) headers.set("content-range", `bytes ${range.offset}-${range.offset + range.length - 1}/${head.size}`);
  if (request.method === "HEAD") return new Response(null, { status: range ? 206 : 200, headers });

  const object = await env.DOWNLOADS.get(name, range ? { range } : {});
  if (!object) return notFound();
  return new Response(object.body, { status: range ? 206 : 200, headers });
}

// The Range header's one range as { offset, length } within size, "unsatisfiable", or null to
// send the whole file: for no header, one it can't read, or several ranges (RFC 9110 §14.2).
function byteRange(header, size) {
  const match = /^bytes=(\d*)-(\d*)$/.exec(header ?? "");
  if (!match || match[1] + match[2] === "") return null;
  const [first, last] = [match[1], match[2]];
  if (first === "") {
    const length = Math.min(Number(last), size);
    return length > 0 ? { offset: size - length, length } : "unsatisfiable";
  }
  const offset = Number(first);
  if (last !== "" && Number(last) < offset) return null;
  if (offset >= size) return "unsatisfiable";
  const end = last === "" ? size - 1 : Math.min(Number(last), size - 1);
  return { offset, length: end - offset + 1 };
}

// An error is never kept by a browser or the edge: the zone's browser-cache setting would
// otherwise give it max-age=14400, so a stable link opened just before a release kept its 404
// for hours after the release was there.
function notFound() {
  return new Response("No such download.\n", { status: 404, headers: { "cache-control": "no-store" } });
}
