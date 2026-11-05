import { Button } from "@bb/shared-ui/button";
import { PersistentResponsiveDrawerShell } from "@bb/shared-ui/responsive-overlay";

interface ReviewFinishDrawerProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  taskKey: string;
  shortHeadSha: string;
  incompleteFileCount: number;
  draftCount: number;
  failedCheckCount: number;
  isStale: boolean;
}

const DEMO_ACTIONS = [
  "Send notes",
  "Request changes",
  "Accept this version",
] as const;

export function ReviewFinishDrawer({
  open,
  onOpenChange,
  taskKey,
  shortHeadSha,
  incompleteFileCount,
  draftCount,
  failedCheckCount,
  isStale,
}: ReviewFinishDrawerProps) {
  return (
    <PersistentResponsiveDrawerShell
      open={open}
      onOpenChange={onOpenChange}
      srLabel="Finish review"
    >
      <div
        data-review-finish-drawer=""
        className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pb-4"
      >
        <h2 className="text-sm font-medium">
          Finish review of {taskKey} at {shortHeadSha}
        </h2>
        <ul className="flex flex-col gap-1 text-sm">
          <li>{draftCount} session draft notes (lost on reload)</li>
          <li>{incompleteFileCount} files not fully loaded</li>
          <li>{failedCheckCount} failed checks</li>
          {isStale ? <li>A newer version exists</li> : null}
        </ul>
        <p role="status" className="text-xs text-muted-foreground">
          Demo only. These actions stay disabled until the review service and
          the session action proof exist. Viewing, notes and tests never accept
          a version.
        </p>
        <div className="flex flex-col gap-2">
          {DEMO_ACTIONS.map((label) => (
            <Button
              key={label}
              variant="outline"
              className="min-h-11"
              disabled
              aria-disabled="true"
            >
              {label} (demo, disabled)
            </Button>
          ))}
        </div>
      </div>
    </PersistentResponsiveDrawerShell>
  );
}
