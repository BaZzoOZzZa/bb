import type { AnnotationSide, SelectedLineRange } from "@pierre/diffs";
import type {
  BbDiffReviewAnnotation,
  BbDiffReviewLineTap,
} from "@/components/code/code-rendering";
import type {
  ReviewAnchor,
  ReviewNote,
  ReviewSide,
} from "./review-types";

export interface LineSelection {
  side: ReviewSide;
  startLine: number;
  endLine: number;
  extending: boolean;
}

export function anchorKey(anchor: ReviewAnchor): string {
  if (anchor.kind === "file") {
    return `${anchor.fileId}#file`;
  }
  return `${anchor.fileId}#${anchor.side}:${anchor.startLine}-${anchor.endLine}`;
}

export function reviewSideFromPierre(side: AnnotationSide): ReviewSide {
  return side === "deletions" ? "old" : "new";
}

export function pierreSideFromReview(side: ReviewSide): AnnotationSide {
  return side === "old" ? "deletions" : "additions";
}

export function lineTapToSideAndLine(tap: BbDiffReviewLineTap): {
  side: ReviewSide;
  line: number;
} {
  return { side: reviewSideFromPierre(tap.side), line: tap.lineNumber };
}

export function orderedRange(
  first: number,
  second: number,
): { startLine: number; endLine: number } {
  return first <= second
    ? { startLine: first, endLine: second }
    : { startLine: second, endLine: first };
}

export function selectionToAnchor(
  fileId: string,
  selection: LineSelection,
): ReviewAnchor {
  return {
    kind: "lineRange",
    fileId,
    side: selection.side,
    startLine: selection.startLine,
    endLine: selection.endLine,
  };
}

export function selectionToPierreRange(
  selection: LineSelection | null,
): SelectedLineRange | null {
  if (selection === null) {
    return null;
  }
  const side = pierreSideFromReview(selection.side);
  return {
    start: selection.startLine,
    end: selection.endLine,
    side,
    endSide: side,
  };
}

export function notesToPierreAnnotations(
  notes: readonly ReviewNote[],
  fileId: string,
): BbDiffReviewAnnotation[] {
  const grouped = new Map<
    string,
    { side: AnnotationSide; lineNumber: number; noteIds: string[] }
  >();
  for (const note of notes) {
    const anchor = note.anchor;
    if (anchor.kind !== "lineRange" || anchor.fileId !== fileId) {
      continue;
    }
    const side = pierreSideFromReview(anchor.side);
    const key = `${side}:${anchor.endLine}`;
    const existing = grouped.get(key);
    if (existing === undefined) {
      grouped.set(key, {
        side,
        lineNumber: anchor.endLine,
        noteIds: [note.id],
      });
    } else {
      existing.noteIds.push(note.id);
    }
  }
  return [...grouped.values()].map((entry) => ({
    side: entry.side,
    lineNumber: entry.lineNumber,
    metadata: { noteIds: entry.noteIds },
  }));
}

export function describeAnchor(anchor: ReviewAnchor): string {
  if (anchor.kind === "file") {
    return "Whole file";
  }
  const side = anchor.side === "old" ? "old" : "new";
  return anchor.startLine === anchor.endLine
    ? `${side} line ${anchor.startLine}`
    : `${side} lines ${anchor.startLine}–${anchor.endLine}`;
}
