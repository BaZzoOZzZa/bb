// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { act } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { defaultResolvedCodeTheme } from "@bb/domain";
import { applyResolvedCodeTheme } from "@/lib/code-theme";
import { parseGitDiffFiles } from "@bb/shared-ui/git-diff/parsing";
import { POINTER_COARSE_QUERY } from "@bb/shared-ui/hooks/use-pointer-coarse";
import BbDiff from "./BbDiff";

interface RenderedOptions {
  theme: { dark: string; light: string };
  diffStyle: string;
  overflow: string;
  disableLineNumbers: boolean;
  disableFileHeader: boolean;
  expansionLineCount?: number;
  enableGutterUtility?: boolean;
  enableLineSelection?: boolean;
  controlledSelection?: boolean;
  onLineNumberClick?: (props: {
    annotationSide: "deletions" | "additions";
    lineNumber: number;
  }) => void;
}

interface RenderedFileDiffProps {
  selectedLines?: unknown;
  lineAnnotations?: unknown;
  renderAnnotation?: unknown;
}

const pierre = vi.hoisted(() => ({
  lastOptions: null as RenderedOptions | null,
  lastProps: null as RenderedFileDiffProps | null,
  lastFileDiff: null as object | null,
  processFileCalls: 0,
}));

vi.mock("@pierre/diffs", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@pierre/diffs")>();
  return {
    ...actual,
    processFile: (...args: Parameters<typeof actual.processFile>) => {
      pierre.processFileCalls += 1;
      return actual.processFile(...args);
    },
  };
});

vi.mock("@pierre/diffs/react", async () => {
  const React = await import("react");
  return {
    FileDiff: ({
      fileDiff,
      options,
      ...rest
    }: {
      fileDiff: object;
      options: RenderedOptions;
    } & RenderedFileDiffProps) => {
      pierre.lastFileDiff = fileDiff;
      pierre.lastOptions = options;
      pierre.lastProps = rest;
      return React.createElement("div", { "data-testid": "pierre-file-diff" });
    },
  };
});

const PATCH = [
  "diff --git a/src/app.ts b/src/app.ts",
  "--- a/src/app.ts",
  "+++ b/src/app.ts",
  "@@ -1,3 +1,3 @@",
  " const a = 1;",
  "-const b = 2;",
  "+const b = 3;",
  " const c = 4;",
  "",
].join("\n");

const FULL_FILE_CONTENTS = {
  old: {
    path: "src/app.ts",
    content: [
      "const a = 1;",
      "const b = 2;",
      "const c = 4;",
      "const oldTail = true;",
      "",
    ].join("\n"),
  },
  new: {
    path: "src/app.ts",
    content: [
      "const a = 1;",
      "const b = 3;",
      "const c = 4;",
      "const newTail = true;",
      "",
    ].join("\n"),
  },
};

function fixture() {
  const file = parseGitDiffFiles(PATCH)[0];
  if (file === undefined) throw new Error("fixture patch did not parse");
  return file;
}

beforeEach(() => {
  pierre.lastOptions = null;
  pierre.lastProps = null;
  pierre.lastFileDiff = null;
  pierre.processFileCalls = 0;
  applyResolvedCodeTheme(defaultResolvedCodeTheme);
});

afterEach(() => {
  cleanup();
  applyResolvedCodeTheme(defaultResolvedCodeTheme);
  vi.restoreAllMocks();
});

describe("BbDiff", () => {
  it("routes line number taps, selection and annotations through the review binding", async () => {
    const onLineTap = vi.fn();
    const review = {
      lineAnnotations: [
        {
          side: "deletions" as const,
          lineNumber: 2,
          metadata: { noteIds: ["n1"] },
        },
      ],
      selectedLines: { start: 2, end: 2, side: "deletions" as const },
      renderAnnotation: () => null,
      onLineTap,
    };
    render(
      <BbDiff
        file={fixture()}
        view="unified"
        overflow="scroll"
        showLineNumbers
        fullFileContents={null}
        onSelectionAddToChat={() => {}}
        review={review}
      />,
    );
    await screen.findByTestId("pierre-file-diff");

    expect(pierre.lastOptions?.controlledSelection).toBe(true);
    expect(pierre.lastOptions?.enableLineSelection).toBe(true);
    expect(pierre.lastOptions?.enableGutterUtility).toBe(false);
    expect(pierre.lastProps?.lineAnnotations).toBe(review.lineAnnotations);
    expect(pierre.lastProps?.selectedLines).toBe(review.selectedLines);
    expect(pierre.lastProps?.renderAnnotation).toBe(review.renderAnnotation);

    pierre.lastOptions?.onLineNumberClick?.({
      annotationSide: "deletions",
      lineNumber: 2,
    });
    expect(onLineTap).toHaveBeenCalledWith({
      side: "deletions",
      lineNumber: 2,
    });
  });

  it.each([
    { coarse: true, withReview: true, lineHeight: "44px" },
    { coarse: true, withReview: false, lineHeight: "18px" },
    { coarse: false, withReview: true, lineHeight: "18px" },
  ])(
    "uses a $lineHeight line height when coarse=$coarse and review=$withReview",
    async ({ coarse, withReview, lineHeight }) => {
      vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
        matches: query === POINTER_COARSE_QUERY && coarse,
        media: query,
        onchange: null,
        addListener: () => {},
        removeListener: () => {},
        addEventListener: () => {},
        removeEventListener: () => {},
        dispatchEvent: () => false,
      }));
      const { container } = render(
        <BbDiff
          file={fixture()}
          view="unified"
          overflow="scroll"
          showLineNumbers
          fullFileContents={null}
          review={
            withReview
              ? {
                  lineAnnotations: [],
                  selectedLines: null,
                  renderAnnotation: () => null,
                  onLineTap: () => {},
                }
              : undefined
          }
        />,
      );
      await screen.findByTestId("pierre-file-diff");
      const styled = container.querySelector<HTMLElement>(".max-w-full");
      expect(styled?.style.getPropertyValue("--diffs-line-height")).toBe(
        lineHeight,
      );
      if (lineHeight === "44px") {
        expect(
          styled?.style.getPropertyValue("--diffs-min-number-column-width"),
        ).toBe("24px");
      }
    },
  );

  it("keeps chat selection actions and ignores line taps without a review binding", async () => {
    render(
      <BbDiff
        file={fixture()}
        view="unified"
        overflow="scroll"
        showLineNumbers
        fullFileContents={null}
        onSelectionAddToChat={() => {}}
      />,
    );
    await screen.findByTestId("pierre-file-diff");

    expect(pierre.lastOptions?.enableGutterUtility).toBe(true);
    expect(pierre.lastOptions?.enableLineSelection).toBe(true);
    expect(pierre.lastOptions?.controlledSelection).toBe(false);
    expect(pierre.lastOptions?.onLineNumberClick).toBeUndefined();
  });

  it("follows the resolved code theme without any consumer watching the DOM", async () => {
    render(
      <BbDiff
        file={fixture()}
        view="unified"
        overflow="scroll"
        showLineNumbers
        fullFileContents={null}
      />,
    );
    await screen.findByTestId("pierre-file-diff");
    expect(pierre.lastOptions?.theme.dark).toBe(defaultResolvedCodeTheme.dark);

    act(() => {
      applyResolvedCodeTheme({
        dark: "custom-dark",
        light: "custom-light",
        files: {},
      });
    });

    expect(pierre.lastOptions?.theme).toEqual({
      dark: "custom-dark",
      light: "custom-light",
    });
  });

  it("enriches matching full contents and enables context expansion", async () => {
    render(
      <BbDiff
        file={fixture()}
        patchText={PATCH}
        view="unified"
        overflow="scroll"
        showLineNumbers
        fullFileContents={FULL_FILE_CONTENTS}
      />,
    );
    await screen.findByTestId("pierre-file-diff");

    expect(pierre.lastOptions?.expansionLineCount).toBe(30);
    expect(pierre.lastFileDiff).toMatchObject({
      isPartial: false,
      additionLines: expect.arrayContaining(["const newTail = true;\n"]),
    });
  });

  it("rejects full contents that do not match the patch", async () => {
    const file = fixture();
    render(
      <BbDiff
        file={file}
        patchText={PATCH}
        view="unified"
        overflow="scroll"
        showLineNumbers
        fullFileContents={{
          old: { path: "src/app.ts", content: "not the old file\n" },
          new: { path: "src/app.ts", content: "not the new file\n" },
        }}
      />,
    );
    await screen.findByTestId("pierre-file-diff");

    expect(pierre.lastFileDiff).toBe(file);
    expect(pierre.lastOptions).not.toHaveProperty("expansionLineCount");
  });

  it("does not reparse when a new wrapper carries the same primitive contents", async () => {
    const file = fixture();
    const { rerender } = render(
      <BbDiff
        file={file}
        patchText={PATCH}
        view="unified"
        overflow="scroll"
        showLineNumbers
        fullFileContents={FULL_FILE_CONTENTS}
      />,
    );
    await screen.findByTestId("pierre-file-diff");
    const firstResolvedFile = pierre.lastFileDiff;
    expect(pierre.processFileCalls).toBe(1);

    rerender(
      <BbDiff
        file={file}
        patchText={PATCH}
        view="unified"
        overflow="scroll"
        showLineNumbers
        fullFileContents={{
          old: { ...FULL_FILE_CONTENTS.old },
          new: { ...FULL_FILE_CONTENTS.new },
        }}
      />,
    );

    expect(pierre.lastFileDiff).toBe(firstResolvedFile);
    expect(pierre.processFileCalls).toBe(1);
  });

  it("maps semantic presentation onto the renderer's options", async () => {
    render(
      <BbDiff
        file={fixture()}
        view="split"
        overflow="wrap"
        showLineNumbers={false}
        fullFileContents={null}
      />,
    );
    await screen.findByTestId("pierre-file-diff");

    expect(pierre.lastOptions?.diffStyle).toBe("split");
    expect(pierre.lastOptions?.overflow).toBe("wrap");
    expect(pierre.lastOptions?.disableLineNumbers).toBe(true);
    expect(pierre.lastOptions?.disableFileHeader).toBe(true);
  });
});
