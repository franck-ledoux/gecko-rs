/** How the console reads the line it completes and explains. */

import { describe, expect, it } from "vitest";
import {
  calledHere,
  commonPrefix,
  completionChunk,
  described,
  wordAt,
} from "../../src/completion";

describe("the word at the cursor", () => {
  it("is a table and what to go on from", () => {
    expect(wordAt("gecko.sh")).toEqual({
      path: "gecko",
      prefix: "sh",
      word: "gecko.sh",
    });
    expect(wordAt("local n = gecko.")).toEqual({
      path: "gecko",
      prefix: "",
      word: "gecko.",
    });
    expect(wordAt("pri")).toEqual({ path: "", prefix: "pri", word: "pri" });
    expect(wordAt("x = string.fo")).toEqual({
      path: "string",
      prefix: "fo",
      word: "string.fo",
    });
  });
  it("is nothing after a space, a bracket or a number", () => {
    expect(wordAt("gecko.mesh{ ")).toBeNull();
    expect(wordAt("")).toBeNull();
    expect(wordAt("x = 1.5")).toBeNull();
    expect(wordAt("a..b")).toBeNull();
  });
});

describe("the names they share", () => {
  it("is the longest start of all of them", () => {
    expect(commonPrefix(["show_sheet", "show_sheets_of"])).toBe("show_sheet");
    expect(commonPrefix(["show_sheet", "show_chord"])).toBe("show_");
    expect(commonPrefix(["mesh"])).toBe("mesh");
    expect(commonPrefix([])).toBe("");
  });
});

describe("the function the cursor is about", () => {
  it("is the one just typed", () => {
    expect(calledHere("gecko.show_sheet")).toBe("show_sheet");
  });
  it("is the call still open round the cursor", () => {
    expect(calledHere("gecko.show_sheet(12, { mode = ")).toBe("show_sheet");
    expect(calledHere("gecko.mesh{ segments = ")).toBe("mesh");
    expect(calledHere('gecko.group("a", { gecko.blocks()[1].id, ')).toBe(
      "group",
    );
  });
  it("is none once the call is closed, or outside gecko", () => {
    expect(calledHere("gecko.mesh{ segments = 4 } ")).toBeNull();
    expect(calledHere("print(")).toBeNull();
  });
});

describe("what gecko.help says", () => {
  it("is the call, what it does and its page", () => {
    expect(
      described(
        "gecko.split_sheet(edge, at)\nCut the sheet in two.\nhttps://example.org/sheets/#cutting",
      ),
    ).toEqual({
      call: "gecko.split_sheet(edge, at)",
      what: "Cut the sheet in two.",
      link: "https://example.org/sheets/#cutting",
    });
    expect(described("no such thing")).toBeNull();
  });
});

describe("the Lua that lists names", () => {
  it("quotes both words as Lua strings", () => {
    const chunk = completionChunk("gecko", "sh");
    expect(chunk.endsWith('end)("gecko", "sh")')).toBe(true);
  });
});
