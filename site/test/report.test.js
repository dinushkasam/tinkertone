import { createPagesEventContext, waitOnExecutionContext } from "cloudflare:test";
import { env } from "cloudflare:workers";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CLEANUP, RESERVE, fence, issue, onRequestPost, titleText } from "../functions/api/report.js";

const FEEDBACK = { kind: "feedback", version: "0.2.0", os: "Linux 6.8", message: "Love it.\nMore drums?" };
const CRASH = {
  kind: "crash",
  version: "0.2.0",
  os: "Windows 11",
  message: "index out of bounds: the len is 3 but the index is 5",
  backtrace: "0: synth_app::main\n   at crates/synth-app/src/main.rs:12:5",
};

let ip = 0;
let github;

// Each test sends from its own address, so the limit per address doesn't carry over.
beforeEach(() => {
  ip += 1;
  github = vi.spyOn(globalThis, "fetch").mockResolvedValue(Response.json({ number: 42 }, { status: 201 }));
});
afterEach(() => vi.restoreAllMocks());

async function send(body, { from = `192.0.2.${ip}`, type = "application/json" } = {}) {
  const headers = { "cf-connecting-ip": from };
  if (type !== null) headers["content-type"] = type;
  const request = new Request("https://site/api/report", {
    method: "POST",
    headers,
    body: typeof body === "string" || body instanceof ReadableStream ? body : JSON.stringify(body),
  });
  const context = createPagesEventContext({ request });
  const response = await onRequestPost(context);
  await waitOnExecutionContext(context);
  return response;
}

const rows = async () => (await env.REPORTS.prepare("SELECT * FROM reports ORDER BY id").all()).results;
const slots = (from) =>
  env.REPORTS.prepare("SELECT count(*) AS n FROM report_senders WHERE ip = ?").bind(from).first("n");

describe("POST /api/report", () => {
  it("keeps feedback and opens an issue for it", async () => {
    const before = (await rows()).length;
    const response = await send({ ...FEEDBACK, email: "ana@example.com" });
    expect(response.status).toBe(201);
    expect(response.headers.get("cache-control")).toBe("no-store");
    const row = (await rows()).at(-1);
    expect((await rows()).length).toBe(before + 1);
    expect(row).toMatchObject({ ...FEEDBACK, email: "ana@example.com", backtrace: null, issue: 42 });
    expect(row.received).toMatch(/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);

    expect(github).toHaveBeenCalledOnce();
    const [url, init] = github.mock.calls[0];
    expect(url).toBe("https://api.github.com/repos/dinushkasam/audio-synth/issues");
    expect(init.headers.authorization).toBe("Bearer test-token");
    const sent = JSON.parse(init.body);
    expect(sent.labels).toEqual(["feedback"]);
    expect(sent.title).toBe("Feedback: Love it.");
    expect(sent.body).toContain("ana@example.com");
  });

  it("keeps a crash report with its backtrace", async () => {
    expect((await send(CRASH)).status).toBe(201);
    expect((await rows()).at(-1)).toMatchObject({ ...CRASH, email: null, issue: 42 });
    expect(JSON.parse(github.mock.calls[0][1].body).labels).toEqual(["crash"]);
  });

  it("keeps a report GitHub refuses, without an issue", async () => {
    github.mockResolvedValue(new Response("Bad credentials", { status: 401 }));
    expect((await send(FEEDBACK)).status).toBe(201);
    expect((await rows()).at(-1)).toMatchObject({ ...FEEDBACK, issue: null });

    github.mockRejectedValue(new Error("network down"));
    expect((await send(CRASH)).status).toBe(201);
    expect((await rows()).at(-1)).toMatchObject({ ...CRASH, issue: null });
  });

  it("refuses a malformed report with a plain reason, and keeps nothing", async () => {
    const before = (await rows()).length;
    for (const [body, reason] of [
      ["{", "The report isn't JSON."],
      [[], "The report must be a JSON object."],
      [{ ...FEEDBACK, kind: "bug" }, "kind must be feedback or crash."],
      [{ ...FEEDBACK, kind: "__proto__" }, "kind must be feedback or crash."],
      [{ ...FEEDBACK, song: "x" }, "A feedback report can't have song."],
      [{ ...FEEDBACK, backtrace: "x" }, "A feedback report can't have backtrace."],
      [{ ...CRASH, email: "ana@example.com" }, "A crash report can't have email."],
      [{ ...FEEDBACK, version: "v0.2.0" }, "version must be the app's version, such as 0.2.0."],
      [{ ...FEEDBACK, version: 2 }, "version must be the app's version, such as 0.2.0."],
      [{ ...FEEDBACK, os: "" }, "os must be text of 1 to 200 characters."],
      [{ ...FEEDBACK, os: "x".repeat(201) }, "os must be text of 1 to 200 characters."],
      [{ ...FEEDBACK, message: "  " }, "message must be text, not empty."],
      [{ ...FEEDBACK, message: undefined }, "message must be text, not empty."],
      [{ ...FEEDBACK, email: "ana" }, "email must be an email address."],
      [{ ...FEEDBACK, email: `${"😀".repeat(250)}@x.io` }, "email must be an email address."],
      [{ ...CRASH, backtrace: 5 }, "backtrace must be text."],
    ]) {
      const response = await send(body, { from: `198.51.100.${(ip += 1)}` });
      expect(response.status, reason).toBe(400);
      expect(response.headers.get("cache-control"), reason).toBe("no-store");
      expect(await response.text()).toBe(`${reason}\n`);
    }
    expect((await rows()).length).toBe(before);
    expect(github).not.toHaveBeenCalled();
  });

  it("counts an email address's length in characters, as the app does", async () => {
    // 254 characters, but 504 UTF-16 units.
    const email = `${"😀".repeat(250)}@x.i`;
    expect([...email].length).toBe(254);
    const response = await send({ ...FEEDBACK, email });
    expect(response.status).toBe(201);
    expect((await rows()).at(-1)).toMatchObject({ email });
  });

  it("refuses a report too big to read", async () => {
    const before = (await rows()).length;
    const big = { ...FEEDBACK, message: "x".repeat(32 * 1024) };
    expect((await send(big)).status).toBe(413);
    // A sender that doesn't say how big is cut off as it reads.
    const stream = new Blob([JSON.stringify(big)]).stream();
    const response = await send(stream);
    expect(response.status).toBe(413);
    expect(response.headers.get("cache-control")).toBe("no-store");
    expect(await response.text()).toBe("A report can be at most 32768 bytes.\n");
    expect((await rows()).length).toBe(before);
  });

  it("takes a report just under the cap", async () => {
    const message = "x".repeat(32 * 1024 - JSON.stringify({ ...FEEDBACK, message: "" }).length);
    expect((await send({ ...FEEDBACK, message })).status).toBe(201);
  });

  it("takes ten reports an hour from an address", async () => {
    for (let i = 0; i < 10; i++) expect((await send(FEEDBACK)).status).toBe(201);
    const response = await send(FEEDBACK);
    expect(response.status).toBe(429);
    expect(response.headers.get("cache-control")).toBe("no-store");
    expect(await response.text()).toBe("Too many reports from your address. Try again in an hour.\n");
    expect((await send(FEEDBACK, { from: "203.0.113.1" })).status).toBe(201);
  });

  it("refuses the 11th report with the count already at the limit, and takes no slot", async () => {
    const from = "203.0.113.20";
    const now = Math.floor(Date.now() / 1000);
    for (let i = 0; i < 10; i++) {
      await env.REPORTS.prepare("INSERT INTO report_senders (ip, at) VALUES (?, ?)").bind(from, now - i).run();
    }
    const before = (await rows()).length;
    expect((await send(FEEDBACK, { from })).status).toBe(429);
    expect(await slots(from)).toBe(10);
    expect((await rows()).length).toBe(before);
  });

  it("lets only ten of a burst from one address in", async () => {
    const from = "203.0.113.21";
    const answers = await Promise.all(Array.from({ length: 15 }, () => send(FEEDBACK, { from })));
    const statuses = answers.map((response) => response.status).sort();
    expect(statuses).toEqual([...Array(10).fill(201), ...Array(5).fill(429)]);
    expect(await slots(from)).toBe(10);
  });

  it("takes only JSON, before it reads the body or takes a slot", async () => {
    const before = (await rows()).length;
    const json = JSON.stringify(FEEDBACK);
    for (const [label, body, type] of [
      ["text/plain", json, "text/plain"],
      ["a form", json, "application/x-www-form-urlencoded"],
      ["multipart", json, "multipart/form-data; boundary=x"],
      ["no type", new Blob([json]).stream(), null],
      ["JSON's name inside another", json, "text/plain; x=application/json"],
    ]) {
      const from = `198.18.0.${(ip += 1)}`;
      const response = await send(body, { from, type });
      expect(response.status, label).toBe(415);
      expect(response.headers.get("cache-control"), label).toBe("no-store");
      expect(await response.text(), label).toBe("A report must be sent as application/json.\n");
      expect(await slots(from), label).toBe(0);
    }
    expect((await rows()).length).toBe(before);
    expect(github).not.toHaveBeenCalled();

    for (const type of ["application/json; charset=utf-8", "Application/JSON"]) {
      expect((await send(FEEDBACK, { from: `198.18.1.${(ip += 1)}`, type })).status, type).toBe(201);
    }
  });

  it("keeps the limit's queries on indexes", async () => {
    const plan = async (sql, ...values) =>
      (await env.REPORTS.prepare(`EXPLAIN QUERY PLAN ${sql}`).bind(...values).all()).results
        .map((step) => step.detail)
        .join("\n");
    expect(await plan(CLEANUP, 0)).toMatch(/USING (COVERING )?INDEX report_senders_at \(at<\?\)/);
    expect(await plan(RESERVE, "x", 0, 0, 10)).toMatch(/USING COVERING INDEX report_senders_ip_at \(ip=\? AND at>\?\)/);
  });

  it("forgets an address after an hour", async () => {
    const hourAgo = Math.floor(Date.now() / 1000) - 3600;
    await env.REPORTS.prepare("INSERT INTO report_senders (ip, at) VALUES ('203.0.113.9', ?)").bind(hourAgo).run();
    await send(FEEDBACK);
    const left = await env.REPORTS.prepare("SELECT count(*) AS n FROM report_senders WHERE ip = '203.0.113.9'").first("n");
    expect(left).toBe(0);
  });
});

describe("the issue", () => {
  it("fences the sender's text so it can't break out", () => {
    const text = "```\n@everyone ![x](https://evil) <img src=x> ````";
    const fenced = fence(text);
    expect(fenced).toBe(`\`\`\`\`\`text\n${text}\n\`\`\`\`\``);
    expect(fence("plain")).toBe("```text\nplain\n```");
  });

  it("puts every field of the sender in a code block", () => {
    const { body } = issue(7, { ...FEEDBACK, os: "@os", email: "@ana <b>", message: "[link](x)" });
    expect(body).toBe(
      [
        "Report 7, from version 0.2.0.",
        "",
        "OS:",
        "```text\n@os\n```",
        "",
        "Email:",
        "```text\n@ana <b>\n```",
        "",
        "Message:",
        "```text\n[link](x)\n```",
      ].join("\n"),
    );
  });

  it("has a plain title", () => {
    expect(titleText("Hi @octocat, see **this** [x](y) #12 `code`\nsecond line")).toBe("Hi octocat, see this x y 12 code");
    expect(titleText("é".repeat(80))).toBe(`${"é".repeat(59)}…`);
    expect(titleText("@@@")).toBe("(no text)");
    expect(issue(1, CRASH).title).toBe("Crash: index out of bounds: the len is 3 but the index is 5");
  });
});
