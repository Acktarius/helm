import { describe, expect, it } from "vitest";

import { confirmedPackArgs, DEFAULT_PACK_FORMAT, defaultPackName, PACK_FORMATS, packFormatOf, withPackFormat } from "./packPrompt";

const format = (id: string) => PACK_FORMATS.find((candidate) => candidate.id === id)!;

describe("pack dialog (UX-02)", () => {
  it("offers exactly the formats helm-vfs can pack", () => {
    expect(PACK_FORMATS.map((candidate) => candidate.extension)).toEqual([".zip", ".tar.gz", ".tar", ".tar.xz", ".tar.zst", ".tar.bz2", ".7z"]);
    expect(DEFAULT_PACK_FORMAT.extension).toBe(".zip");
  });

  it("names the archive after the cursor row when nothing is marked", () => {
    expect(defaultPackName({ selectedCount: 0, cursor: { name: "report.txt", is_dir: false }, folderPath: "/w/docs" })).toBe("report.zip");
    expect(defaultPackName({ selectedCount: 0, cursor: { name: "photos.2024", is_dir: true }, folderPath: "/w" })).toBe("photos.2024.zip");
    expect(defaultPackName({ selectedCount: 0, cursor: { name: ".bashrc", is_dir: false }, folderPath: "/w" })).toBe(".bashrc.zip");
  });

  it("names the archive after the folder when marks are packed, or with no cursor row", () => {
    expect(defaultPackName({ selectedCount: 3, cursor: { name: "a.txt", is_dir: false }, folderPath: "/w/docs" })).toBe("docs.zip");
    expect(defaultPackName({ selectedCount: 0, cursor: null, folderPath: "C:\\Users\\me\\Music" })).toBe("Music.zip");
    expect(defaultPackName({ selectedCount: 2, cursor: null, folderPath: "/" })).toBe("archive.zip");
    expect(defaultPackName({ selectedCount: 2, cursor: null, folderPath: "C:\\" })).toBe("archive.zip");
  });

  it("reads and rewrites the archive extension", () => {
    expect(packFormatOf("x.TGZ")?.id).toBe("tar.gz");
    expect(packFormatOf("x.tar.gz")?.id).toBe("tar.gz");
    expect(packFormatOf("x.tar")?.id).toBe("tar");
    expect(packFormatOf("x.7z")?.id).toBe("7z");
    expect(packFormatOf("x.txz")?.id).toBe("tar.xz");
    expect(packFormatOf("x.tzst")?.id).toBe("tar.zst");
    expect(packFormatOf("x.tbz2")?.id).toBe("tar.bz2");
    expect(packFormatOf("x.iso")).toBeNull();
    expect(withPackFormat("docs.zip", format("tar.gz"))).toBe("docs.tar.gz");
    expect(withPackFormat("docs.tar.gz", format("tar"))).toBe("docs.tar");
    expect(withPackFormat("docs", format("zip"))).toBe("docs.zip");
  });

  it("confirms a name for PackArgs, adding the picked extension when it has none", () => {
    expect(confirmedPackArgs("  out.zip ", format("zip"))).toEqual({ name: "out.zip" });
    expect(confirmedPackArgs("out", format("tar.gz"))).toEqual({ name: "out.tar.gz" });
    expect(confirmedPackArgs("out.v2", format("zip"))).toEqual({ name: "out.v2.zip" });
  });

  it("refuses empty names, bare extensions and path separators so nothing is dispatched", () => {
    expect(confirmedPackArgs("   ", format("zip"))).toBeNull();
    expect(confirmedPackArgs(".zip", format("zip"))).toBeNull();
    expect(confirmedPackArgs("sub/out.zip", format("zip"))).toBeNull();
    expect(confirmedPackArgs("sub\\out.zip", format("zip"))).toBeNull();
  });
});
