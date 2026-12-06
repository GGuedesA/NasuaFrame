<script lang="ts">
  import { getSettings, onRelicRewards, type RewardCard } from "#lib/api.ts";
  import { setLanguage, t } from "#lib/i18n.svelte.ts";

  let cards = $state<RewardCard[]>([]);
  let first = $derived(Math.min(...cards.map((c) => c.slot)));
  let share = $derived(100 / (Math.max(...cards.map((c) => c.slot)) - first + 1));
  let best = $derived.by(() => {
    if (cards.some((c) => c.pricing)) return null;
    const prices = cards.flatMap((c) => (c.platinum === null ? [] : [c.platinum]));
    const top = Math.max(...prices);
    return prices.some((p) => p < top) ? top : null;
  });

  onRelicRewards((update) => {
    cards = update;
    if (update.every((c) => c.platinum === null))
      getSettings()
        .then((s) => setLanguage(s.language))
        .catch(() => {});
  });

  function price(card: RewardCard): string {
    if (!card.found) return t("rewards.untradable");
    if (card.pricing) return "...";
    const platinum =
      card.platinum === null
        ? t("rewards.noSellers")
        : t("rewards.platinum", { count: card.platinum });
    return card.ducats === null
      ? platinum
      : `${platinum} · ${t("rewards.ducats", { count: card.ducats })}`;
  }
</script>

<main>
  {#each cards as card, i (i)}
    <section
      class:best={best !== null && card.platinum === best}
      class:missing={!card.found}
      style:left="{(card.slot - first) * share}%"
      style:width="{share}%"
    >
      <p class="name">{card.name}</p>
      <p class="price">{price(card)}</p>
    </section>
  {/each}
</main>

<style>
  :global(html),
  :global(body) {
    background: transparent;
    color: var(--night-text);
    overflow: hidden;
  }

  main {
    position: relative;
    height: 100vh;
  }

  section {
    position: absolute;
    top: 0;
    bottom: 0;
    box-sizing: border-box;
    background: var(--night);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    padding: 0 6px;
    text-align: center;
    border: 1px solid rgba(255, 255, 255, 0.12);
  }

  section.best {
    box-shadow: inset 0 -6px 0 var(--band-light);
  }

  section.missing .price {
    opacity: 0.6;
  }

  p {
    margin: 0;
  }

  .name {
    font-size: 13px;
    line-height: 16px;
    opacity: 0.85;
  }

  .price {
    font-size: 17px;
    font-weight: 600;
  }
</style>
