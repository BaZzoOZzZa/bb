import { describe, expect, it } from "vitest";
import {
  createReviewUiState,
  getEditorText,
  reviewReducer,
  type ReviewAction,
  type ReviewUiState,
} from "./review-state";
import type { ReviewNote, ReviewSnapshot } from "./review-types";

const SNAPSHOT: ReviewSnapshot = {
  taskKey: "T-1",
  title: "state test",
  versionOrdinal: 1,
  newerVersionOrdinal: null,
  baseSha: "a".repeat(40),
  headSha: "b".repeat(40),
  files: [
    {
      id: "f1",
      path: "one.ts",
      previousPath: null,
      changeKind: "modified",
      insertions: 1,
      deletions: 1,
      patch: "",
      load: { kind: "loaded" },
    },
    {
      id: "f2",
      path: "two.ts",
      previousPath: null,
      changeKind: "modified",
      insertions: 1,
      deletions: 1,
      patch: "",
      load: { kind: "loaded" },
    },
  ],
  checks: [],
};

function run(
  actions: readonly ReviewAction[],
  initialNotes: readonly ReviewNote[] = [],
): ReviewUiState {
  return actions.reduce(
    reviewReducer,
    createReviewUiState(SNAPSHOT, initialNotes),
  );
}

const tapOld = (line: number): Extract<ReviewAction, { type: "tapLine" }> => ({
  type: "tapLine",
  fileId: "f1",
  side: "old",
  line,
  available: true,
});

describe("review state", () => {
  it("anchors a tap on a removed line to the old side and opens the editor", () => {
    const state = run([tapOld(7)]);
    expect(state.editor).toEqual({
      anchor: {
        kind: "lineRange",
        fileId: "f1",
        side: "old",
        startLine: 7,
        endLine: 7,
      },
      noteId: null,
      open: true,
    });
  });

  it("refuses a line that is not in the loaded snapshot and keeps the state", () => {
    const state = run([{ ...tapOld(7), available: false }]);
    expect(state.editor).toBeNull();
    expect(state.selection).toBeNull();
    expect(state.hint).toContain("file note");
  });

  it("extends a range with a second tap, orders it and keeps the typed text", () => {
    const state = run([
      tapOld(9),
      { type: "setDraftText", text: "why was this removed" },
      { type: "startExtend" },
      tapOld(7),
    ]);
    expect(state.editor?.anchor).toEqual({
      kind: "lineRange",
      fileId: "f1",
      side: "old",
      startLine: 7,
      endLine: 9,
    });
    expect(state.editor?.open).toBe(true);
    expect(getEditorText(state)).toBe("why was this removed");
    expect(state.drafts).toHaveLength(1);
  });

  it("rejects a range end on the other side", () => {
    const state = run([
      tapOld(9),
      { type: "startExtend" },
      { type: "tapLine", fileId: "f1", side: "new", line: 3, available: true },
    ]);
    expect(state.selection).toMatchObject({ side: "old", extending: true });
    expect(state.hint).toContain("old");
  });

  it("keeps a draft across closing the editor, switching file and tab", () => {
    const state = run([
      tapOld(4),
      { type: "setDraftText", text: "half typed" },
      { type: "closeEditor" },
      { type: "selectFile", fileId: "f2" },
      { type: "selectTab", tab: "notes" },
    ]);
    expect(state.drafts).toHaveLength(1);
    const key = state.drafts[0]?.key ?? "";
    const resumed = reviewReducer(state, { type: "resumeDraft", key });
    expect(resumed.activeFileId).toBe("f1");
    expect(resumed.tab).toBe("changes");
    expect(resumed.editor?.open).toBe(true);
    expect(getEditorText(resumed)).toBe("half typed");
  });

  it("forgets an empty selection when the editor closes without text", () => {
    const state = run([tapOld(4), { type: "closeEditor" }]);
    expect(state.editor).toBeNull();
    expect(state.selection).toBeNull();
  });

  it("saves trimmed text as a local draft note and clears the draft", () => {
    const state = run([
      tapOld(4),
      { type: "setDraftText", text: "  needs a test  " },
      { type: "saveNote" },
    ]);
    expect(state.notes).toEqual([
      {
        id: "local-1",
        anchor: {
          kind: "lineRange",
          fileId: "f1",
          side: "old",
          startLine: 4,
          endLine: 4,
        },
        body: "needs a test",
        status: "draft",
      },
    ]);
    expect(state.drafts).toHaveLength(0);
    expect(state.editor).toBeNull();
  });

  it("does not save a blank note", () => {
    const state = run([
      { type: "openFileNote", fileId: "f1" },
      { type: "setDraftText", text: "   " },
      { type: "saveNote" },
    ]);
    expect(state.notes).toHaveLength(0);
    expect(state.editor).not.toBeNull();
    expect(state.hint).not.toBeNull();
  });

  it("keeps two independent notes on the same line", () => {
    const state = run([
      tapOld(4),
      { type: "setDraftText", text: "first" },
      { type: "saveNote" },
      tapOld(4),
      { type: "setDraftText", text: "second" },
      { type: "saveNote" },
    ]);
    expect(state.notes.map((note) => note.body)).toEqual(["first", "second"]);
  });

  it("never edits or deletes a saved note", () => {
    const saved: ReviewNote = {
      id: "s1",
      anchor: { kind: "file", fileId: "f1" },
      body: "saved earlier",
      status: "saved",
    };
    const state = run(
      [
        { type: "editNote", noteId: "s1" },
        { type: "deleteNote", noteId: "s1" },
      ],
      [saved],
    );
    expect(state.editor).toBeNull();
    expect(state.notes).toEqual([saved]);
  });

  it("deleting a draft note also drops its edit draft", () => {
    const state = run([
      { type: "openFileNote", fileId: "f1" },
      { type: "setDraftText", text: "body" },
      { type: "saveNote" },
      { type: "editNote", noteId: "local-1" },
      { type: "setDraftText", text: "body changed" },
      { type: "deleteNote", noteId: "local-1" },
    ]);
    expect(state.notes).toHaveLength(0);
    expect(state.drafts).toHaveLength(0);
    expect(state.editor).toBeNull();
  });
});
