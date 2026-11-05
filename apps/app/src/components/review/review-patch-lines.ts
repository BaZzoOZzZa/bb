import type { ReviewSide } from "./review-types";

export interface PatchLineIndex {
  old: ReadonlyMap<number, string>;
  new: ReadonlyMap<number, string>;
}

const HUNK_HEADER = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/;

export function buildPatchLineIndex(patch: string): PatchLineIndex {
  const oldLines = new Map<number, string>();
  const newLines = new Map<number, string>();
  const rows = patch.split("\n");
  let oldNumber = 0;
  let newNumber = 0;
  let oldRemaining = 0;
  let newRemaining = 0;
  for (const row of rows) {
    if (oldRemaining === 0 && newRemaining === 0) {
      const header = HUNK_HEADER.exec(row);
      if (header !== null) {
        oldNumber = Number(header[1]);
        oldRemaining = header[2] === undefined ? 1 : Number(header[2]);
        newNumber = Number(header[3]);
        newRemaining = header[4] === undefined ? 1 : Number(header[4]);
      }
      continue;
    }
    const marker = row.charAt(0);
    const text = row.slice(1);
    if (marker === "\\") {
      continue;
    }
    if (marker === "-") {
      oldLines.set(oldNumber, text);
      oldNumber += 1;
      oldRemaining -= 1;
    } else if (marker === "+") {
      newLines.set(newNumber, text);
      newNumber += 1;
      newRemaining -= 1;
    } else {
      oldLines.set(oldNumber, text);
      newLines.set(newNumber, text);
      oldNumber += 1;
      newNumber += 1;
      oldRemaining -= 1;
      newRemaining -= 1;
    }
  }
  return { old: oldLines, new: newLines };
}

export function hasSnapshotLine(
  index: PatchLineIndex,
  side: ReviewSide,
  line: number,
): boolean {
  return (side === "old" ? index.old : index.new).has(line);
}

export interface ContextLine {
  line: number;
  text: string;
}

export function readSnapshotLines(
  index: PatchLineIndex,
  side: ReviewSide,
  startLine: number,
  endLine: number,
  limit: number,
): ContextLine[] {
  const lines = side === "old" ? index.old : index.new;
  const result: ContextLine[] = [];
  for (let line = startLine; line <= endLine && result.length < limit; line++) {
    const text = lines.get(line);
    if (text !== undefined) {
      result.push({ line, text });
    }
  }
  return result;
}
