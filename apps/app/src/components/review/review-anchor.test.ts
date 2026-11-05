import { describe, expect, it } from "vitest";
import {
  anchorKey,
  notesToPierreAnnotations,
  selectionToPierreRange,
} from "./review-anchor";
import type { ReviewNote } from "./review-types";

function lineNote(
  id: string,
  fileId: string,
  side: "old" | "new",
  startLine: number,
  endLine: number,
): ReviewNote {
  return {
    id,
    anchor: { kind: "lineRange", fileId, side, startLine, endLine },
    body: id,
    status: "draft",
  };
}

describe("review anchors", () => {
  it("places a range annotation after its last line on the matching side", () => {
    expect(
      notesToPierreAnnotations([lineNote("n1", "f1", "old", 3, 5)], "f1"),
    ).toEqual([
      { side: "deletions", lineNumber: 5, metadata: { noteIds: ["n1"] } },
    ]);
  });

  it("groups notes that end on the same line and ignores other files and file notes", () => {
    const notes: ReviewNote[] = [
      lineNote("a", "f1", "new", 2, 2),
      lineNote("b", "f1", "new", 1, 2),
      lineNote("c", "f2", "new", 2, 2),
      {
        id: "d",
        anchor: { kind: "file", fileId: "f1" },
        body: "d",
        status: "draft",
      },
    ];
    expect(notesToPierreAnnotations(notes, "f1")).toEqual([
      { side: "additions", lineNumber: 2, metadata: { noteIds: ["a", "b"] } },
    ]);
  });

  it("keeps old and new notes on the same number apart", () => {
    const oldNote = lineNote("o", "f1", "old", 4, 4);
    const newNote = lineNote("n", "f1", "new", 4, 4);
    expect(notesToPierreAnnotations([oldNote, newNote], "f1")).toHaveLength(2);
    expect(anchorKey(oldNote.anchor)).not.toBe(anchorKey(newNote.anchor));
  });

  it("selects a range on one Pierre side", () => {
    expect(
      selectionToPierreRange({
        side: "old",
        startLine: 2,
        endLine: 4,
        extending: false,
      }),
    ).toEqual({ start: 2, end: 4, side: "deletions", endSide: "deletions" });
    expect(selectionToPierreRange(null)).toBeNull();
  });
});
