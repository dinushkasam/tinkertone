// A lesson's previous and next page, within its own part of SUMMARY.md (design §12, Site).
// mdBook's own previous and next run across the whole book, part titles and all, so the
// first lesson of a part would link back to the page before it, and the last on to the next
// part's first. This module puts named links at the end of a page in a part, and ← and →
// (book.js) follow them.

/// The pages before and after `path` in its part, each `null` at the part's edge, or `null`
/// for a page in no part. `entries` is the Learn panel's list (theme/toc.js.hbs), in
/// SUMMARY.md's order: `{ part }` for each part's title and `{ name, path }` for each page.
export function neighbours(entries, path) {
  const at = entries.findIndex((entry) => entry.path === path);
  if (at < 0) return null;
  let start = at;
  while (start > 0 && entries[start - 1].part === undefined) start -= 1;
  // The pages before the first part are in none.
  if (start === 0) return null;
  let end = at;
  while (end + 1 < entries.length && entries[end + 1].part === undefined) end += 1;
  return {
    previous: at > start ? entries[at - 1] : null,
    next: at < end ? entries[at + 1] : null,
  };
}

// On a page (not in the tests), fill the page's lesson links. The names come HTML-escaped
// from the template, as the panel's do.
if (typeof document !== "undefined" && typeof learnPanel !== "undefined") {
  const nav = document.querySelector(".lesson-nav");
  const around = nav && neighbours(learnPanel, document.documentElement.dataset.path);
  if (around) {
    const href = (entry) => path_to_root + entry.path.replace(/\.md$/, ".html");
    let html = "";
    if (around.previous) {
      html +=
        `<a rel="prev" class="nav-chapters previous" href="${href(around.previous)}">` +
        `<span aria-hidden="true">← </span>Previous: ${around.previous.name}</a>`;
    }
    if (around.next) {
      html +=
        `<a rel="next" class="nav-chapters next" href="${href(around.next)}">` +
        `Next: ${around.next.name}<span aria-hidden="true"> →</span></a>`;
    }
    nav.innerHTML = html;
  }
}
