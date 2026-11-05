import { describe, expect, it } from "vitest";
import {
  buildPatchLineIndex,
  hasSnapshotLine,
  readSnapshotLines,
} from "./review-patch-lines";
import { BB2_SAVED_NOTES, BB2_SNAPSHOT } from "./fixtures/snapshots";

const PATCH = [
  "diff --git a/a.ts b/a.ts",
  "--- a/a.ts",
  "+++ b/a.ts",
  "@@ -10,3 +10,3 @@ fn",
  " keep one",
  "-removed",
  "+added",
  " keep two",
  "@@ -40,2 +40,3 @@",
  " tail",
  "+extra",
  "\\ No newline at end of file",
  " end",
  "",
].join("\n");

describe("patch line index", () => {
  const index = buildPatchLineIndex(PATCH);

  it("numbers removed lines from the old side and added lines from the new side", () => {
    expect(index.old.get(11)).toBe("removed");
    expect(index.new.get(11)).toBe("added");
    expect(index.old.has(12)).toBe(true);
    expect(index.new.get(12)).toBe("keep two");
  });

  it("indexes context on both sides and skips the no-newline marker", () => {
    expect(index.old.get(10)).toBe("keep one");
    expect(index.new.get(10)).toBe("keep one");
    expect(index.new.get(41)).toBe("extra");
    expect(index.new.get(42)).toBe("end");
    expect(index.old.get(41)).toBe("end");
  });

  it("does not invent lines in collapsed gaps between hunks", () => {
    expect(hasSnapshotLine(index, "new", 20)).toBe(false);
    expect(hasSnapshotLine(index, "old", 1)).toBe(false);
  });

  it("reads a bounded excerpt of a selected range", () => {
    expect(readSnapshotLines(index, "old", 10, 12, 2)).toEqual([
      { line: 10, text: "keep one" },
      { line: 11, text: "removed" },
    ]);
  });
});

describe("fixture snapshots", () => {
  it("resolve every seeded note anchor against the loaded patch", () => {
    for (const note of BB2_SAVED_NOTES) {
      if (note.anchor.kind !== "lineRange") {
        continue;
      }
      const anchor = note.anchor;
      const file = BB2_SNAPSHOT.files.find(
        (entry) => entry.id === anchor.fileId,
      );
      expect(file?.patch).not.toBeNull();
      const lines = buildPatchLineIndex(file?.patch ?? "");
      for (let line = anchor.startLine; line <= anchor.endLine; line++) {
        expect(hasSnapshotLine(lines, anchor.side, line)).toBe(true);
      }
    }
  });
});
