// @vitest-environment jsdom
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { BbDiffReviewBinding } from "@/components/code/code-rendering";
import { MobileReview } from "./MobileReview";
import { BB1_SNAPSHOT, BB2_SNAPSHOT } from "./fixtures/snapshots";
import { BB2_STALE_SNAPSHOT } from "./fixtures/variants";

vi.mock("@/components/code/DiffHost", async () => {
  const React = await import("react");
  return {
    DiffHost: ({
      file,
      review,
    }: {
      file: { name: string };
      review?: BbDiffReviewBinding;
    }) =>
      React.createElement(
        "div",
        { "data-testid": "diff-host", "data-file": file.name },
        React.createElement(
          "button",
          {
            type: "button",
            onClick: () =>
              review?.onLineTap({ side: "additions", lineNumber: 3 }),
          },
          "tap added line 3",
        ),
        React.createElement(
          "button",
          {
            type: "button",
            onClick: () =>
              review?.onLineTap({ side: "deletions", lineNumber: 207 }),
          },
          "tap removed line 207",
        ),
        React.createElement(
          "button",
          {
            type: "button",
            onClick: () =>
              review?.onLineTap({ side: "additions", lineNumber: 30 }),
          },
          "tap added line 30",
        ),
        React.createElement(
          "button",
          {
            type: "button",
            onClick: () =>
              review?.onLineTap({ side: "additions", lineNumber: 9999 }),
          },
          "tap line outside the snapshot",
        ),
        review?.lineAnnotations.map((annotation) =>
          React.createElement(
            "div",
            { key: `${annotation.side}:${annotation.lineNumber}` },
            review.renderAnnotation(annotation),
          ),
        ),
      ),
  };
});

afterEach(() => {
  cleanup();
});

async function openFile(pathPattern: RegExp) {
  fireEvent.click(screen.getByRole("button", { name: /^Files/ }));
  fireEvent.click(await screen.findByRole("button", { name: pathPattern }));
}

describe("MobileReview", () => {
  it("keeps a half-typed note while its drawer closes and other files are opened", async () => {
    render(<MobileReview snapshot={BB2_SNAPSHOT} />);

    fireEvent.click(screen.getByText("tap added line 3"));
    const textbox = await screen.findByRole("textbox", { name: "Note text" });
    fireEvent.change(textbox, { target: { value: "check this wording" } });
    fireEvent.click(screen.getByRole("button", { name: "Close, keep draft" }));

    await openFile(/src\/main\.rs/);
    await openFile(/README\.md/);
    fireEvent.mouseDown(screen.getByRole("tab", { name: /Notes/ }), {
      button: 0,
      ctrlKey: false,
    });
    fireEvent.click(await screen.findByText("check this wording"));

    const resumed = await screen.findByRole("textbox", { name: "Note text" });
    expect(resumed).toHaveProperty("value", "check this wording");
    const drawer = screen.getByRole("dialog", { name: "Add a review note" });
    expect(within(drawer).getByText("new line 3")).toBeTruthy();
  });

  it("saves a note on a removed line as an old-side draft shown inline and in the notes list", async () => {
    render(<MobileReview snapshot={BB2_SNAPSHOT} />);
    await openFile(/src\/main\.rs/);

    fireEvent.click(screen.getByText("tap removed line 207"));
    const drawer = await screen.findByRole("dialog", {
      name: "Add a review note",
    });
    expect(within(drawer).getByText("old line 207")).toBeTruthy();
    fireEvent.change(
      await screen.findByRole("textbox", { name: "Note text" }),
      {
        target: { value: "why was the resolver dropped" },
      },
    );
    fireEvent.click(screen.getByRole("button", { name: "Save note as draft" }));

    const inline = await screen.findByText("why was the resolver dropped");
    expect(inline.closest("[data-review-note]")?.textContent).toContain(
      "Session draft, not sent",
    );
    expect(screen.getByRole("tab", { name: "Notes (1)" })).toBeTruthy();
  });

  it("refuses a line outside the loaded snapshot instead of opening a note", () => {
    render(<MobileReview snapshot={BB2_SNAPSHOT} />);

    fireEvent.click(screen.getByText("tap line outside the snapshot"));

    const statuses = screen
      .getAllByRole("status")
      .map((element) => element.textContent ?? "");
    expect(
      statuses.some((text) => text.includes("not in the loaded snapshot")),
    ).toBe(true);
    expect(screen.queryByRole("textbox", { name: "Note text" })).toBeNull();
  });

  it("offers only a file note for a file whose patch is not loaded", async () => {
    render(<MobileReview snapshot={BB2_SNAPSHOT} />);
    await openFile(/src\/outcome\.rs/);

    expect(screen.queryByTestId("diff-host")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "File note" }));
    const drawer = await screen.findByRole("dialog", {
      name: "Add a review note",
    });
    expect(within(drawer).getByText("Whole file")).toBeTruthy();
  });

  it("states stale, incomplete and offline conditions together", () => {
    render(<MobileReview snapshot={BB2_STALE_SNAPSHOT} connection="offline" />);

    const statuses = screen
      .getAllByRole("status")
      .map((element) => element.textContent ?? "");
    expect(statuses.some((text) => text.includes("offline"))).toBe(true);
    expect(statuses.some((text) => text.includes("Version 2 exists"))).toBe(
      true,
    );
    expect(statuses.some((text) => text.includes("cannot be accepted"))).toBe(
      true,
    );
  });

  it("keeps send, request-changes and accept disabled demos", async () => {
    render(<MobileReview snapshot={BB2_SNAPSHOT} />);

    fireEvent.click(screen.getByRole("button", { name: "Finish review" }));

    for (const label of [
      "Send notes (demo, disabled)",
      "Request changes (demo, disabled)",
      "Accept this version (demo, disabled)",
    ]) {
      const button = await screen.findByRole("button", { name: label });
      expect(button).toHaveProperty("disabled", true);
    }
  });

  it("refuses a range across unloaded lines and opens no note", async () => {
    render(<MobileReview snapshot={BB2_SNAPSHOT} />);
    await openFile(/src\/main\.rs/);

    fireEvent.click(screen.getByText("tap added line 3"));
    fireEvent.click(
      await screen.findByRole("button", { name: "Select range end" }),
    );
    fireEvent.click(screen.getByText("tap added line 30"));

    const statuses = screen
      .getAllByRole("status")
      .map((element) => element.textContent ?? "");
    expect(
      statuses.some((text) => text.includes("not in the loaded snapshot")),
    ).toBe(true);
    expect(screen.queryByRole("textbox", { name: "Note text" })).toBeNull();
  });

  it("restores a deleted draft note through Undo", async () => {
    render(<MobileReview snapshot={BB2_SNAPSHOT} />);
    fireEvent.click(screen.getByText("tap added line 3"));
    fireEvent.change(
      await screen.findByRole("textbox", { name: "Note text" }),
      {
        target: { value: "kept after undo" },
      },
    );
    fireEvent.click(screen.getByRole("button", { name: "Save note as draft" }));
    fireEvent.click(
      await screen.findByRole("button", { name: "Delete draft" }),
    );

    expect(screen.queryByText("kept after undo")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(await screen.findByText("kept after undo")).toBeTruthy();
  });

  it("keeps each version's session notes apart and says so when the snapshot changes", async () => {
    const { rerender } = render(<MobileReview snapshot={BB2_SNAPSHOT} />);
    fireEvent.click(screen.getByText("tap added line 3"));
    fireEvent.change(
      await screen.findByRole("textbox", { name: "Note text" }),
      {
        target: { value: "version one note" },
      },
    );
    fireEvent.click(screen.getByRole("button", { name: "Save note as draft" }));

    rerender(<MobileReview snapshot={BB1_SNAPSHOT} />);
    expect(screen.queryByText("version one note")).toBeNull();
    expect(
      screen
        .getAllByRole("status")
        .some((element) =>
          (element.textContent ?? "").includes("other versions"),
        ),
    ).toBe(true);

    rerender(<MobileReview snapshot={BB2_SNAPSHOT} />);
    expect(await screen.findByText("version one note")).toBeTruthy();
  });
});
