## 1. Find for power users

- [x] 1.1 Improve the Rust Find contract for Auto depth, index fallback and content streaming. Test headless behavior.
- [x] 1.2 Implement three-tab desktop Find, user-visible methods, scope, depth, saved workflows and fast feedback. Verify and document.

## Product loop
- Forge ran the headless index-routing tests and desktop interaction tests successfully.
- Native Windows CLI verified an Auto root-only filename match and a depth-one content match in a child directory. Five CLI index integration tests passed.
- Native WebView2 with an isolated Everything fixture found two files at depth zero with Auto (folder scan) and Index only, then three at depth one with Index only. Advanced and Saved kept results visible. Save, Duplicate, Load, the folder retry and a combined name/content search passed.
- Linux, macOS and a live system index were not exercised on this Windows host. No benchmark or wall-clock improvement is claimed.
- Final Windows checks covered long paths, strict refusal with an unavailable index, the 1024×768 split and Preview Escape on Advanced, Saved and the narrow Criteria view. The keyboard correction passed all 50 affected tests and the independent final review.
