import { type ReactNode, useState } from "react";

import { useApi } from "@/ipc/api-context";

import { MoveQuestion, type Question } from "./MoveQuestion";


/**
 * Asks before accounts go to another sync, or into or out of "this device only" (ADR-0059).
 * `confirmMove` answers at once when no account would change.
 */
export function useMoveConfirmation(): {
  confirmMove: (entryIds: string[], folderId: string | null) => Promise<boolean>;
  moveDialog: ReactNode;
} {
  const api = useApi();
  const [question, setQuestion] = useState<Question | null>(null);

  async function confirmMove(entryIds: string[], folderId: string | null) {
    const moves = await api.syncMoves(entryIds, folderId);
    if (moves.length === 0) {
      return true;
    }
    return new Promise<boolean>((resolve) =>
      setQuestion({
        moves,
        answer: (agreed) => {
          setQuestion(null);
          resolve(agreed);
        },
      }),
    );
  }

  return {
    confirmMove,
    moveDialog: question && <MoveQuestion {...question} />,
  };
}
