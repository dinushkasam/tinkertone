import { describe, expect, it } from "vitest";
import { neighbours } from "../src/learn-nav.js";

// The Learn panel's list as theme/toc.js.hbs writes it, with a second part of lessons
// (Songwriting) between First music and Words, as the site will have.
const ENTRIES = [
  { name: "TinkerTone", path: "index.md" },
  { name: "Download", path: "download/index.md" },
  { name: "Privacy", path: "privacy.md" },
  { name: "Learn", path: "learn/index.md" },
  { part: "First music" },
  { name: "Beat and tempo", path: "learn/beat-and-tempo/index.md" },
  { name: "Bars and counting", path: "learn/bars-and-counting/index.md" },
  { name: "Your first loop", path: "learn/your-first-loop/index.md" },
  { part: "Songwriting" },
  { name: "Keys", path: "learn/keys/index.md" },
  { name: "Chords", path: "learn/chords/index.md" },
  { name: "Melody over chords", path: "learn/melody-over-chords/index.md" },
  { part: "Words" },
  { name: "Glossary", path: "learn/glossary.md" },
];

const names = (path) => {
  const around = neighbours(ENTRIES, path);
  return around && [around.previous?.name ?? null, around.next?.name ?? null];
};

describe("a lesson's previous and next", () => {
  it("stay within its part", () => {
    expect(names("learn/bars-and-counting/index.md")).toEqual(["Beat and tempo", "Your first loop"]);
    expect(names("learn/chords/index.md")).toEqual(["Keys", "Melody over chords"]);
  });

  it("stop at the edges of the first part", () => {
    // Not back to the Learn start page, and not on into Songwriting.
    expect(names("learn/beat-and-tempo/index.md")).toEqual([null, "Bars and counting"]);
    expect(names("learn/your-first-loop/index.md")).toEqual(["Bars and counting", null]);
  });

  it("stop at the edges of a later part", () => {
    expect(names("learn/keys/index.md")).toEqual([null, "Chords"]);
    expect(names("learn/melody-over-chords/index.md")).toEqual(["Chords", null]);
  });

  it("are neither for the only page of a part", () => {
    expect(names("learn/glossary.md")).toEqual([null, null]);
  });

  it("don't exist for a page in no part, or not listed", () => {
    expect(names("learn/index.md")).toBeNull();
    expect(names("privacy.md")).toBeNull();
    expect(names("index.md")).toBeNull();
    expect(names("404.md")).toBeNull();
  });
});
