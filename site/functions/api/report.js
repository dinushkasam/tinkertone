// POST /api/report: a feedback or crash report from the app (design §12, Site). It is kept
// in D1, answered, and then opened as an issue in the repository.
const MAX_BYTES = 32 * 1024;
const PER_HOUR = 10;
const VERSION = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;
const EMAIL = /^[^\s@]+@[^\s@]+$/;
const FIELDS = {
  feedback: ["kind", "version", "os", "message", "email"],
  crash: ["kind", "version", "os", "message", "backtrace"],
};

// The two statements that keep the limit per address. Reserving a slot is one write, which
// adds the address only while it has fewer than PER_HOUR in the last hour, so a burst of
// requests that arrive together can't all read a count under the limit and all go in.
export const CLEANUP = "DELETE FROM report_senders WHERE at <= ?";
export const RESERVE = `INSERT INTO report_senders (ip, at) SELECT ?1, ?2
  WHERE (SELECT count(*) FROM report_senders WHERE ip = ?1 AND at > ?3) < ?4`;

export async function onRequestPost({ request, env, waitUntil }) {
  // Only JSON: a web page can post text/plain across sites without asking, but a browser
  // asks first before it posts JSON there, and this site never says yes.
  const type = request.headers.get("content-type") ?? "";
  if (type.split(";")[0].trim().toLowerCase() !== "application/json") {
    return plain(415, "A report must be sent as application/json.");
  }

  // Every request counts, so a flood of bad ones is limited too.
  const ip = request.headers.get("cf-connecting-ip") ?? "unknown";
  const now = Math.floor(Date.now() / 1000);
  const db = env.REPORTS;
  const [, reserved] = await db.batch([
    db.prepare(CLEANUP).bind(now - 3600),
    db.prepare(RESERVE).bind(ip, now, now - 3600, PER_HOUR),
  ]);
  if (reserved.meta.changes === 0) {
    return plain(429, "Too many reports from your address. Try again in an hour.");
  }

  const text = await readCapped(request);
  if (text === null) return plain(413, `A report can be at most ${MAX_BYTES} bytes.`);
  let report;
  try {
    report = JSON.parse(text);
  } catch {
    return plain(400, "The report isn't JSON.");
  }
  const problem = check(report);
  if (problem) return plain(400, problem);

  const id = await db
    .prepare(
      "INSERT INTO reports (kind, version, os, message, email, backtrace) VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(report.kind, report.version, report.os, report.message, report.email ?? null, report.backtrace ?? null)
    .first("id");
  // The app never waits on GitHub; a report it fails to reach stays in D1 without an issue.
  if (env.REPORTS_GITHUB_TOKEN) waitUntil(openIssue(env, id, report));
  return new Response(null, { status: 201, headers: { "cache-control": "no-store" } });
}

// The body as text, or null past MAX_BYTES, without reading more than that.
async function readCapped(request) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request.body ?? []) {
    size += chunk.byteLength;
    if (size > MAX_BYTES) return null;
    chunks.push(chunk);
  }
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.byteLength;
  }
  return new TextDecoder().decode(bytes);
}

// What is wrong with the report, in a plain sentence, or null.
export function check(report) {
  if (typeof report !== "object" || report === null || Array.isArray(report)) {
    return "The report must be a JSON object.";
  }
  if (!Object.hasOwn(FIELDS, report.kind)) return "kind must be feedback or crash.";
  const fields = FIELDS[report.kind];
  const extra = Object.keys(report).find((key) => !fields.includes(key));
  if (extra) return `A ${report.kind} report can't have ${extra}.`;
  if (typeof report.version !== "string" || !VERSION.test(report.version)) {
    return "version must be the app's version, such as 0.2.0.";
  }
  if (!isText(report.os, 200)) return "os must be text of 1 to 200 characters.";
  if (!isText(report.message)) return "message must be text, not empty.";
  if (report.email !== undefined && (!isText(report.email, 254) || !EMAIL.test(report.email))) {
    return "email must be an email address.";
  }
  if (report.backtrace !== undefined && typeof report.backtrace !== "string") {
    return "backtrace must be text.";
  }
  return null;
}

// Text, not blank, of at most `max` characters, counted as code points as the app counts
// them: an emoji is one, not the two UTF-16 units of `length`.
function isText(value, max = Infinity) {
  return typeof value === "string" && value.trim() !== "" && (max === Infinity || [...value].length <= max);
}

function plain(status, reason) {
  return new Response(`${reason}\n`, {
    status,
    headers: { "content-type": "text/plain; charset=utf-8", "cache-control": "no-store" },
  });
}

async function openIssue(env, id, report) {
  try {
    const response = await fetch(`https://api.github.com/repos/${env.REPORTS_REPO}/issues`, {
      method: "POST",
      headers: {
        accept: "application/vnd.github+json",
        authorization: `Bearer ${env.REPORTS_GITHUB_TOKEN}`,
        "user-agent": "tinkertone-reports",
        "x-github-api-version": "2022-11-28",
      },
      body: JSON.stringify(issue(id, report)),
    });
    if (!response.ok) throw new Error(`GitHub answered ${response.status}: ${await response.text()}`);
    const { number } = await response.json();
    await env.REPORTS.prepare("UPDATE reports SET issue = ? WHERE id = ?").bind(number, id).run();
  } catch (error) {
    console.error(`Report ${id} opened no issue: ${error}`);
  }
}

// The issue for a report. The sender's text goes in code blocks and a plain title, so its
// mentions, links, images and HTML do nothing on GitHub.
export function issue(id, report) {
  const label = report.kind === "crash" ? "Crash" : "Feedback";
  const lines = [`Report ${id}, from version ${report.version}.`, "", "OS:", fence(report.os)];
  if (report.email) lines.push("", "Email:", fence(report.email));
  lines.push("", "Message:", fence(report.message));
  if (report.backtrace) lines.push("", "Backtrace:", fence(report.backtrace));
  return { title: `${label}: ${titleText(report.message)}`, body: lines.join("\n"), labels: [report.kind] };
}

// A fence longer than any run of backticks in the text, so the text can't close it.
export function fence(text) {
  const longest = Math.max(0, ...(text.match(/`+/g) ?? []).map((run) => run.length));
  const marks = "`".repeat(Math.max(3, longest + 1));
  return `${marks}text\n${text}\n${marks}`;
}

// The first line, kept to letters, digits and plain punctuation, and cut to 60 characters.
export function titleText(message) {
  const line = message.trim().split("\n")[0];
  const plainText = line.replace(/[^\p{L}\p{N} .,:;'"?=+/-]+/gu, " ").replace(/\s+/g, " ").trim();
  return plainText.length > 60 ? `${plainText.slice(0, 59).trimEnd()}…` : plainText || "(no text)";
}
