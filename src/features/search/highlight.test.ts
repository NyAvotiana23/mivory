import { describe, expect, it } from "vitest";
import { parseSnippet } from "./highlight";

describe("parseSnippet", () => {
  it("splits matches", () => {
    expect(parseSnippet("a \u0001foo\u0002 b")).toEqual([
      { text: "a ", match: false },
      { text: "foo", match: true },
      { text: " b", match: false },
    ]);
  });
  it("handles plain text and empty", () => {
    expect(parseSnippet("plain")).toEqual([{ text: "plain", match: false }]);
    expect(parseSnippet("")).toEqual([]);
  });
  it("tolerates an unclosed match", () => {
    expect(parseSnippet("\u0001x")).toEqual([{ text: "x", match: true }]);
  });
});
