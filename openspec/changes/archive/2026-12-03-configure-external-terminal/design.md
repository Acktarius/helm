## Decisions

Store one executable path or name in `tools.terminal`. Read it from the workspace settings for each external launch. Older settings omit the field and use automatic resolution. Keep `tools.shell` independent so changing the terminal does not change how captured commands are parsed.

The Windows default opens a new console in the pane directory. A handoff to Command Prompt runs the line with the dock's selected shell and keeps the prompt available. An unrecognized terminal can still open the folder and report that the line needs to be entered there.
