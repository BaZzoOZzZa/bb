import {
  useCallback,
  useMemo,
  useReducer,
  useState,
  type ReactNode,
} from "react";
import type { CodeOverflowMode } from "@get-bb/plugin-sdk";
import { Button } from "@bb/shared-ui/button";
import { Pill } from "@bb/shared-ui/pill";
import { cn } from "@bb/shared-ui/lib/utils";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@bb/shared-ui/tabs";
import { ReviewDiffSurface, type ReviewLineTap } from "./ReviewDiffSurface";
import { ReviewFilesDrawer } from "./ReviewFilesDrawer";
import { ReviewFinishDrawer } from "./ReviewFinishDrawer";
import { ReviewNoteCard } from "./ReviewNoteCard";
import { ReviewNoteDrawer } from "./ReviewNoteDrawer";
import { describeAnchor } from "./review-anchor";
import {
  buildPatchLineIndex,
  readSnapshotLines,
  type PatchLineIndex,
} from "./review-patch-lines";
import {
  createReviewUiState,
  getEditorText,
  reviewReducer,
  type ReviewAction,
  type ReviewUiState,
} from "./review-state";
import type {
  ReviewConnection,
  ReviewFile,
  ReviewNote,
  ReviewSnapshot,
  ReviewTab,
} from "./review-types";

const EMPTY_NOTES: readonly ReviewNote[] = [];
const SHORT_SHA_LENGTH = 7;
const CONTEXT_LINE_LIMIT = 4;

export interface MobileReviewProps {
  snapshot: ReviewSnapshot;
  connection?: ReviewConnection;
  initialNotes?: readonly ReviewNote[];
  className?: string;
}

function shortSha(sha: string): string {
  return sha.slice(0, SHORT_SHA_LENGTH);
}

function isReviewTab(value: string): value is ReviewTab {
  return value === "changes" || value === "notes" || value === "checks";
}

function describeLoadReason(file: ReviewFile): string | null {
  return file.load.kind === "loaded" ? null : file.load.reason;
}

function Banner({ children }: { children: ReactNode }) {
  return (
    <div className="rounded-md border border-border bg-muted px-3 py-2 text-xs">
      {children}
    </div>
  );
}

interface SessionAction {
  identity: string;
  initial: ReviewUiState;
  action: ReviewAction;
}

function sessionsReducer(
  sessions: Readonly<Record<string, ReviewUiState>>,
  { identity, initial, action }: SessionAction,
): Readonly<Record<string, ReviewUiState>> {
  const current = sessions[identity] ?? initial;
  return { ...sessions, [identity]: reviewReducer(current, action) };
}

function snapshotIdentity(snapshot: ReviewSnapshot): string {
  return `${snapshot.taskKey}:${snapshot.versionOrdinal}:${snapshot.headSha}`;
}

function countSessionNotes(state: ReviewUiState): number {
  return (
    state.notes.filter((note) => note.status === "draft").length +
    state.drafts.filter((entry) => entry.noteId === null).length
  );
}

export function MobileReview({
  snapshot,
  connection = "online",
  initialNotes = EMPTY_NOTES,
  className,
}: MobileReviewProps) {
  const identity = snapshotIdentity(snapshot);
  const [sessions, dispatchSession] = useReducer(sessionsReducer, {});
  const initialState = useMemo(
    () => createReviewUiState(snapshot, initialNotes),
    [snapshot, initialNotes],
  );
  const state = sessions[identity] ?? initialState;
  const dispatch = useCallback(
    (action: ReviewAction) =>
      dispatchSession({ identity, initial: initialState, action }),
    [identity, initialState],
  );
  const otherVersionNoteCount = Object.entries(sessions).reduce(
    (total, [key, other]) =>
      key === identity ? total : total + countSessionNotes(other),
    0,
  );
  const [finishFor, setFinishFor] = useState<string | null>(null);
  const finishOpen = finishFor === identity;
  const setFinishOpen = (open: boolean) => setFinishFor(open ? identity : null);
  const [overflow, setOverflow] = useState<CodeOverflowMode>("scroll");
  const files = snapshot.files;
  const fileIndex = files.findIndex((file) => file.id === state.activeFileId);
  const activeFile = fileIndex === -1 ? null : (files[fileIndex] ?? null);
  const lineIndexes = useMemo(() => {
    const indexes = new Map<string, PatchLineIndex>();
    for (const file of files) {
      if (file.patch !== null) {
        indexes.set(file.id, buildPatchLineIndex(file.patch));
      }
    }
    return indexes;
  }, [files]);

  const onTapLine = useCallback(
    (tap: ReviewLineTap) => {
      dispatch({ type: "tapLine", ...tap });
    },
    [dispatch],
  );
  const onEditNote = useCallback(
    (noteId: string) => {
      dispatch({ type: "editNote", noteId });
    },
    [dispatch],
  );
  const onDeleteNote = useCallback(
    (noteId: string) => {
      dispatch({ type: "deleteNote", noteId });
    },
    [dispatch],
  );

  const editor = state.editor;
  const editorFile =
    editor === null
      ? null
      : (files.find((file) => file.id === editor.anchor.fileId) ?? null);
  const editorContext = useMemo(() => {
    if (editor === null || editor.anchor.kind !== "lineRange") {
      return [];
    }
    const index = lineIndexes.get(editor.anchor.fileId);
    if (index === undefined) {
      return [];
    }
    return readSnapshotLines(
      index,
      editor.anchor.side,
      editor.anchor.startLine,
      editor.anchor.endLine,
      CONTEXT_LINE_LIMIT,
    );
  }, [editor, lineIndexes]);

  const malformedFileIds = useMemo(() => {
    const ids = new Set<string>();
    for (const [fileId, index] of lineIndexes) {
      if (index.problems.length > 0) {
        ids.add(fileId);
      }
    }
    return ids;
  }, [lineIndexes]);
  const incompleteFileCount = files.filter(
    (file) => file.load.kind !== "loaded" || malformedFileIds.has(file.id),
  ).length;
  const hasDemoChecks = snapshot.checks.some(
    (check) => check.source === "demo",
  );
  const failedCheckCount = snapshot.checks.filter(
    (check) => check.status === "failed",
  ).length;
  const passedCheckCount = snapshot.checks.filter(
    (check) => check.status === "passed",
  ).length;
  const notRunCheckCount = snapshot.checks.filter(
    (check) => check.status === "not_run",
  ).length;
  const draftNoteCount = state.notes.filter(
    (note) => note.status === "draft",
  ).length;
  const newDraftCount = state.drafts.filter(
    (entry) => entry.noteId === null,
  ).length;
  const draftFileIds = useMemo(
    () => new Set(state.drafts.map((entry) => entry.anchor.fileId)),
    [state.drafts],
  );
  const isExtending = state.selection?.extending === true;
  const previousFile = fileIndex > 0 ? files[fileIndex - 1] : undefined;
  const nextFile =
    fileIndex !== -1 && fileIndex < files.length - 1
      ? files[fileIndex + 1]
      : undefined;
  const activePatch = activeFile === null ? null : activeFile.patch;
  const activeLineIndex =
    activeFile === null ? undefined : lineIndexes.get(activeFile.id);
  const loadReason =
    activeFile === null ? null : describeLoadReason(activeFile);
  const activeProblemCount =
    activeLineIndex === undefined ? 0 : activeLineIndex.problems.length;
  const isEditorOpen = editor !== null && editor.open;

  return (
    <div
      data-mobile-review=""
      className={cn(
        "flex h-full min-h-0 flex-col bg-background text-foreground",
        className,
      )}
    >
      <header className="flex shrink-0 flex-col gap-2 border-b border-border px-3 py-2">
        <div className="min-w-0">
          <h1 className="truncate text-sm font-medium">
            {snapshot.taskKey} · {snapshot.title}
          </h1>
          <p className="text-xs text-muted-foreground">
            Version {snapshot.versionOrdinal} · {shortSha(snapshot.baseSha)}…
            {shortSha(snapshot.headSha)} · fixture snapshot
          </p>
          <p className="text-xs text-muted-foreground">
            {snapshot.checks.length === 0
              ? "No checks reported"
              : `${hasDemoChecks ? "Demo checks (not real runs)" : "Checks"}: ${passedCheckCount} passed · ${failedCheckCount} failed · ${notRunCheckCount} not run`}
          </p>
        </div>
        <div role="status" className="flex flex-col gap-2 empty:hidden">
          {connection === "offline" ? (
            <Banner>
              You are offline. Notes exist only in this session and are lost on
              reload.
            </Banner>
          ) : null}
          {snapshot.newerVersionOrdinal === null ? null : (
            <Banner>{`Version ${snapshot.newerVersionOrdinal} exists. You are viewing version ${snapshot.versionOrdinal}. Notes and decisions here do not carry over.`}</Banner>
          )}
          {incompleteFileCount === 0 ? null : (
            <Banner>{`${incompleteFileCount} of ${files.length} files are not fully loaded. This snapshot is incomplete and cannot be accepted.`}</Banner>
          )}
          {otherVersionNoteCount === 0 ? null : (
            <Banner>{`${otherVersionNoteCount} session notes on other versions stay with those versions and are not moved to this one.`}</Banner>
          )}
          {state.deleted === null ? null : (
            <Banner>
              <span className="flex items-center gap-2">
                <span className="min-w-0 flex-1">Draft note deleted.</span>
                <Button
                  variant="outline"
                  size="sm"
                  className="min-h-11"
                  onClick={() => dispatch({ type: "undoDelete" })}
                >
                  Undo
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  className="min-h-11"
                  onClick={() => dispatch({ type: "dismissUndo" })}
                >
                  Dismiss
                </Button>
              </span>
            </Banner>
          )}
        </div>
      </header>
      <Tabs
        value={state.tab}
        onValueChange={(value) => {
          if (isReviewTab(value)) {
            dispatch({ type: "selectTab", tab: value });
          }
        }}
        className="flex min-h-0 flex-1 flex-col"
      >
        <TabsList className="mx-3 mt-2 grid h-auto shrink-0 grid-cols-3">
          <TabsTrigger value="changes" className="min-h-11">
            Changes
          </TabsTrigger>
          <TabsTrigger value="notes" className="min-h-11">
            Notes ({state.notes.length})
          </TabsTrigger>
          <TabsTrigger value="checks" className="min-h-11">
            Checks
          </TabsTrigger>
        </TabsList>
        <TabsContent
          value="changes"
          forceMount
          className="mt-2 flex min-h-0 flex-1 flex-col data-[state=inactive]:hidden"
        >
          <div className="flex shrink-0 items-center gap-2 px-3">
            <div className="min-w-0 flex-1">
              <p className="text-xs text-muted-foreground">
                File {fileIndex === -1 ? 0 : fileIndex + 1} of {files.length}
              </p>
              <p className="break-all text-sm">
                {activeFile === null ? "No file selected" : activeFile.path}
              </p>
              {activeFile === null ? null : (
                <p className="text-xs text-muted-foreground">
                  {activeFile.changeKind} · +{activeFile.insertions} −
                  {activeFile.deletions}
                </p>
              )}
            </div>
            <Button
              variant="outline"
              className="min-h-11"
              onClick={() => dispatch({ type: "openFiles" })}
            >
              Files
              {draftFileIds.size === 0 ? null : (
                <Pill variant="outline" size="sm">
                  {state.drafts.length} draft
                </Pill>
              )}
            </Button>
          </div>
          {loadReason === null ? null : (
            <div className="px-3 pt-2">
              <Banner>{loadReason}</Banner>
            </div>
          )}
          {activeProblemCount === 0 ? null : (
            <div className="px-3 pt-2">
              <Banner>{`${activeProblemCount} hunks in this patch are malformed. Their lines are excluded and cannot be annotated.`}</Banner>
            </div>
          )}
          {state.hint === null || isEditorOpen ? null : (
            <div className="flex items-center gap-2 px-3 pt-2">
              <p role="status" className="min-w-0 flex-1 text-xs">
                {state.hint}
              </p>
              {isExtending ? (
                <Button
                  variant="outline"
                  size="sm"
                  className="min-h-11"
                  onClick={() => dispatch({ type: "cancelExtend" })}
                >
                  Cancel range
                </Button>
              ) : (
                <Button
                  variant="ghost"
                  size="sm"
                  className="min-h-11"
                  onClick={() => dispatch({ type: "dismissHint" })}
                >
                  Dismiss
                </Button>
              )}
            </div>
          )}
          <div
            data-review-diff-scroll=""
            className="mt-2 min-h-0 flex-1 overflow-y-auto"
          >
            {activeFile === null ? (
              <p className="p-4 text-sm text-muted-foreground">
                This snapshot has no files.
              </p>
            ) : activePatch === null || activeLineIndex === undefined ? (
              <p className="p-4 text-sm text-muted-foreground">
                The patch for this file is not loaded, so lines cannot be shown
                or annotated. You can still add a file note.
              </p>
            ) : (
              <ReviewDiffSurface
                file={activeFile}
                patch={activePatch}
                lineIndex={activeLineIndex}
                notes={state.notes}
                selection={state.selection}
                overflow={overflow}
                onTapLine={onTapLine}
                onEditNote={onEditNote}
                onDeleteNote={onDeleteNote}
              />
            )}
          </div>
          <div className="flex shrink-0 flex-col gap-2 border-t border-border px-3 py-2 pb-[max(0.5rem,env(safe-area-inset-bottom))]">
            <div className="grid grid-cols-2 gap-2">
              <Button
                variant="outline"
                className="min-h-11"
                disabled={previousFile === undefined}
                onClick={() =>
                  previousFile === undefined
                    ? undefined
                    : dispatch({ type: "selectFile", fileId: previousFile.id })
                }
              >
                Previous file
              </Button>
              <Button
                variant="outline"
                className="min-h-11"
                disabled={nextFile === undefined}
                onClick={() =>
                  nextFile === undefined
                    ? undefined
                    : dispatch({ type: "selectFile", fileId: nextFile.id })
                }
              >
                Next file
              </Button>
            </div>
            <div className="grid grid-cols-3 gap-2">
              <Button
                variant="outline"
                className="min-h-11"
                disabled={activeFile === null}
                onClick={() =>
                  activeFile === null
                    ? undefined
                    : dispatch({ type: "openFileNote", fileId: activeFile.id })
                }
              >
                File note
              </Button>
              <Button
                variant="outline"
                className="min-h-11"
                aria-pressed={overflow === "wrap"}
                onClick={() =>
                  setOverflow(overflow === "wrap" ? "scroll" : "wrap")
                }
              >
                Wrap long lines
              </Button>
              <Button className="min-h-11" onClick={() => setFinishOpen(true)}>
                Finish review
              </Button>
            </div>
          </div>
        </TabsContent>
        <TabsContent
          value="notes"
          className="mt-2 flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-3 pb-3"
        >
          {state.drafts.length === 0 ? null : (
            <section className="flex flex-col gap-2">
              <h2 className="text-sm font-medium">Drafts in progress</h2>
              {state.drafts.map((entry) => (
                <button
                  key={entry.key}
                  type="button"
                  onClick={() =>
                    dispatch({ type: "resumeDraft", key: entry.key })
                  }
                  className="flex min-h-12 flex-col gap-1 rounded-lg border border-border p-3 text-left"
                >
                  <span className="text-xs text-muted-foreground">
                    {describeAnchor(entry.anchor)}
                  </span>
                  <span className="line-clamp-2 break-words text-sm">
                    {entry.text}
                  </span>
                </button>
              ))}
            </section>
          )}
          {state.notes.length === 0 && state.drafts.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              No notes yet. Tap a line number in Changes or use File note.
            </p>
          ) : null}
          {files.map((file) => {
            const fileNotes = state.notes.filter(
              (note) => note.anchor.fileId === file.id,
            );
            if (fileNotes.length === 0) {
              return null;
            }
            return (
              <section key={file.id} className="flex flex-col gap-2">
                <h2 className="break-all text-sm font-medium">{file.path}</h2>
                {fileNotes.map((note) => (
                  <div key={note.id} className="flex flex-col gap-1">
                    <ReviewNoteCard
                      note={note}
                      onEdit={onEditNote}
                      onDelete={onDeleteNote}
                    />
                    <Button
                      variant="ghost"
                      size="sm"
                      className="min-h-11 self-start"
                      onClick={() =>
                        dispatch({ type: "selectFile", fileId: file.id })
                      }
                    >
                      Open file
                    </Button>
                  </div>
                ))}
              </section>
            );
          })}
        </TabsContent>
        <TabsContent
          value="checks"
          className="mt-2 flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto px-3 pb-3"
        >
          {snapshot.checks.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              No checks reported for this snapshot.
            </p>
          ) : (
            snapshot.checks.map((check) => (
              <article
                key={check.id}
                className="flex flex-col gap-1 rounded-lg border border-border p-3"
              >
                <div className="flex items-center gap-2">
                  <Pill
                    variant={
                      check.status === "failed" ? "destructive" : "secondary"
                    }
                  >
                    {check.status === "passed"
                      ? "Passed"
                      : check.status === "failed"
                        ? "Failed"
                        : "Not run"}
                  </Pill>
                  <h2 className="text-sm font-medium">{check.label}</h2>
                  {check.source === "demo" ? (
                    <Pill variant="outline" size="sm">
                      Demo data
                    </Pill>
                  ) : null}
                </div>
                <p className="text-xs text-muted-foreground">{check.detail}</p>
              </article>
            ))
          )}
        </TabsContent>
      </Tabs>
      <ReviewFilesDrawer
        open={state.filesOpen}
        onOpenChange={(open) =>
          dispatch(open ? { type: "openFiles" } : { type: "closeFiles" })
        }
        files={files}
        notes={state.notes}
        draftFileIds={draftFileIds}
        malformedFileIds={malformedFileIds}
        activeFileId={state.activeFileId}
        onSelectFile={(fileId) => dispatch({ type: "selectFile", fileId })}
      />
      <ReviewNoteDrawer
        open={editor !== null && editor.open}
        anchor={editor === null ? null : editor.anchor}
        file={editorFile}
        isEditingExisting={editor !== null && editor.noteId !== null}
        canExtendRange={
          editor !== null &&
          editor.noteId === null &&
          editor.anchor.kind === "lineRange"
        }
        context={editorContext}
        text={getEditorText(state)}
        hint={state.hint}
        onTextChange={(text) => dispatch({ type: "setDraftText", text })}
        onSave={() => dispatch({ type: "saveNote" })}
        onClose={() => dispatch({ type: "closeEditor" })}
        onDiscard={() => dispatch({ type: "discardDraft" })}
        onExtendRange={() => dispatch({ type: "startExtend" })}
      />
      <ReviewFinishDrawer
        open={finishOpen}
        onOpenChange={setFinishOpen}
        taskKey={snapshot.taskKey}
        shortHeadSha={shortSha(snapshot.headSha)}
        incompleteFileCount={incompleteFileCount}
        draftCount={draftNoteCount + newDraftCount}
        failedCheckCount={failedCheckCount}
        isStale={snapshot.newerVersionOrdinal !== null}
      />
    </div>
  );
}
