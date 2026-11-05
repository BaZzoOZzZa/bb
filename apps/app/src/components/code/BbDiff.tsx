import { DiffLoadingSkeleton } from "@bb/shared-ui/diff-loading-skeleton";
import { usePointerCoarse } from "@bb/shared-ui/hooks/use-pointer-coarse";
import {
  useCallback,
  useMemo,
  useRef,
  type CSSProperties,
  type ReactNode,
} from "react";
import type { FileDiffOptions, SelectedLineRange } from "@pierre/diffs";
import { FileDiff as DiffView } from "@pierre/diffs/react";
import { usePierreLineSelectionActions } from "@/components/git-diff/PierreLineSelectionActions.js";
import { PierreWorkerPoolBoundary } from "@/lib/pierre-worker-pool-boundary";
import { useRequirePierreWorkerPool } from "@/lib/pierre-worker-pool-gate";
import { usePierreStrictModeRecoveryOptions } from "@/lib/pierre-strict-mode-recovery";
import {
  buildFileDiffPatchText,
  buildDiffDomSelectionText,
  buildDiffLineSelectionText,
} from "@bb/shared-ui/git-diff/patch-text";
import { enrichGitDiffFileForContext } from "@bb/shared-ui/git-diff/parsing";
import { useResolvedCodeThemePair } from "@/lib/code-theme";
import { usePreferredTheme } from "@/hooks/useTheme";
import { cn } from "@bb/shared-ui/lib/utils";
import type { BbDiffProps, BbDiffReviewAnnotationMeta } from "./code-rendering";

const DIFF_VIEW_STYLE = {
  "--diffs-font-size": "12px",
  "--diffs-line-height": "18px",
} as CSSProperties;

const REVIEW_TOUCH_VIEW_STYLE = {
  "--diffs-font-size": "12px",
  "--diffs-line-height": "44px",
  "--diffs-min-number-column-width": "24px",
} as CSSProperties;

const DEFAULT_DIFF_EXPANSION_LINE_COUNT = 30;

function ReviewDiffViewFrame({ children }: { children: ReactNode }) {
  const isPointerCoarse = usePointerCoarse();
  return (
    <div
      className="w-full max-w-full"
      style={isPointerCoarse ? REVIEW_TOUCH_VIEW_STYLE : DIFF_VIEW_STYLE}
    >
      {children}
    </div>
  );
}

function DiffViewFrame({
  isReview,
  children,
}: {
  isReview: boolean;
  children: ReactNode;
}) {
  if (isReview) {
    return <ReviewDiffViewFrame>{children}</ReviewDiffViewFrame>;
  }
  return (
    <div className="w-full max-w-full" style={DIFF_VIEW_STYLE}>
      {children}
    </div>
  );
}

function BbDiff({
  file,
  patchText,
  fullFileContents,
  view,
  overflow,
  showLineNumbers,
  className,
  onSelectionAddToChat,
  review,
}: BbDiffProps) {
  const oldPath = fullFileContents?.old.path;
  const oldContent = fullFileContents?.old.content;
  const newPath = fullFileContents?.new.path;
  const newContent = fullFileContents?.new.content;
  const resolvedFile = useMemo(() => {
    if (
      oldPath === undefined ||
      oldContent === undefined ||
      newPath === undefined ||
      newContent === undefined
    ) {
      return file;
    }
    return enrichGitDiffFileForContext({
      fileDiff: file,
      oldFile: { name: oldPath, contents: oldContent },
      newFile: { name: newPath, contents: newContent },
      patchText: patchText ?? buildFileDiffPatchText(file),
    });
  }, [file, newContent, newPath, oldContent, oldPath, patchText]);
  const expansionLineCount =
    resolvedFile !== file && resolvedFile.isPartial === false
      ? DEFAULT_DIFF_EXPANSION_LINE_COUNT
      : undefined;
  const containerRef = useRef<HTMLDivElement>(null);
  const codeTheme = useResolvedCodeThemePair();
  const themeType = usePreferredTheme();
  const buildSelectionText = useCallback(
    (range: SelectedLineRange) =>
      buildDiffLineSelectionText({
        displayStyle: view,
        fileDiff: resolvedFile,
        range,
      }),
    [resolvedFile, view],
  );
  const buildFallbackSelectionText = useCallback(
    ({
      containerElement,
    }: {
      containerElement: HTMLElement | null;
      range: SelectedLineRange;
    }) =>
      buildDiffDomSelectionText({ containerElement, fileDiff: resolvedFile }),
    [resolvedFile],
  );
  const isChatSelectionEnabled =
    onSelectionAddToChat !== undefined && review === undefined;
  const onReviewLineTap = review?.onLineTap;
  const lineSelectionActions = usePierreLineSelectionActions({
    buildFallbackSelectionText,
    buildSelectionText,
    containerRef,
    enabled: isChatSelectionEnabled,
    onSelectionAddToChat,
  });
  const baseOptions = useMemo<FileDiffOptions<BbDiffReviewAnnotationMeta>>(
    () => ({
      diffStyle: view,
      overflow,
      disableLineNumbers: !showLineNumbers,
      disableFileHeader: true,
      ...(expansionLineCount === undefined ? {} : { expansionLineCount }),
      themeType,
      theme: codeTheme,
      enableGutterUtility: isChatSelectionEnabled,
      enableLineSelection:
        isChatSelectionEnabled || onReviewLineTap !== undefined,
      controlledSelection: onReviewLineTap !== undefined,
      lineHoverHighlight:
        isChatSelectionEnabled || onReviewLineTap !== undefined
          ? "number"
          : "disabled",
      onGutterUtilityClick: isChatSelectionEnabled
        ? lineSelectionActions.onGutterUtilityClick
        : undefined,
      onLineNumberClick:
        onReviewLineTap === undefined
          ? undefined
          : (props) =>
              onReviewLineTap({
                side: props.annotationSide,
                lineNumber: props.lineNumber,
              }),
      onLineSelectionChange: lineSelectionActions.onLineSelectionChange,
      onLineSelectionEnd: lineSelectionActions.onLineSelectionEnd,
      onLineSelectionStart: lineSelectionActions.onLineSelectionStart,
    }),
    [
      codeTheme,
      expansionLineCount,
      isChatSelectionEnabled,
      lineSelectionActions.onGutterUtilityClick,
      lineSelectionActions.onLineSelectionChange,
      lineSelectionActions.onLineSelectionEnd,
      lineSelectionActions.onLineSelectionStart,
      onReviewLineTap,
      overflow,
      showLineNumbers,
      themeType,
      view,
    ],
  );
  const options = usePierreStrictModeRecoveryOptions(baseOptions);
  const isWorkerPoolReady = useRequirePierreWorkerPool();
  if (!isWorkerPoolReady) {
    return <DiffLoadingSkeleton />;
  }
  return (
    <div
      ref={containerRef}
      className={cn("overflow-x-auto", className)}
      onPointerDownCapture={lineSelectionActions.onPointerDownCapture}
      onPointerMoveCapture={lineSelectionActions.onPointerMoveCapture}
      onPointerUpCapture={lineSelectionActions.onPointerUpCapture}
    >
      <DiffViewFrame isReview={review !== undefined}>
        <PierreWorkerPoolBoundary>
          <DiffView
            fileDiff={resolvedFile}
            options={options}
            selectedLines={
              review === undefined
                ? lineSelectionActions.selectedRange
                : review.selectedLines
            }
            lineAnnotations={review?.lineAnnotations}
            renderAnnotation={review?.renderAnnotation}
          />
        </PierreWorkerPoolBoundary>
      </DiffViewFrame>
      {lineSelectionActions.menu}
    </div>
  );
}

export default BbDiff;
