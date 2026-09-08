# Concept image provenance

Generated on September 6, 2026 using the built-in imagegen tool in the Helm design-proposal conversation. These are illustrative UI mockups, not real app screenshots or reusable production icon assets. The exact generation instructions are in the conversation's imagegen calls.

| Repository image | Original generated file | Reference input |
| --- | --- | --- |
| daylight-workspace.png | original.png | Text brief derived from Helm's current code, product instructions, and reviewed archived screenshots; no input image |
| appearance-settings.png | original.png | Generated Daylight workspace |
| night-workspace.png | original.png | Generated Daylight workspace |

Original files remain under ``. Repository copies make the proposal self-contained. No external photograph, screenshot, or third-party illustration was used as a generation input. The native-looking icons in these images are generated approximations; implementation should use Helm's existing licensed icon assets and system-themed file icons.

## Operations extension — September 8, 2026

Four additional mockups were generated with the built-in `image_gen.imagegen`
tool, using `daylight-workspace.png` and `appearance-settings.png` as reference
inputs. The user's four runtime screenshots informed the problem statement;
they were not image-generation inputs. No original approved image was edited.

| Repository image | Original generated file |
| --- | --- |
| operations-single.png | original.png |
| operations-two.png | original.png |
| operations-queue.png | original.png |
| operations-details.png | original.png |

Originals remain under
``.
[operations-prompts.json](operations-prompts.json) preserves the exact prompts,
input references and output paths. Each new repository PNG also embeds its
prompt in metadata. These are proposed visual references, not approved targets,
application screenshots, production assets or verification evidence.

The operation surfaces illustrate structure and hierarchy. Implementation must
correct generated artifacts: maintain fixed action columns even when Pause is
absent, put percentages outside tracks, derive exact fills from real counters,
label the compact band's track “Overall” to distinguish it from file progress,
label queued work “Not started”, and remove “Checking files…” while parked on a
conflict. Preserve the approved pane selection/cursor treatment and single
capacity readout rather than copying incidental background differences. The
detail fixture includes two empty files and an intentionally oversized poster;
replace it with realistic deterministic file fixtures for runtime acceptance.
