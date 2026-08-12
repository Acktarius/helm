import { createResource, createSignal, For, onMount, Show } from "solid-js";

import { query } from "../api";
import type { CommandInfo, QueryResult } from "../generated/api";
import { closeShellDialog } from "./dialog";
import { helpCommandsQuery, projectHelpCommands } from "./help";

export interface HelpOverlayProps {
  onDismissed: () => void;
}

async function loadHelpCommands(): Promise<CommandInfo[]> {
  const result: QueryResult = await query(helpCommandsQuery());
  if (!("Commands" in result)) {
    throw new Error(`expected a Commands result, got ${Object.keys(result)[0]}`);
  }
  return result.Commands;
}

export function HelpOverlay(props: HelpOverlayProps) {
  const [search, setSearch] = createSignal("");
  const [commands] = createResource(loadHelpCommands);
  let dialogRef: HTMLDialogElement | undefined;
  let searchRef: HTMLInputElement | undefined;

  onMount(() => {
    dialogRef?.showModal();
    searchRef?.focus();
  });

  const groups = () => {
    if (commands.error) return [];
    return projectHelpCommands(commands() ?? [], search());
  };

  const resultCount = () => groups().reduce((total, group) => total + group.rows.length, 0);

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function onDialogClose() {
    props.onDismissed();
  }

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay help-overlay"
      data-testid="help-dialog"
      aria-label="Keyboard Help"
      onClose={onDialogClose}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Keyboard Help</h2>
        <label for="help-search" class="help-overlay__search-label">
          Search commands
        </label>
        <input
          ref={searchRef}
          id="help-search"
          class="shell-overlay__filter"
          data-testid="help-search"
          type="search"
          value={search()}
          autofocus
          autocomplete="off"
          spellcheck={false}
          onInput={(event) => setSearch(event.currentTarget.value)}
        />
        <p
          class="help-overlay__result-count"
          data-testid="help-result-count"
          role="status"
          aria-live="polite"
          aria-atomic="true"
        >
          {resultCount()} {resultCount() === 1 ? "command" : "commands"}
        </p>
      </header>

      <div class="shell-overlay__body help-overlay__body">
        <Show
          when={commands.error}
          fallback={
            <Show
              when={commands()}
              fallback={<p class="shell-overlay__loading">Loading commands…</p>}
            >
              {(registry) => (
                <Show
                  when={registry().length > 0}
                  fallback={<p class="shell-overlay__loading">No commands are registered.</p>}
                >
                  <Show
                    when={groups().length > 0}
                    fallback={
                      <p class="shell-overlay__loading">No commands match your search.</p>
                    }
                  >
                    <div class="help-overlay__groups">
                      <For each={groups()}>
                        {(group) => (
                          <section
                            class="help-overlay__group"
                            data-testid="help-group"
                            aria-labelledby={`help-category-${group.category}`}
                          >
                            <h3
                              id={`help-category-${group.category}`}
                              class="help-overlay__category"
                            >
                              {group.label}
                            </h3>
                            <ul class="help-overlay__commands">
                              <For each={group.rows}>
                                {(row) => (
                                  <li class="help-overlay__command" data-testid={row.testId}>
                                    <span class="help-overlay__command-main">
                                      <span class="help-overlay__command-title">{row.title}</span>
                                      <span class="help-overlay__command-id">{row.id}</span>
                                      <span class="help-overlay__category-context">
                                        {row.category}
                                      </span>
                                    </span>
                                    <span class="help-overlay__bindings">
                                      <For each={row.bindingCaps}>
                                        {(binding) => (
                                          <span
                                            class="help-overlay__binding-cap"
                                            classList={{
                                              "help-overlay__binding-cap--unbound": row.unbound,
                                            }}
                                            data-testid="help-binding-cap"
                                          >
                                            {binding}
                                          </span>
                                        )}
                                      </For>
                                    </span>
                                  </li>
                                )}
                              </For>
                            </ul>
                          </section>
                        )}
                      </For>
                    </div>
                  </Show>
                </Show>
              )}
            </Show>
          }
        >
          {(error) => (
            <p class="shell-overlay__error">
              Could not load commands: {error() instanceof Error ? error().message : String(error())}
            </p>
          )}
        </Show>
      </div>

      <div class="shell-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          data-testid="help-close"
          onClick={requestClose}
        >
          Close
        </button>
      </div>
    </dialog>
  );
}
