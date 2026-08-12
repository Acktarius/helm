import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { auditFilePanelChromeWiring } from "./filePanelChromeWiringAudit";
const panel = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");
const unit = readFileSync(new URL("./filePanelSortOrchestrator.ts", import.meta.url), "utf8");
const controller = readFileSync(new URL("./paneChromeController.ts", import.meta.url), "utf8");
const audit = (p = panel, u = unit, c = controller) => auditFilePanelChromeWiring(p, u, c);

describe("FilePanel breadcrumb/location production AST audit", () => {
  it("pins the actual shipped path", () => expect(audit()).toEqual([]));
  it("retains no-op and constant-target mutations", () => {
    expect(audit(panel.replace("navigateBreadcrumb(crumb.target)", "Promise.resolve()"))).not.toEqual([]);
    expect(audit(panel.replace("navigateBreadcrumb(crumb.target)", 'navigateBreadcrumb("/")'))).not.toEqual([]);
  });
  it("retains exact target, pane/id, connected/no-secret mutations", () => {
    expect(audit(panel, unit, controller.replace('id: "connections.connect"', 'id: "locations.connect"'))).not.toEqual([]);
    expect(audit(panel, unit, controller.replace('id: "locations.open"', 'id: "locations.connect"'))).not.toEqual([]);
    expect(audit(panel, unit, controller.replace("nickname: item.nickname, pane", 'nickname: item.nickname, pane: "left", password: "secret"'))).not.toEqual([]);
    expect(audit(panel, unit, controller.replace("path: target", 'path: target.split("/")[0]'))).not.toEqual([]);
    expect(audit(panel, unit, controller.replace('if (item.action === "none") return Promise.resolve("stale");', 'if (false) return Promise.resolve("stale");'))).not.toEqual([]);
  });
  it("retains visual glyph, exact live aria-current, and production action wiring mutations", () => {
    expect(audit(panel.replace('providerGlyph(snapshot().provider_kind).paths', 'providerGlyph("Unknown").paths'))).not.toEqual([]);
    expect(audit(panel.replace('aria-current={index() === snapshot().breadcrumbs.length - 1 ? "location" : undefined}', 'aria-current="location"'))).not.toEqual([]);
    const liveCurrentRemovedWithTopLevelDecoy = panel
      .replace('aria-current={index() === snapshot().breadcrumbs.length - 1 ? "location" : undefined}', "")
      .replace("export function FilePanel", 'const deadBreadcrumb = <button aria-current={index() === snapshot().breadcrumbs.length - 1 ? "location" : undefined} />;\nexport function FilePanel');
    expect(audit(liveCurrentRemovedWithTopLevelDecoy)).not.toEqual([]);
    expect(audit(panel.replace('activateLocation(item)', 'activateLocation(locations()[0]!)'))).not.toEqual([]);
    expect(audit(panel, unit.replace('if (options.locationMutated) options.locationMutated(commandId);', 'if (false) options.locationMutated?.(commandId);'))).not.toEqual([]);
  });
  it("retains hot-path location queries and hard-coded pane mutations", () => {
    expect(audit(panel, unit.replace('fetchPanelWindow(options.queryCore, tab, request)', 'fetchPanelProjection(options.queryCore, tab, request)'))).not.toEqual([]);
    expect(audit(panel, unit, controller.replace('nickname: item.nickname, pane', 'nickname: item.nickname, pane: "left"'))).not.toEqual([]);
  });
  it("pins every live FilePanel window trigger to the local window-only route", () => {
    expect(audit(panel.replace("await sortOrchestrator.fetchWindow(windowFor(viewport, listingTotal()));", "await sortOrchestrator.initial(windowFor(viewport, listingTotal()));"))).not.toEqual([]);
    expect(audit(panel.replace('onScroll={() => void fetchWindow()}', 'onScroll={() => void sortOrchestrator.initial(windowFor(currentViewport(), props.total))}'))).not.toEqual([]);
    expect(audit(panel.replace("void fetchWindow();", "void sortOrchestrator.fetch(windowFor(currentViewport(), props.total));"))).not.toEqual([]);
    expect(audit(panel.replace("() => void fetchWindow(true), { defer: true }", "() => void sortOrchestrator.initial(windowFor(currentViewport(), props.total)), { defer: true }"))).not.toEqual([]);
    expect(audit(panel.replace("void sortOrchestrator.initial(windowFor(currentViewport(), props.total))", "void fetchWindow(true)"))).not.toEqual([]);
    expect(audit(panel.replace("() => void sortOrchestrator.refreshLocations(), { defer: true }", "() => void fetchWindow(true), { defer: true }"))).not.toEqual([]);
  });
  it("does not accept dead descendant decoys for a mutated live route", () => {
    const mutated = panel.replace("await sortOrchestrator.fetchWindow(windowFor(viewport, listingTotal()));", "await sortOrchestrator.initial(windowFor(viewport, listingTotal()));")
      .replace("// A tab load owns", "if (false) { async function fetchWindow() { await sortOrchestrator.fetchWindow(windowFor(currentViewport(), props.total)); } }\n  // A tab load owns");
    expect(audit(mutated)).not.toEqual([]);
  });
  it("pins the durable pane-specific registry error lane and its exact retry route", () => {
    expect(audit(panel.replace("failLocations: setRegistryFailure", "failLocations: setFailure"))).not.toEqual([]);
    expect(audit(panel.replace("setRegistryFailure(null)", "setFailure(null)"))).not.toEqual([]);
    expect(audit(panel.replace("Listing remains available.", "Listing unavailable."))).not.toEqual([]);
    expect(audit(panel.replace("onClick={() => void sortOrchestrator.refreshLocations()}", "onClick={() => undefined}"))).not.toEqual([]);
    expect(audit(panel.replace("onClick={() => void sortOrchestrator.refreshLocations()}", "onClick={() => void sortOrchestrator.fetchWindow(windowFor(currentViewport(), props.total))}"))).not.toEqual([]);
    const liveRetryRemovedWithDeadDecoy = panel
      .replace('onClick={() => void sortOrchestrator.refreshLocations()}', 'onClick={() => undefined}')
      .replace("export function FilePanel", 'const deadRetry = <button onClick={() => void sortOrchestrator.refreshLocations()} />;\nexport function FilePanel');
    expect(audit(liveRetryRemovedWithDeadDecoy)).not.toEqual([]);
  });
  it("rejects dead and ambiguous breadcrumb subtrees in the live return", () => {
    const start = panel.indexOf('            <nav class="panel__breadcrumbs"');
    const end = panel.indexOf("            </nav>", start) + "            </nav>".length;
    const exactBreadcrumb = panel.slice(start, end);
    const withoutLiveCurrent = panel.replace(
      'aria-current={index() === snapshot().breadcrumbs.length - 1 ? "location" : undefined}',
      "",
    );
    const deadBeforeChrome = withoutLiveCurrent.replace(
      "      <Show when={chrome()}>",
      `      <Show when={false}>${exactBreadcrumb}</Show>
      <Show when={chrome()}>`,
    );
    const deadInsideChrome = withoutLiveCurrent.replace(
      '          return <div class="panel__chrome">',
      `          return <div class="panel__chrome"><Show when={false}>${exactBreadcrumb}</Show>`,
    );
    const duplicateDirectBreadcrumb = panel.replace(
      exactBreadcrumb,
      `${exactBreadcrumb}
${exactBreadcrumb}`,
    );

    expect(audit(deadBeforeChrome)).not.toEqual([]);
    expect(audit(deadInsideChrome)).not.toEqual([]);
    expect(audit(duplicateDirectBreadcrumb)).not.toEqual([]);
  });
  it("retains revision plus total and makes registry publication the sole clear lane", () => {
    expect(audit(panel.replace("[props.revision, props.total]", "props.revision"))).not.toEqual([]);
    expect(audit(panel.replace("setFailure(null);", "setFailure(null); setRegistryFailure(null);"))).not.toEqual([]);
    expect(audit(panel.replace("setFailure(null);", "setFailure(null); (setRegistryFailure)(null);"))).not.toEqual([]);
    expect(audit(panel.replace("setFailure(null);", "setFailure(null); (setRegistryFailure as typeof setRegistryFailure)!(null);"))).not.toEqual([]);
  });
});
