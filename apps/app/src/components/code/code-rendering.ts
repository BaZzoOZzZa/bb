import type { ReactNode } from "react";
import type {
  AnnotationSide,
  DiffLineAnnotation,
  SelectedLineRange,
} from "@pierre/diffs";
import type {
  CodeOverflowMode,
  DiffViewMode,
  ExperimentalDiffFullFileContents,
  SourceCodeLineRange,
} from "@get-bb/plugin-sdk";
import type { ParsedGitDiffFile } from "@bb/shared-ui/git-diff/parsing";
import type { DiffPresentation } from "@bb/shared-ui/git-diff/renderers";

export const DEFAULT_CODE_OVERFLOW: CodeOverflowMode = "scroll";
export const DEFAULT_DIFF_VIEW: DiffViewMode = "unified";

interface SourceCodePresentation {
  overflow: CodeOverflowMode;
  highlightedLines: SourceCodeLineRange | null;
}

export interface BbSourceCodeProps extends SourceCodePresentation {
  content: string;
  path: string;
  cacheKey?: string;
  className?: string;
  scrollToHighlightedLines?: boolean;
  onSelectionAddToChat?: (text: string) => void;
}

export interface BbDiffReviewAnnotationMeta {
  noteIds: readonly string[];
}

export type BbDiffReviewAnnotation =
  DiffLineAnnotation<BbDiffReviewAnnotationMeta>;

export interface BbDiffReviewLineTap {
  side: AnnotationSide;
  lineNumber: number;
}

export interface BbDiffReviewBinding {
  lineAnnotations: BbDiffReviewAnnotation[];
  selectedLines: SelectedLineRange | null;
  renderAnnotation: (annotation: BbDiffReviewAnnotation) => ReactNode;
  onLineTap: (tap: BbDiffReviewLineTap) => void;
}

export interface BbDiffProps extends DiffPresentation {
  file: ParsedGitDiffFile;
  patchText?: string;
  fullFileContents: ExperimentalDiffFullFileContents | null;
  className?: string;
  onSelectionAddToChat?: (text: string) => void;
  review?: BbDiffReviewBinding;
}
