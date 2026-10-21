import { describe, expect, it } from "vitest";
import { formatBytes, formatTotalDuration } from "./format";

describe("format", () => {
  it("formats bytes", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(5 * 1024 ** 3)).toBe("5.0 GB");
  });
  it("formats durations", () => {
    expect(formatTotalDuration(65_000)).toBe("1 min 05 s");
    expect(formatTotalDuration(3_725_000)).toBe("1 h 02 min");
  });
});
