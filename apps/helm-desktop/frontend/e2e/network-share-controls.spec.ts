/** Real WebKit DOM and native workspace checks; never trust shim locator assertions. */
import { readFile, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { createSmokeFixture } from "./helpers/fixture.ts";
import { startDesktopWithFixture, stopDesktop, type RunningDesktop } from "./helpers/app.ts";
import { expect, test } from "./fixtures.ts";
let desktop: RunningDesktop | undefined;
test.beforeAll(async () => {
  const fixture = await createSmokeFixture();
  await writeFile(fixture.settingsFile, 'version = 1\n[ui]\ntheme = "light"\nfirst_run_seen = true\n');
  await writeFile(join(fixture.isolation, "connections.toml"), '[[connection]]\nnickname = "Saved Storage"\nkind = "smb"\nhost = "atheneum.local"\nport = 445\nusername = ""\nshare = "storage"\nauto_reconnect = false\n');
  desktop = await startDesktopWithFixture(fixture, 45_000, {
    HELM_FAKE_CREDENTIALS: "1", HELM_UI_AUTORUN: "networking", HELM_NETWORKING_PLAYWRIGHT: "1",
  });
});
test.afterAll(async () => {
  if (desktop) { await stopDesktop(desktop.process); await rm(desktop.fixture.isolation, { recursive: true, force: true }); }
});
test.describe("network share controls", () => {
  test.use({ mode: "tauri" });
  test("browse, connect sibling, open directly, and disconnect one saved share", async ({ tauriPage }, testInfo) => {
    test.setTimeout(180_000);
    const page = await tauriPage.waitForWindow(w => w.label === "main" || w.visible, { timeout: 60_000 });
    const dom = (expression: string) => page.evaluate(expression);
    const exists = async (selector: string) => expect.poll(() => dom(`Boolean(document.querySelector(${JSON.stringify(selector)}))`)).toBe(true);
    const click = async (selector: string) => {
      await exists(selector);
      await dom(`(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!(el instanceof HTMLElement)) throw Error('missing click target'); el.click(); })()`);
    };
    const query = (name: string) => dom(`window.__TAURI_INTERNALS__.invoke("run_query", {query: ${JSON.stringify(name)}})`) as Promise<any>;
    const fill = async (id: string, value: string) => {
      await exists(`[data-testid="${id}"]`);
      await dom(`(() => { const el = document.querySelector('[data-testid="${id}"]'); el.value = ${JSON.stringify(value)}; el.dispatchEvent(new InputEvent('input', {bubbles:true})); })()`);
    };
    const storage = '[data-share-address="smb://atheneum.local/storage"]';
    const publicShare = '[data-share-address="smb://atheneum.local/Public"]';
    const server = '[data-server-host="atheneum.local"]';
    const openPlaces = async (side: "left" | "right") => {
      await page.keyboard.press(side === "left" ? "Alt+F1" : "Alt+F2");
      await exists('[data-testid="locations-overlay"]');
    };
    const paneMarker = async (side: string, marker: string) => {
      await expect.poll(() => dom(`document.querySelector('[data-testid="pane-${side}-rows"]')?.textContent ?? ''`)).toContain(marker);
      const workspace = (await query("Workspace")).Workspace;
      const pane = workspace[side];
      const tab = pane.tabs.find((t: any) => t.tab === pane.active_tab);
      const listing = await dom(`window.__TAURI_INTERNALS__.invoke('run_query', {query:{ListWindow:{tab:${tab.tab},offset:0,len:32}}})`) as any;
      expect(listing.Window.rows.map((r: any) => r.name)).toContain(marker);
      return tab.path;
    };
    await exists('[data-testid="pane-left"]');
    expect(await dom("document.documentElement.getAttribute('data-theme')")).toBe("light");
    const before = (await query("Connections")).Connections;
    const savedFile = join(desktop!.fixture.isolation, "connections.toml");
    const savedBytes = await readFile(savedFile, "utf8");
    await openPlaces("left");
    await exists(server);
    expect(await dom(`document.querySelector('${server}').textContent`)).toContain("Browse shares");
    expect(await dom(`document.querySelector('${storage} .locations-menu__row-action').textContent`)).toBe("");
    await click(`${storage} .network-places__primary`);
    const storagePath = await paneMarker("left", process.env.HELM_NETWORK_EXPECTED_MARKER ?? "storage-marker.txt");
    await openPlaces("right");
    await click(server);
    await exists(`${publicShare} .network-places__primary`);
    const boxes = await dom(`(() => { const row = document.querySelector('${publicShare}'); const a = row.querySelector('.locations-menu__row-action').getBoundingClientRect(); const b = row.querySelector('.network-places__actions-button').getBoundingClientRect(); return {connect:{x:a.x,y:a.y,width:a.width,height:a.height},actions:{x:b.x,y:b.y,width:b.width,height:b.height},centerDelta:Math.abs(a.y+a.height/2-b.y-b.height/2)}; })()`) as any;
    expect(boxes.connect.height).toBeGreaterThan(0);
    expect(boxes.centerDelta).toBeLessThanOrEqual(2);
    await writeFile(testInfo.outputPath("share-alignment.json"), JSON.stringify(boxes, null, 2));
    await page.screenshot({ path: testInfo.outputPath("network-shares.png") });
    // Keyboard handlers must change the actual DOM focus and menu state.
    await dom(`document.querySelector('${publicShare} .network-places__primary').focus()`);
    await page.keyboard.press("Shift+F10");
    await exists(`${publicShare} [data-share-actions]`);
    expect(await dom(`document.activeElement?.closest('[data-share-actions]') !== null`)).toBe(true);
    await page.keyboard.press("Escape");
    expect(await dom(`document.querySelector('[data-share-actions]') === null`)).toBe(true);
    await page.keyboard.press("ArrowLeft");
    await exists(server);
    expect(await dom(`document.activeElement?.getAttribute('data-server-host')`)).toBe("atheneum.local");
    // The bridge dispatches untrusted keys, so browser-default button Enter
    // cannot be exercised here. Activate the real focused button explicitly.
    await click(server);
    await exists(`${publicShare} .network-places__primary`);
    await click(`${publicShare} .network-places__primary`);
    const publicPath = await paneMarker("right", "public-marker.txt");
    expect(publicPath).not.toBe(storagePath);
    expect((await query("Connections")).Connections).toEqual(before);
    await openPlaces("left");
    await click(server);
    await exists('[data-testid="network-back"]');
    await click(`${storage} .network-places__actions-button`);
    await dom(`(() => { const b = [...document.querySelectorAll('${storage} [data-share-actions] button')].find(b => b.textContent.trim() === 'Disconnect'); if (!b || b.disabled) throw Error('Disconnect unavailable'); b.click(); })()`);
    await expect.poll(async () => {
      const snapshot = (await query("NetworkShares")).NetworkShares;
      return snapshot.servers.find((s: any) => s.host === "atheneum.local")?.shares.find((s: any) => s.share === "storage")?.mounts.length;
    }).toBe(0);
    await expect.poll(() => dom(`document.querySelector('${storage} .network-places__primary')?.textContent ?? ''`)).toContain("Not connected · Saved");
    expect(await dom(`document.querySelector('${storage} .locations-menu__row-action')?.textContent`)).toBe("Connect");
    expect(await dom(`document.querySelector('${storage} .network-places__primary')?.disabled`)).toBe(false);
    expect(await readFile(savedFile, "utf8")).toBe(savedBytes);
    const savedAfter = (await query("Connections")).Connections;
    expect(savedAfter).toHaveLength(1);
    expect(savedAfter[0]).toMatchObject({nickname:"Saved Storage", host:"atheneum.local", share:"storage", auto_reconnect:false});
    const workspace = (await query("Workspace")).Workspace;
    expect(workspace.left.tabs.find((t: any) => t.tab === workspace.left.active_tab).path).not.toBe(storagePath);
    expect(await paneMarker("right", "public-marker.txt")).toBe(publicPath);
    // Returning from the server view must reconcile the root popup too: an
    // unmounted saved share stays in the server view, not connected shortcuts.
    await click('[data-testid="network-back"]');
    await exists(server);
    await expect.poll(() => dom(`document.querySelectorAll('${storage}').length`)).toBe(0);
    await expect.poll(() => dom(`(() => {
      const rows = [...document.querySelectorAll('[aria-label="Mounted and saved locations"] .locations-menu__row')];
      return rows.filter(row => row.querySelector('.locations-menu__row-id')?.textContent === ${JSON.stringify(storagePath)}
        || row.getAttribute('aria-label')?.startsWith('storage on atheneum.local:')).length;
    })()`)).toBe(0);
    await exists(`${publicShare} .network-places__primary`);
    expect(await dom(`[...document.querySelectorAll('${publicShare} .locations-menu__capacity')].at(-1)?.textContent`)).toBe("Connected");
    expect(await dom(`document.querySelector('${publicShare} .locations-menu__row-action')?.textContent`)).toBe("");
    await page.keyboard.press("Escape");
    await expect.poll(() => dom(`document.querySelector('[data-testid="locations-overlay"]') === null`)).toBe(true);
    await openPlaces("left");
    await click('[data-testid="add-network-location-action"]');
    await fill("network-location-address", "sftp://e2e-user@manual-e2e.local:2202/incoming");
    expect(await dom(`document.querySelector('[data-testid="network-location-username"]').value`)).toBe("e2e-user");
    expect(await dom(`document.querySelector('[data-testid="network-location-port"]').value`)).toBe("2202");
    expect(await dom(`document.querySelector('[data-testid="network-location-auto-reconnect"]').disabled`)).toBe(true);
    await click('[data-testid="network-location-save-location"]');
    await fill("network-location-nickname", "Acceptance SFTP");
    await click('[data-testid="network-location-auto-reconnect"]');
    await page.screenshot({ path: testInfo.outputPath("connect-dialog.png") });
    const beforeSave = (await query("Workspace")).Workspace;
    await click('[data-testid="network-location-save-only"]');
    await expect.poll(async () => (await query("Connections")).Connections.length).toBe(2);
    expect((await query("Connections")).Connections.find((c: any) => c.nickname === "Acceptance SFTP")).toMatchObject({host:"manual-e2e.local", port:2202, username:"e2e-user", remote_root:"/incoming", auto_reconnect:true, connected:false});
    expect((await query("Workspace")).Workspace).toEqual(beforeSave);
    await expect.poll(() => dom(`document.querySelector('[data-testid="add-network-location-overlay"]')?.textContent ?? ''`)).toContain("Saved. Not connected.");
    await click('[data-testid="network-location-close"]');
  });
});
