## Windows recycling

Queue the selected items in one Windows shell operation. Allow UAC when Windows requires elevated rights and track the shell result for each item. A skipped item stays failed even if other items in the same batch reached the Recycle Bin. Veto a proposed permanent removal in the shell callback. Preserve the existing manual restore policy.

## Path handling

Use exact native names for operations. Convert a verbatim name to a shell parsing name only when both spellings address the same item. Format drive and UNC prefixes for presentation, including prefixes embedded in messages persisted by earlier Helm versions.

## Windows verification

A disposable directory allowed ordinary reads and writes while reserving deletion for administrators. Approving the real Windows prompt placed the selected file in the Recycle Bin, where its original directory was verified. Declining a second prompt returned the shell cancellation code and preserved the original bytes. Both ZIPs from the report were left alone.
