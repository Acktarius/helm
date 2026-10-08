import type { JobInfo } from "../generated/api";
import { ConflictCard } from "./ConflictCard";
import type { QueueStore } from "./store";

/** Shell wiring for the rendered observation and the ordinary queue dispatcher. */
export function QueueConflictCard(props: { job: JobInfo | null | undefined; queue: QueueStore }) {
  return (
    <ConflictCard
      job={props.job}
      onDismiss={() => props.queue.dismissConflict()}
      onResolve={(decision, applyToAll, observed) => {
        void props.queue.resolveConflict(observed.id, decision, applyToAll, observed.generation);
      }}
    />
  );
}
