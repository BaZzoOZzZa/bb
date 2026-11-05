import { useMemo } from "react";
import type { ExperimentalDiffFullFileContents } from "@get-bb/plugin-sdk";
import { PluginReplacementSlot } from "@/components/plugin/PluginReplacementSlot";
import type { ParsedGitDiffFile } from "@bb/shared-ui/git-diff/parsing";
import { buildFileDiffPatchText } from "@bb/shared-ui/git-diff/patch-text";
import { BbDiffSplit } from "./BbDiffSplit";
import { useDiffRendererReplacement } from "./codeRendererProvider";
import {
  DEFAULT_CODE_OVERFLOW,
  DEFAULT_DIFF_VIEW,
  type BbDiffReviewBinding,
} from "./code-rendering";
import type { DiffPresentation } from "@bb/shared-ui/git-diff/renderers";
import type { PluginDiffRendererSlot } from "@/lib/plugin-slots";
import type { ResolvedReplacement } from "@/lib/plugin-slot-resolvers";

const DIFF_RENDERER_SLOT_KIND = "diffRenderer";
const ORIGINAL_DIFF_RENDERER: ResolvedReplacement<PluginDiffRendererSlot> = {
  kind: "owner",
};

interface DiffHostProps extends Partial<DiffPresentation> {
  file: ParsedGitDiffFile;
  patchText?: string;
  fullFileContents: ExperimentalDiffFullFileContents | null;
  className?: string;
  onSelectionAddToChat?: (text: string) => void;
  review?: BbDiffReviewBinding;
}

export function DiffHost({
  file,
  patchText,
  fullFileContents,
  view = DEFAULT_DIFF_VIEW,
  overflow = DEFAULT_CODE_OVERFLOW,
  showLineNumbers = true,
  className,
  onSelectionAddToChat,
  review,
}: DiffHostProps) {
  const preferredReplacement = useDiffRendererReplacement();
  const replacement =
    review === undefined ? preferredReplacement : ORIGINAL_DIFF_RENDERER;
  const isReplaced = replacement.kind === "plugin";
  const semanticPatch = useMemo(
    () => (isReplaced ? (patchText ?? buildFileDiffPatchText(file)) : ""),
    [file, isReplaced, patchText],
  );

  const original = (
    <BbDiffSplit
      file={file}
      patchText={patchText}
      fullFileContents={fullFileContents}
      view={view}
      overflow={overflow}
      showLineNumbers={showLineNumbers}
      className={className}
      onSelectionAddToChat={onSelectionAddToChat}
      review={review}
    />
  );

  return (
    <PluginReplacementSlot
      replacement={replacement}
      original={original}
      slotKind={DIFF_RENDERER_SLOT_KIND}
    >
      {(slot, BoundOriginal) => (
        <div className={className}>
          <slot.component
            patch={semanticPatch}
            path={file.name}
            view={view}
            overflow={overflow}
            showLineNumbers={showLineNumbers}
            experimental_fullFileContents={fullFileContents}
            Original={BoundOriginal}
          />
        </div>
      )}
    </PluginReplacementSlot>
  );
}
