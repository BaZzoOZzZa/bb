import { Button } from "@bb/shared-ui/button";
import { Pill } from "@bb/shared-ui/pill";
import { PersistentResponsiveDrawerShell } from "@bb/shared-ui/responsive-overlay";
import { Textarea } from "@bb/shared-ui/textarea";
import { describeAnchor } from "./review-anchor";
import type { ContextLine } from "./review-patch-lines";
import type { ReviewAnchor, ReviewFile } from "./review-types";

interface ReviewNoteDrawerProps {
  open: boolean;
  anchor: ReviewAnchor | null;
  file: ReviewFile | null;
  isEditingExisting: boolean;
  canExtendRange: boolean;
  context: readonly ContextLine[];
  text: string;
  hint: string | null;
  onTextChange: (text: string) => void;
  onSave: () => void;
  onClose: () => void;
  onDiscard: () => void;
  onExtendRange: () => void;
}

export function ReviewNoteDrawer({
  open,
  anchor,
  file,
  isEditingExisting,
  canExtendRange,
  context,
  text,
  hint,
  onTextChange,
  onSave,
  onClose,
  onDiscard,
  onExtendRange,
}: ReviewNoteDrawerProps) {
  return (
    <PersistentResponsiveDrawerShell
      open={open}
      onOpenChange={(nextOpen) => {
        if (!nextOpen) {
          onClose();
        }
      }}
      srLabel="Add a review note"
    >
      <div
        data-review-note-drawer=""
        className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pb-4"
      >
        {anchor === null || file === null ? null : (
          <>
            <div className="flex flex-col gap-1">
              <h2 className="text-sm font-medium">
                {isEditingExisting ? "Edit note" : "New note"}
              </h2>
              <p className="break-all text-xs text-muted-foreground">
                {file.path}
              </p>
              <div className="flex items-center gap-2">
                <Pill variant="outline">{describeAnchor(anchor)}</Pill>
                {anchor.kind === "lineRange" ? (
                  <span className="text-xs text-muted-foreground">
                    {anchor.side === "old"
                      ? "Removed side of the diff"
                      : "Added or context side of the diff"}
                  </span>
                ) : null}
              </div>
            </div>
            {context.length === 0 ? null : (
              <pre
                aria-label="Selected lines"
                className="max-h-32 overflow-auto rounded-md border border-border bg-muted p-2 text-xs"
              >
                {context
                  .map((entry) => `${entry.line}  ${entry.text}`)
                  .join("\n")}
              </pre>
            )}
            <Textarea
              aria-label="Note text"
              value={text}
              onChange={(event) => onTextChange(event.target.value)}
              placeholder="Write a note"
              rows={4}
              enterKeyHint="done"
            />
            {hint === null ? null : (
              <p role="status" className="text-xs text-destructive">
                {hint}
              </p>
            )}
            <p className="text-xs text-muted-foreground">
              Pilot: notes exist only in this session. Reload, remount or the
              browser discarding this tab loses them. Nothing is sent to the
              agent or the server.
            </p>
            <div className="flex flex-col gap-2">
              <Button className="min-h-11" onClick={onSave}>
                Save note as draft
              </Button>
              <div className="flex gap-2">
                {canExtendRange ? (
                  <Button
                    variant="outline"
                    className="min-h-11 flex-1"
                    onClick={onExtendRange}
                  >
                    Select range end
                  </Button>
                ) : null}
                <Button
                  variant="outline"
                  className="min-h-11 flex-1"
                  onClick={onClose}
                >
                  Close, keep draft
                </Button>
              </div>
              <Button variant="ghost" className="min-h-11" onClick={onDiscard}>
                Discard draft
              </Button>
            </div>
          </>
        )}
      </div>
    </PersistentResponsiveDrawerShell>
  );
}
