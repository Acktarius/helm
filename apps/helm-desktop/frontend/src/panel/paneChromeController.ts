import type { AddressedCommand, AddressedOutcome, CoreCommandGateway } from "../coreCommandGateway";

type EscapeIntent<C, W> = Omit<AddressedCommand<C, W>, "mutation" | "publish"> & {
  publish: AddressedCommand<C, W>["publish"];
  focusRows: () => void;
};

/** Pure controller seam; component event/focus wiring lands with pane chrome. */
export async function clearQuickFilterOnEscape<C, W>(
  gateway: CoreCommandGateway,
  intent: EscapeIntent<C, W>,
): Promise<AddressedOutcome> {
  const outcome = await gateway.addressed({
    pane: intent.pane,
    tab: intent.tab,
    mutation: { SetFilter: { pattern: "" } },
    refreshWorkspace: intent.refreshWorkspace,
    refetch: intent.refetch,
    publish: intent.publish,
  });
  if (outcome === "published") intent.focusRows();
  return outcome;
}
