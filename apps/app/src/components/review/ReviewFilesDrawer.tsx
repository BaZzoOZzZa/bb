import {
  PersistentResponsiveDrawerShell,
  useResponsiveDrawerRealization,
} from "@bb/shared-ui/responsive-overlay";
import { Pill } from "@bb/shared-ui/pill";
import { cn } from "@bb/shared-ui/lib/utils";
import type { ReviewFile, ReviewNote } from "./review-types";

interface ReviewFilesDrawerProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  files: readonly ReviewFile[];
  notes: readonly ReviewNote[];
  draftFileIds: ReadonlySet<string>;
  malformedFileIds: ReadonlySet<string>;
  activeFileId: string;
  onSelectFile: (fileId: string) => void;
}

function describeLoad(file: ReviewFile): string | null {
  switch (file.load.kind) {
    case "loaded":
      return null;
    case "partial":
      return "Partial";
    case "not_loaded":
      return "Not loaded";
  }
}

export function ReviewFilesDrawer({
  open,
  onOpenChange,
  files,
  notes,
  draftFileIds,
  malformedFileIds,
  activeFileId,
  onSelectFile,
}: ReviewFilesDrawerProps) {
  const { isContentRealized } = useResponsiveDrawerRealization({ open });
  return (
    <PersistentResponsiveDrawerShell
      open={open}
      onOpenChange={onOpenChange}
      srLabel="Files in this review"
    >
      <div
        data-review-files-drawer=""
        className="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto px-3 pb-3"
      >
        <h2 className="px-1 pb-1 text-sm font-medium">
          Files ({files.length})
        </h2>
        {isContentRealized ? (
          <ul className="flex flex-col gap-1">
            {files.map((file, index) => {
              const noteCount = notes.filter(
                (note) => note.anchor.fileId === file.id,
              ).length;
              const loadLabel = describeLoad(file);
              const isActive = file.id === activeFileId;
              return (
                <li key={file.id}>
                  <button
                    type="button"
                    aria-current={isActive ? "true" : undefined}
                    onClick={() => onSelectFile(file.id)}
                    className={cn(
                      "flex min-h-12 w-full flex-col gap-1 rounded-md border border-transparent px-3 py-2 text-left",
                      isActive ? "border-border bg-state-active" : "",
                    )}
                  >
                    <span className="break-all text-sm">
                      {index + 1}. {file.path}
                    </span>
                    <span className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                      <span>{file.changeKind}</span>
                      <span>
                        +{file.insertions} −{file.deletions}
                      </span>
                      {loadLabel === null ? null : (
                        <Pill variant="destructive" size="sm">
                          {loadLabel}
                        </Pill>
                      )}
                      {malformedFileIds.has(file.id) ? (
                        <Pill variant="destructive" size="sm">
                          Malformed patch
                        </Pill>
                      ) : null}
                      {noteCount === 0 ? null : (
                        <Pill variant="secondary" size="sm">
                          {noteCount} {noteCount === 1 ? "note" : "notes"}
                        </Pill>
                      )}
                      {draftFileIds.has(file.id) ? (
                        <Pill variant="outline" size="sm">
                          Draft in progress
                        </Pill>
                      ) : null}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        ) : (
          <p className="px-1 text-sm text-muted-foreground">Loading files…</p>
        )}
      </div>
    </PersistentResponsiveDrawerShell>
  );
}
