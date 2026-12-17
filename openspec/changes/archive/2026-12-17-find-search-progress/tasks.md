## 1. Search progress

- [x] 1.1 Track file checks, discovery and monotonic elapsed time in core and expose through FindStatus.
- [x] 1.2 Present bounded progress and elapsed time, preserving skipped and stopped states.
- [x] 1.3 Verify the CLI and desktop product paths.

## Product loop

The Windows CLI found no matches after processing all six eligible files in a nested fixture. Repeating the status query preserved the elapsed time. The Windows WebView2 release showed determinate progress for 3,000 files, provisional progress and a scoped estimate for a growing search that finished at 3,001 files, an unchanged duration after reopening, and a fresh duration for a subsequent name search.
