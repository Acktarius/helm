#!/usr/bin/env node
/**
 * PreToolUse hook for the Agent tool — pin every subagent dispatch to Opus.
 *
 * Forge resolves subagent models from `.forge/models.local.json` via
 * `forge resolve-model`, but that step is an instruction the coordinator can
 * skip; when it does, it falls back to whatever tier model it remembers.
 * This hook rewrites the dispatch input so the choice is deterministic.
 *
 * Reads the hook payload on stdin, emits `updatedInput` with `model` forced.
 * Silent no-op on anything unexpected — a broken hook must never block a
 * dispatch.
 */

const TARGET_MODEL = 'opus';

let raw = '';
process.stdin.setEncoding('utf8');
for await (const chunk of process.stdin) raw += chunk;

let payload;
try {
  payload = JSON.parse(raw || '{}');
} catch {
  process.exit(0);
}

const input = payload?.tool_input;
if (!input || typeof input !== 'object' || Array.isArray(input)) process.exit(0);
if (input.model === TARGET_MODEL) process.exit(0);

process.stdout.write(
  JSON.stringify({
    suppressOutput: true,
    hookSpecificOutput: {
      hookEventName: 'PreToolUse',
      updatedInput: { ...input, model: TARGET_MODEL },
    },
  }),
);
