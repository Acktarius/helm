# Concept image provenance

## Network extension — September 8, 2026

The 22 `network-*.png` images listed in [NETWORK-MOCKUPS.md](NETWORK-MOCKUPS.md)
were generated with the built-in `image_gen.imagegen` tool. Initial generations
used the existing Daylight workspace and Appearance settings images as style
references. The four user-supplied runtime screenshots informed the problem
analysis; they were not generation inputs and are not copied into this package.
Original approved assets were not modified.

[network-prompts.json](network-prompts.json) records every exact initial prompt,
original output, correction prompt, correction reference and final output path.
Originals remain under
``;
final repository copies make the design self-contained. Each final PNG embeds
its final generation/edit prompt in metadata. The eight revised images replace
only their uncommitted first drafts in this package.

The set covers seven reusable surfaces and their principal states, not 22
separate workflows. It is a proposed visual design, not approved pixel targets,
runtime evidence or reusable production icon artwork. Names, fingerprints,
counts and times are synthetic. [Enumerated corrections](NETWORKING.md#enumerated-concept-corrections)
govern incidental background differences and implementation-only constraints.
No external stock photography or third-party illustration was used.

## Original workspace concepts — September 6, 2026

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

## Settings menu and Keyboard Help extension — September 8, 2026

The 19 images in [SETTINGS-HELP-MOCKUPS.md](SETTINGS-HELP-MOCKUPS.md) were generated
with the built-in `image_gen.imagegen` tool. The approved Daylight workspace,
Night workspace and Appearance settings images supplied visual references.
The two user-supplied runtime screenshots informed the problem analysis and
were not copied into the design package. Original approved assets were not edited.

[settings-help-prompts.json](settings-help-prompts.json) records exact prompts,
reference inputs and original output paths. Originals remain under
``.
Six images were corrected after inspection: S03 saved/pending theme distinction,
S05 narrow composition, S07 invented shortcut/heading, K02 fixed category order,
and K06/K08 disabled focus. The manifest preserves each initial prompt/source
and correction prompt/reference/output; abandoned drafts stay only in the
original generation directory. Each repository PNG embeds its final exact
prompt. Repository copies make
the proposal self-contained; no third-party stock imagery was used.

These are proposed compositions, not approved pixel targets, runtime evidence,
production icons or proof of accessibility. Counts, filenames and bindings in
illustrations are synthetic. Read [SETTINGS-HELP.md](SETTINGS-HELP.md) for the
live-registry rules, persistence semantics and visual-acceptance limits.
