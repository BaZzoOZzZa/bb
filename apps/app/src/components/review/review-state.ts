import {
  anchorKey,
  describeAnchor,
  selectionToAnchor,
  type LineSelection,
} from "./review-anchor";
import type {
  ReviewAnchor,
  ReviewNote,
  ReviewSide,
  ReviewSnapshot,
  ReviewTab,
} from "./review-types";

export interface ReviewEditor {
  anchor: ReviewAnchor;
  noteId: string | null;
  open: boolean;
}

export interface DraftEntry {
  key: string;
  anchor: ReviewAnchor;
  noteId: string | null;
  text: string;
}

export interface DeletedNote {
  note: ReviewNote;
  index: number;
  draftText: string | null;
}

export interface ReviewUiState {
  tab: ReviewTab;
  activeFileId: string;
  filesOpen: boolean;
  selection: LineSelection | null;
  editor: ReviewEditor | null;
  drafts: readonly DraftEntry[];
  notes: readonly ReviewNote[];
  hint: string | null;
  deleted: DeletedNote | null;
  nextNoteSeq: number;
}

export type ReviewAction =
  | { type: "selectTab"; tab: ReviewTab }
  | { type: "openFiles" }
  | { type: "closeFiles" }
  | { type: "selectFile"; fileId: string }
  | {
      type: "tapLine";
      fileId: string;
      side: ReviewSide;
      line: number;
      hasLine: (side: ReviewSide, line: number) => boolean;
    }
  | { type: "openFileNote"; fileId: string }
  | { type: "editNote"; noteId: string }
  | { type: "resumeDraft"; key: string }
  | { type: "setDraftText"; text: string }
  | { type: "closeEditor" }
  | { type: "discardDraft" }
  | { type: "startExtend" }
  | { type: "cancelExtend" }
  | { type: "saveNote" }
  | { type: "deleteNote"; noteId: string }
  | { type: "undoDelete" }
  | { type: "dismissUndo" }
  | { type: "dismissHint" };

export function createReviewUiState(
  snapshot: ReviewSnapshot,
  notes: readonly ReviewNote[],
): ReviewUiState {
  const firstFile = snapshot.files[0];
  return {
    tab: "changes",
    activeFileId: firstFile === undefined ? "" : firstFile.id,
    filesOpen: false,
    selection: null,
    editor: null,
    drafts: [],
    notes,
    hint: null,
    deleted: null,
    nextNoteSeq: 1,
  };
}

export function draftKey(editor: {
  anchor: ReviewAnchor;
  noteId: string | null;
}): string {
  return editor.noteId === null
    ? `new:${anchorKey(editor.anchor)}`
    : `note:${editor.noteId}`;
}

function findDraft(
  drafts: readonly DraftEntry[],
  key: string,
): DraftEntry | undefined {
  return drafts.find((entry) => entry.key === key);
}

export function getEditorText(state: ReviewUiState): string {
  const editor = state.editor;
  if (editor === null) {
    return "";
  }
  const draft = findDraft(state.drafts, draftKey(editor));
  if (draft !== undefined) {
    return draft.text;
  }
  if (editor.noteId === null) {
    return "";
  }
  const note = state.notes.find((candidate) => candidate.id === editor.noteId);
  return note === undefined ? "" : note.body;
}

function upsertDraft(
  drafts: readonly DraftEntry[],
  entry: DraftEntry,
): readonly DraftEntry[] {
  const without = drafts.filter((candidate) => candidate.key !== entry.key);
  return [...without, entry];
}

function removeDraft(
  drafts: readonly DraftEntry[],
  key: string,
): readonly DraftEntry[] {
  return drafts.filter((candidate) => candidate.key !== key);
}

function selectionFromAnchor(anchor: ReviewAnchor): LineSelection | null {
  if (anchor.kind === "file") {
    return null;
  }
  return {
    side: anchor.side,
    startLine: anchor.startLine,
    endLine: anchor.endLine,
    extending: false,
  };
}

function withHint(state: ReviewUiState, hint: string): ReviewUiState {
  return { ...state, hint };
}

function coversRange(
  hasLine: (side: ReviewSide, line: number) => boolean,
  side: ReviewSide,
  startLine: number,
  endLine: number,
): boolean {
  for (let line = startLine; line <= endLine; line++) {
    if (!hasLine(side, line)) {
      return false;
    }
  }
  return true;
}

function reduceTapLine(
  state: ReviewUiState,
  action: Extract<ReviewAction, { type: "tapLine" }>,
): ReviewUiState {
  if (!action.hasLine(action.side, action.line)) {
    return withHint(
      state,
      "This line is not in the loaded snapshot. Add a file note instead.",
    );
  }
  const previous = state.selection;
  if (previous !== null && previous.extending && state.editor !== null) {
    if (previous.side !== action.side) {
      return withHint(
        state,
        `A range stays on one side. Tap a line on the ${previous.side} side.`,
      );
    }
    const startLine = Math.min(previous.startLine, action.line);
    const endLine = Math.max(previous.endLine, action.line);
    if (!coversRange(action.hasLine, action.side, startLine, endLine)) {
      return withHint(
        state,
        `Lines ${startLine}–${endLine} include lines that are not in the loaded snapshot. Pick a range inside one loaded block.`,
      );
    }
    const selection: LineSelection = {
      side: action.side,
      startLine,
      endLine,
      extending: false,
    };
    const anchor = selectionToAnchor(action.fileId, selection);
    const previousKey = draftKey(state.editor);
    const carried = findDraft(state.drafts, previousKey);
    const nextEditor: ReviewEditor = { anchor, noteId: null, open: true };
    const nextKey = draftKey(nextEditor);
    const existing =
      nextKey === previousKey ? undefined : findDraft(state.drafts, nextKey);
    if (carried !== undefined && existing !== undefined) {
      return {
        ...state,
        selection,
        editor: nextEditor,
        hint: `A draft already exists on ${describeAnchor(anchor)}. Your earlier text stays as a separate draft on ${describeAnchor(carried.anchor)}.`,
      };
    }
    const drafts =
      carried === undefined || nextKey === previousKey
        ? state.drafts
        : upsertDraft(removeDraft(state.drafts, previousKey), {
            ...carried,
            key: nextKey,
            anchor,
          });
    return { ...state, selection, editor: nextEditor, drafts, hint: null };
  }
  const selection: LineSelection = {
    side: action.side,
    startLine: action.line,
    endLine: action.line,
    extending: false,
  };
  return {
    ...state,
    selection,
    editor: {
      anchor: selectionToAnchor(action.fileId, selection),
      noteId: null,
      open: true,
    },
    hint: null,
  };
}

export function reviewReducer(
  state: ReviewUiState,
  action: ReviewAction,
): ReviewUiState {
  switch (action.type) {
    case "selectTab":
      return { ...state, tab: action.tab, hint: null };
    case "openFiles":
      return { ...state, filesOpen: true, hint: null };
    case "closeFiles":
      return { ...state, filesOpen: false };
    case "selectFile":
      return {
        ...state,
        activeFileId: action.fileId,
        filesOpen: false,
        tab: "changes",
        selection: null,
        editor: null,
        hint: null,
      };
    case "tapLine":
      return reduceTapLine(state, action);
    case "openFileNote": {
      const anchor: ReviewAnchor = { kind: "file", fileId: action.fileId };
      return {
        ...state,
        selection: null,
        editor: { anchor, noteId: null, open: true },
        hint: null,
      };
    }
    case "editNote": {
      const note = state.notes.find(
        (candidate) => candidate.id === action.noteId,
      );
      if (note === undefined || note.status !== "draft") {
        return state;
      }
      return {
        ...state,
        selection: selectionFromAnchor(note.anchor),
        editor: { anchor: note.anchor, noteId: note.id, open: true },
        hint: null,
      };
    }
    case "resumeDraft": {
      const entry = findDraft(state.drafts, action.key);
      if (entry === undefined) {
        return state;
      }
      return {
        ...state,
        tab: "changes",
        activeFileId: entry.anchor.fileId,
        selection: selectionFromAnchor(entry.anchor),
        editor: { anchor: entry.anchor, noteId: entry.noteId, open: true },
        hint: null,
      };
    }
    case "setDraftText": {
      if (state.editor === null) {
        return state;
      }
      const key = draftKey(state.editor);
      if (action.text === "" && state.editor.noteId === null) {
        return { ...state, drafts: removeDraft(state.drafts, key) };
      }
      return {
        ...state,
        drafts: upsertDraft(state.drafts, {
          key,
          anchor: state.editor.anchor,
          noteId: state.editor.noteId,
          text: action.text,
        }),
        hint: null,
      };
    }
    case "closeEditor": {
      if (state.editor === null) {
        return state;
      }
      const hasDraft = findDraft(state.drafts, draftKey(state.editor));
      if (hasDraft === undefined) {
        return { ...state, editor: null, selection: null };
      }
      return { ...state, editor: { ...state.editor, open: false } };
    }
    case "discardDraft": {
      if (state.editor === null) {
        return state;
      }
      return {
        ...state,
        drafts: removeDraft(state.drafts, draftKey(state.editor)),
        editor: null,
        selection: null,
        hint: null,
      };
    }
    case "startExtend": {
      if (
        state.selection === null ||
        state.editor === null ||
        state.editor.noteId !== null
      ) {
        return state;
      }
      return {
        ...state,
        selection: { ...state.selection, extending: true },
        editor: { ...state.editor, open: false },
        hint: "Tap the last line of the range.",
      };
    }
    case "cancelExtend": {
      if (state.selection === null || state.editor === null) {
        return state;
      }
      return {
        ...state,
        selection: { ...state.selection, extending: false },
        editor: { ...state.editor, open: true },
        hint: null,
      };
    }
    case "saveNote": {
      const editor = state.editor;
      if (editor === null) {
        return state;
      }
      const body = getEditorText(state).trim();
      if (body === "") {
        return withHint(state, "Write a note before saving.");
      }
      const key = draftKey(editor);
      const base = {
        drafts: removeDraft(state.drafts, key),
        editor: null,
        selection: null,
        hint: null,
      };
      if (editor.noteId === null) {
        const note: ReviewNote = {
          id: `local-${state.nextNoteSeq}`,
          anchor: editor.anchor,
          body,
          status: "draft",
        };
        return {
          ...state,
          ...base,
          notes: [...state.notes, note],
          nextNoteSeq: state.nextNoteSeq + 1,
        };
      }
      return {
        ...state,
        ...base,
        notes: state.notes.map((note) =>
          note.id === editor.noteId ? { ...note, body } : note,
        ),
      };
    }
    case "deleteNote": {
      const index = state.notes.findIndex(
        (candidate) => candidate.id === action.noteId,
      );
      const note = state.notes[index];
      if (note === undefined || note.status !== "draft") {
        return state;
      }
      const editDraft = findDraft(state.drafts, `note:${note.id}`);
      return {
        ...state,
        notes: state.notes.filter((candidate) => candidate.id !== note.id),
        drafts: removeDraft(state.drafts, `note:${note.id}`),
        editor:
          state.editor !== null && state.editor.noteId === note.id
            ? null
            : state.editor,
        deleted: {
          note,
          index,
          draftText: editDraft === undefined ? null : editDraft.text,
        },
      };
    }
    case "undoDelete": {
      const deleted = state.deleted;
      if (deleted === null) {
        return state;
      }
      const notes = [...state.notes];
      notes.splice(Math.min(deleted.index, notes.length), 0, deleted.note);
      return {
        ...state,
        notes,
        drafts:
          deleted.draftText === null
            ? state.drafts
            : upsertDraft(state.drafts, {
                key: `note:${deleted.note.id}`,
                anchor: deleted.note.anchor,
                noteId: deleted.note.id,
                text: deleted.draftText,
              }),
        deleted: null,
      };
    }
    case "dismissUndo":
      return { ...state, deleted: null };
    case "dismissHint":
      return { ...state, hint: null };
  }
}
