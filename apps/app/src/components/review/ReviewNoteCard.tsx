import { Button } from "@bb/shared-ui/button";
import { Pill } from "@bb/shared-ui/pill";
import { describeAnchor } from "./review-anchor";
import type { ReviewNote } from "./review-types";

interface ReviewNoteCardProps {
  note: ReviewNote;
  onEdit: (noteId: string) => void;
  onDelete: (noteId: string) => void;
}

export function ReviewNoteCard({
  note,
  onEdit,
  onDelete,
}: ReviewNoteCardProps) {
  const isDraft = note.status === "draft";
  return (
    <article
      data-review-note={note.id}
      className="flex flex-col gap-2 rounded-lg border border-border bg-background p-3 text-sm"
    >
      <header className="flex flex-wrap items-center gap-2">
        <Pill variant={isDraft ? "outline" : "secondary"}>
          {isDraft ? "Draft on this device, not sent" : "Saved (fixture)"}
        </Pill>
        <span className="text-xs text-muted-foreground">
          {describeAnchor(note.anchor)}
        </span>
      </header>
      <p className="whitespace-pre-wrap break-words">{note.body}</p>
      {isDraft ? (
        <div className="flex gap-2">
          <Button
            variant="outline"
            size="sm"
            className="min-h-11 flex-1"
            onClick={() => onEdit(note.id)}
          >
            Edit
          </Button>
          <Button
            variant="outline"
            size="sm"
            className="min-h-11 flex-1"
            onClick={() => onDelete(note.id)}
          >
            Delete draft
          </Button>
        </div>
      ) : null}
    </article>
  );
}
