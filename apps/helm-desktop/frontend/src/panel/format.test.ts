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
    expect(formatSize({ is_dir: true, size: 4096, dir_size_computed: false } as never)).toBe("—");
    expect(formatBytes(248 * 1024)).toBe("248 KB");
  });

  // UX-04: Space (select.toggle_size) computes a folder's recursive size;
  // the Size column must show it once core marks it computed.
  it("shows a computed directory size", () => {
    expect(formatSize({ is_dir: true, size: 248 * 1024, dir_size_computed: true } as never)).toBe("248 KB");
    expect(formatSize({ is_dir: false, size: 3, dir_size_computed: false } as never)).toBe("3 B");
  });
});
