import { describe, it, expect, vi } from "vitest";
import { ClipboardController } from "./controller";
import { CoreCommandGateway } from "../coreCommandGateway";
const source = {source_id: 21, pane: "left" as const, tab: 2, generation: 8, fallback_index: null};
const destination = {pane:"right" as const, tab:3, path:"/destination"};
const exported = { ...source, directory:"/source", entries:[{name:"a.txt",path:"/source/a.txt",os_path:"/source/a.txt"}] };
function deferred<T>() { let resolve!:(value:T)=>void; const promise=new Promise<T>(r=>{resolve=r}); return {promise,resolve}; }
function harness() {
 const send=vi.fn(async (_command:unknown)=>({JobQueued:4}));
 const gateway=new CoreCommandGateway(send);
 const native={write:vi.fn(async()=>{}), read:vi.fn(async()=>({Offer:{lease:1,files:{paths:["/source/a.txt"],cut:true}}})),finish:vi.fn(async()=>{}),reconcile:vi.fn(async()=>{})};
 const query=vi.fn(async (_q:unknown)=>({FileExport:exported}));
 const message=vi.fn();
 const controller=new ClipboardController({gateway,query,native,message,accepted:vi.fn()});
 return {controller,gateway,send,native,query,message};
}
describe("native clipboard orchestration",()=>{
 it("captures the rendered source before an asynchronous write and never rebuilds from new pane rows",async()=>{
  const h=harness();
  await h.controller.run("file.clipboard_cut",source,destination);
  expect(h.query).toHaveBeenCalledWith({ExportFiles:{...source,require_native:true}});
  expect(h.native.write).toHaveBeenCalledWith({Files:{paths:["/source/a.txt"],cut:true}});
  expect(h.send).not.toHaveBeenCalled();
 });
 it("holds only clipboard busy while owner read is pending; concurrent Paste creates one queued job",async()=>{
  const h=harness(); const waiting=deferred<any>(); h.native.read.mockReturnValueOnce(waiting.promise);
  const first=h.controller.run("file.clipboard_paste",source,destination);
  await h.controller.run("file.clipboard_paste",source,destination);
  await h.gateway.dispatch({Navigate:{path:"/elsewhere"}});
  expect(h.send).toHaveBeenCalledWith({Navigate:{path:"/elsewhere"}});
  waiting.resolve({Offer:{lease:7,files:{paths:["/source/a.txt"],cut:true}}});
  await first;
  expect(h.native.read).toHaveBeenCalledTimes(1);
  expect(h.send.mock.calls.filter(([c])=>"ImportFiles" in (c as object))).toHaveLength(1);
  expect(h.send).toHaveBeenLastCalledWith({ImportFiles:{destination,sources:["/source/a.txt"],intent:"Move",conflict:"Ask",error:"Continue"}});
  expect(h.native.finish).toHaveBeenCalledWith(7,4);
 });
 it("releases a refused import for retry and does not resume or resubmit a consumed Cut",async()=>{
  const h=harness(); h.send.mockRejectedValueOnce(new Error("Destination changed"));
  await h.controller.run("file.clipboard_paste",source,destination);
  expect(h.native.finish).toHaveBeenCalledWith(1,null);
  await h.controller.run("file.clipboard_paste",source,destination);
  expect(h.native.finish).toHaveBeenLastCalledWith(1,4);
  h.native.read.mockResolvedValueOnce({Consumed:{job:4}} as any);
  await h.controller.run("file.clipboard_paste",source,destination);
  expect(h.send).toHaveBeenCalledTimes(2);
  expect(h.message).toHaveBeenLastCalledWith(expect.stringContaining("Queue"));
 });
 it("writes exact chosen paths as native text and refuses missing rendered identity",async()=>{
  const h=harness(); await h.controller.run("file.copy_path",source,destination);
  expect(h.native.write).toHaveBeenCalledWith({Text:"/source/a.txt"});
  await h.controller.run("file.clipboard_copy",null,destination);
  expect(h.query).toHaveBeenCalledTimes(1);
  expect(h.message).toHaveBeenLastCalledWith(expect.stringContaining("rendered"));
 });
});
