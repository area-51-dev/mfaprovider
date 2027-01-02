import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { SyncMoveView } from "@/ipc/generated/SyncMoveView";

export type Question = { moves: SyncMoveView[]; answer: (agreed: boolean) => void };

const placeName = (sync: string | null) => (sync === null ? "this device only" : `sync ${sync}`);

export function MoveQuestion({ moves, answer }: Question) {
  return (
    <Dialog open onOpenChange={(open) => !open && answer(false)}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Change where this syncs?</DialogTitle>
          <DialogDescription>
            What leaves a sync is deleted from it, on your other devices too.
          </DialogDescription>
        </DialogHeader>
        <ul className="max-h-[50vh] list-disc overflow-auto pl-4">
          {moves.map((move, index) => (
            <li key={index}>
              {move.account}: from {placeName(move.from)} to {placeName(move.to)}
            </li>
          ))}
        </ul>
        <DialogFooter>
          <Button variant="outline" onClick={() => answer(false)}>
            Cancel
          </Button>
          <Button onClick={() => answer(true)}>Move</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
