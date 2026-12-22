<script lang="ts">
  import { searchItems, type Item } from "#lib/api.ts";
  import { t } from "#lib/i18n.svelte.ts";

  type Props = { id: string; onpick: (item: Item) => void };
  let { id, onpick }: Props = $props();

  let query = $state("");
  let results = $state<Item[]>([]);
  let searchRun = 0;

  async function search() {
    const run = ++searchRun;
    const q = query.trim();
    const found = q.length < 2 ? [] : await searchItems(q);
    // an older search finishing late must not overwrite a newer one
    if (run === searchRun) results = found;
  }
</script>

<input {id} placeholder={t("form.search")} autocomplete="off" bind:value={query} oninput={search} />
{#if results.length}
  <ul class="results">
    {#each results as item (item.id)}
      <li><button type="button" onclick={() => onpick(item)}>{item.name}</button></li>
    {/each}
  </ul>
{/if}

<style>
  .results {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 14em;
    overflow-y: auto;
  }

  .results button {
    width: 100%;
    text-align: left;
    border-color: transparent;
    font-family: inherit;
    font-size: 1em;
    letter-spacing: normal;
    text-transform: none;
    color: var(--text);
  }
</style>
