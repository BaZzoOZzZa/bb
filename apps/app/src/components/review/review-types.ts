export type ReviewSide = "old" | "new";

export type ReviewAnchor =
  | { kind: "file"; fileId: string }
  | {
      kind: "lineRange";
      fileId: string;
      side: ReviewSide;
      startLine: number;
      endLine: number;
    };

export type ReviewFileChangeKind = "added" | "modified" | "deleted" | "renamed";

export type ReviewFileLoadState =
  | { kind: "loaded" }
  | { kind: "partial"; reason: string }
  | { kind: "not_loaded"; reason: string };

export interface ReviewFile {
  id: string;
  path: string;
  previousPath: string | null;
  changeKind: ReviewFileChangeKind;
  insertions: number;
  deletions: number;
  patch: string | null;
  load: ReviewFileLoadState;
}

export type ReviewCheckStatus = "passed" | "failed" | "not_run";

export type ReviewCheckSource = "demo" | "reported";

export interface ReviewCheck {
  id: string;
  label: string;
  status: ReviewCheckStatus;
  source: ReviewCheckSource;
  detail: string;
}

export interface ReviewSnapshot {
  taskKey: string;
  title: string;
  versionOrdinal: number;
  newerVersionOrdinal: number | null;
  baseSha: string;
  headSha: string;
  files: readonly ReviewFile[];
  checks: readonly ReviewCheck[];
}

export type ReviewConnection = "online" | "offline";

export type ReviewNoteStatus = "draft" | "saved";

export interface ReviewNote {
  id: string;
  anchor: ReviewAnchor;
  body: string;
  status: ReviewNoteStatus;
}

export type ReviewTab = "changes" | "notes" | "checks";
