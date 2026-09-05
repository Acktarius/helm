import { describe, expect, it } from "vitest";
import { fileNameParts } from "./fileNameParts";

describe("pane filename columns", () => {
  it.each([
    ["readme", false, "readme", ""],
    [".bashrc", false, ".bashrc", ""],
    [".config.json", false, ".config", "json"],
    ["archive.tar.gz", false, "archive.tar", "gz"],
    ["Photo.JPG", false, "Photo", "JPG"],
    ["trailing.", false, "trailing.", ""],
    ["résumé.文書", false, "résumé", "文書"],
    ["folder.backup", true, "folder.backup", ""],
  ])("keeps %s exact and splits only a file suffix", (name, is_dir, stem, extension) => {
    expect(fileNameParts({ name, is_dir })).toEqual({ stem, extension });
  });
});
