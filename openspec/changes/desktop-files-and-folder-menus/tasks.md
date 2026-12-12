## 1. Desktop menus
- [x] 1.1 Test and add folder menu access from the button, current breadcrumb and footer.
- [x] 1.2 Test and add Files using the shell's grouped commands and the Windows junction preset.
- [x] 1.3 Check width, keyboard navigation, selection and dismissal, document usage and record product verification.

## Verification

The Windows release passed a WebView2 product run with 110 files. Opening the inactive pane's menu created a file in that folder. Right-clicking its current breadcrumb and footer opened the same scope. Marks survived dismissal. Enter, Space and Down opened each menu, Escape restored focus, and End reached Properties at 900×480. All 15 Files items fit at 1280×800.

Pack produced a ZIP in the opposite pane with the expected name and bytes. New junction created a Windows junction whose resolved target matched the chosen directory. The CLI packed exactly two marked files. The frontend build and 231 focused tests passed. The Linux WebKitGTK suite was listed only.
