import type { ReviewSide } from "./review-types";

export interface PatchLineIndex {
  old: ReadonlyMap<number, string>;
  new: ReadonlyMap<number, string>;
  problems: readonly string[];
}

const HUNK_HEADER = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/;

interface OpenHunk {
  header: string;
  oldNumber: number;
  newNumber: number;
  oldRemaining: number;
  newRemaining: number;
  oldLines: Map<number, string>;
  newLines: Map<number, string>;
}

function openHunk(header: RegExpExecArray, row: string): OpenHunk {
  return {
    header: row,
    oldNumber: Number(header[1]),
    oldRemaining: header[2] === undefined ? 1 : Number(header[2]),
    newNumber: Number(header[3]),
    newRemaining: header[4] === undefined ? 1 : Number(header[4]),
    oldLines: new Map(),
    newLines: new Map(),
  };
}

export function buildPatchLineIndex(patch: string): PatchLineIndex {
  const oldLines = new Map<number, string>();
  const newLines = new Map<number, string>();
  const problems: string[] = [];
  const rows = patch.split("\n");
  if (rows[rows.length - 1] === "") {
    rows.pop();
  }
  let hunk: OpenHunk | null = null;
  let reportedSurplus = false;
  let seenHunk = false;

  const commit = (finished: OpenHunk) => {
    for (const [line, text] of finished.oldLines) {
      oldLines.set(line, text);
    }
    for (const [line, text] of finished.newLines) {
      newLines.set(line, text);
    }
  };

  for (const row of rows) {
    const header = HUNK_HEADER.exec(row);
    if (header !== null) {
      seenHunk = true;
      reportedSurplus = false;
      if (hunk !== null) {
        problems.push(`Hunk ${hunk.header} ended before its line counts.`);
      }
      hunk = openHunk(header, row);
      if (hunk.oldRemaining === 0 && hunk.newRemaining === 0) {
        hunk = null;
      }
      continue;
    }
    if (hunk === null) {
      if (
        seenHunk &&
        !reportedSurplus &&
        /^[ +-]/.test(row) &&
        !row.startsWith("--- ") &&
        !row.startsWith("+++ ")
      ) {
        problems.push("Rows follow a completed hunk beyond its line counts.");
        reportedSurplus = true;
      }
      continue;
    }
    const marker = row.charAt(0);
    const text = row.slice(1);
    if (marker === "\\") {
      continue;
    }
    if (marker === "-") {
      hunk.oldLines.set(hunk.oldNumber, text);
      hunk.oldNumber += 1;
      hunk.oldRemaining -= 1;
    } else if (marker === "+") {
      hunk.newLines.set(hunk.newNumber, text);
      hunk.newNumber += 1;
      hunk.newRemaining -= 1;
    } else if (marker === " " || row === "") {
      hunk.oldLines.set(hunk.oldNumber, text);
      hunk.newLines.set(hunk.newNumber, text);
      hunk.oldNumber += 1;
      hunk.newNumber += 1;
      hunk.oldRemaining -= 1;
      hunk.newRemaining -= 1;
    } else {
      problems.push(`Hunk ${hunk.header} has an unrecognized row.`);
      hunk = null;
      continue;
    }
    if (hunk.oldRemaining < 0 || hunk.newRemaining < 0) {
      problems.push(`Hunk ${hunk.header} has more rows than its line counts.`);
      hunk = null;
      continue;
    }
    if (hunk.oldRemaining === 0 && hunk.newRemaining === 0) {
      commit(hunk);
      hunk = null;
    }
  }
  if (hunk !== null) {
    problems.push(`Hunk ${hunk.header} ended before its line counts.`);
  }
  return { old: oldLines, new: newLines, problems };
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
