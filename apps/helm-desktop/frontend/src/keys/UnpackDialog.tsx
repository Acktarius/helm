import { onMount } from "solid-js";
import type { UnpackArgs } from "../generated/api";
import { displayPath, logicalPath } from "../nativePath";
import { handleArgumentPromptKey } from "./argumentPromptKeys";

interface UnpackDialogProps {
  initialDestination: string | null;
  onConfirm: (args: UnpackArgs) => void;
  onCancel: () => void;
}

export function UnpackDialog(props: UnpackDialogProps) {
  const initialDestination = displayPath(props.initialDestination ?? "");
  let form!: HTMLFormElement;
  let destination!: HTMLInputElement;

  onMount(() => destination.focus());

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const fields = new FormData(form);
    const dest = String(fields.get("dest") ?? "");
    const filter = String(fields.get("filter") ?? "");
    props.onConfirm({
      ...(dest.trim() ? { dest: logicalPath(dest) } : {}),
      each_to_separate_subdir: fields.has("each"),
      preserve_paths: fields.has("preserve"),
      ...(filter.trim() ? { filter } : {}),
    });
  }

  return (
    <form ref={form} class="name-prompt" role="dialog" aria-modal="true" aria-label="Unpack"
      onSubmit={submit}
      onKeyDown={(event) => handleArgumentPromptKey(event, form, props.onCancel, () => form.requestSubmit())}
    >
      <header class="name-prompt__header"><h2 class="name-prompt__title">Unpack</h2></header>
      <label class="name-prompt__field">
        <span class="name-prompt__label">Destination folder (blank uses the other pane)</span>
        <input ref={destination} class="name-prompt__input" name="dest" type="text"
          value={initialDestination} autocomplete="off" spellcheck={false} />
      </label>
      <label class="name-prompt__toggle">
        <input type="checkbox" name="each" /> Extract each archive into its own subfolder
      </label>
      <label class="name-prompt__toggle">
        <input type="checkbox" name="preserve" checked /> Preserve archive paths
      </label>
      <label class="name-prompt__field">
        <span class="name-prompt__label">Wildcard filter (optional)</span>
        <input class="name-prompt__input" name="filter" type="text" placeholder="*.txt"
          autocomplete="off" spellcheck={false} />
      </label>
      <div class="name-prompt__actions">
        <button type="button" class="name-prompt__btn" onClick={() => props.onCancel()}>Cancel</button>
        <button type="submit" class="name-prompt__btn name-prompt__btn--primary">Unpack</button>
      </div>
    </form>
  );
}
