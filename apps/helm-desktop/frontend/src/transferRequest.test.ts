import { expect, it } from "vitest";
import { CoreCommandGateway } from "./coreCommandGateway";
import type { Command, Query, QueryResult } from "./generated/api";
import { startingOperation } from "./queue/starting";

export function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((yes) => { resolve = yes; });
  return { promise, resolve };
}
export async function flush() { for (let n = 0; n < 20; n++) await Promise.resolve(); }
export function fixture() {
  const commands: Command[] = [];
  const queries: Query[] = [];
  let capture = 0;
  const send = async (command: Command): Promise<QueryResult | null> => {
    commands.push(command);
    if (typeof command !== "string" && "ConfirmTransfer" in command) {
      const c = command.ConfirmTransfer;
      return { TransferConfirmation: { validation: { ...c, resolved_destination: c.destination, refusal: null }, job: 73 } };
    }
    return null;
  };
  const query = async (q: Query): Promise<QueryResult> => {
    queries.push(q);
    if (typeof q !== "string" && "PrepareTransfer" in q) return { TransferDraft: {
      capture: ++capture, operation: q.PrepareTransfer.operation, count: 1, total_bytes: 12, destination: "/other",
      origin: { kind: "pane", pane: "left" },
    } };
    if (typeof q !== "string" && "ValidateTransfer" in q) return { TransferValidation: {
      ...q.ValidateTransfer, interpretation: "Directory", resolved_destination: q.ValidateTransfer.destination, refusal: null,
    } };
    return { TransferReleased: { capture: typeof q !== "string" && "ReleaseTransfer" in q ? q.ReleaseTransfer.capture : 0 } };
  };
  return { gateway: new CoreCommandGateway(send, query), commands, queries, query, send };
}

it("5.1 implicit resolved copy waits for confirmation and abandoning creates no command or Starting row", async () => {
  const f = fixture();
  await f.gateway.execute("file.copy");
  await flush();
  expect(f.commands).toEqual([]);
  expect(startingOperation()).toBeNull();
  expect(f.gateway.transfers.state()?.draft?.destination).toBe("/other");
  f.gateway.transfers.dismiss();
  await flush();
  expect(f.commands).toEqual([]);
  expect(f.queries.some(q => typeof q !== "string" && "ReleaseTransfer" in q)).toBe(true);
});

it("5.1 confirmation preserves move identity and edited destination once; explicit destinations stay direct", async () => {
  const f = fixture();
  await f.gateway.execute("file.move");
  await flush();
  f.gateway.transfers.edit("/edited");
  await flush();
  await Promise.all([f.gateway.transfers.confirm(), f.gateway.transfers.confirm()]);
  expect(f.commands).toEqual([{ ConfirmTransfer: { capture: 1, destination: "/edited", interpretation: "Directory" } }]);
  expect(f.queries[0]).toEqual({ PrepareTransfer: { operation: "Move" } });
  await f.gateway.execute("file.copy", { destination: { pane: "right", tab: 21 } });
  expect(f.commands.at(-1)).toEqual({ Execute: { id: "file.copy", args: { destination: { pane: "right", tab: 21 } } } });
});
