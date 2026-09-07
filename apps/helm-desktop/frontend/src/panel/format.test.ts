import { describe, expect, it } from "vitest";
import { formatBytes, formatModified, formatSize } from "./format";

describe("listing presentation", () => {
  it("formats dates as the approved listing reads them", () => {
    const stamp = Math.floor(new Date(2026, 8, 6, 13, 22, 0).getTime() / 1000);
    expect(formatModified(stamp)).toBe("06 Sep 2026 13:22");
    expect(formatModified(null)).toBe("—");
  });

  it("keeps directory size as an em dash", () => {
    expect(formatSize({ is_dir: true, size: 4096 } as never)).toBe("—");
    expect(formatBytes(248 * 1024)).toBe("248 KB");
  });
});
