import { useCallback, useMemo } from "react";
import type { CodeOverflowMode } from "@get-bb/plugin-sdk";
import { parseGitDiffFiles } from "@bb/shared-ui/git-diff/parsing";
import { DiffHost } from "@/components/code/DiffHost";
import type {
  BbDiffReviewAnnotation,
  BbDiffReviewBinding,
  BbDiffReviewLineTap,
} from "@/components/code/code-rendering";
import { ReviewNoteCard } from "./ReviewNoteCard";
import {
  lineTapToSideAndLine,
  notesToPierreAnnotations,
  selectionToPierreRange,
  type LineSelection,
} from "./review-anchor";
import { hasSnapshotLine, type PatchLineIndex } from "./review-patch-lines";
import type { ReviewFile, ReviewNote, ReviewSide } from "./review-types";

export interface ReviewLineTap {
  fileId: string;
  side: ReviewSide;
  line: number;
  hasLine: (side: ReviewSide, line: number) => boolean;
}

interface ReviewDiffSurfaceProps {
  file: ReviewFile;
  patch: string;
  lineIndex: PatchLineIndex;
  notes: readonly ReviewNote[];
  selection: LineSelection | null;
  overflow: CodeOverflowMode;
  onTapLine: (tap: ReviewLineTap) => void;
  onEditNote: (noteId: string) => void;
  onDeleteNote: (noteId: string) => void;
}

export function ReviewDiffSurface({
  file,
  patch,
  lineIndex,
  notes,
  selection,
  overflow,
  onTapLine,
  onEditNote,
  onDeleteNote,
}: ReviewDiffSurfaceProps) {
  const parsedFile = useMemo(() => parseGitDiffFiles(patch)[0], [patch]);
  const fileId = file.id;
  const handleTap = useCallback(
    (tap: BbDiffReviewLineTap) => {
      const { side, line } = lineTapToSideAndLine(tap);
      onTapLine({
        fileId,
        side,
        line,
        hasLine: (candidateSide, candidateLine) =>
          hasSnapshotLine(lineIndex, candidateSide, candidateLine),
      });
    },
    [fileId, lineIndex, onTapLine],
  );
  const renderAnnotation = useCallback(
    (annotation: BbDiffReviewAnnotation) => {
      const noteIds = annotation.metadata.noteIds;
      const visible = notes.filter((note) => noteIds.includes(note.id));
      return (
        <div className="flex flex-col gap-2 p-2">
          {visible.map((note) => (
            <ReviewNoteCard
              key={note.id}
              note={note}
              onEdit={onEditNote}
              onDelete={onDeleteNote}
            />
          ))}
        </div>
      );
    },
    [notes, onDeleteNote, onEditNote],
  );
  const binding = useMemo<BbDiffReviewBinding>(
    () => ({
      lineAnnotations: notesToPierreAnnotations(notes, fileId),
      selectedLines: selectionToPierreRange(selection),
      renderAnnotation,
      onLineTap: handleTap,
    }),
    [fileId, handleTap, notes, renderAnnotation, selection],
  );
  if (parsedFile === undefined) {
    return (
      <p role="alert" className="p-4 text-sm text-destructive">
        This patch could not be parsed. Line notes are unavailable; add a file
        note instead.
      </p>
    );
  }
  return (
    <DiffHost
      file={parsedFile}
      patchText={patch}
      fullFileContents={null}
      view="unified"
      overflow={overflow}
      showLineNumbers
      review={binding}
    />
  );
}
