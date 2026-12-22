<script lang="ts">
  import {
    checkPrices,
    checkTrades,
    type FilterDraft,
    type Intent,
    type Item,
    type Platform,
    type PriceCheck,
    type Status,
    type TradeStats,
  } from "#lib/api.ts";
  import { t } from "#lib/i18n.svelte.ts";
  import ItemSearch from "#lib/ItemSearch.svelte";
  import OrderList from "#lib/OrderList.svelte";
  import { pickTrades } from "#lib/trades.ts";

  let { oncreate }: { oncreate: (draft: FilterDraft) => void } = $props();

  let item = $state<Item | null>(null);
  let intent = $state<Intent>("buy");
  let maxed = $state(false);
  let subtype = $state("");
  let platform = $state<Platform>("pc");
  let crossplay = $state(true);
  let minStatus = $state<Status>("ingame");

  let prices = $state<PriceCheck | null>(null);
  let pricesError = $state("");
  let pricesRun = 0;
  let trades = $state<TradeStats[] | null>(null);
  let tradesError = $state("");
  let tradesRun = 0;

  let orders = $derived(
    prices?.[intent === "buy" ? "sell" : "buy"].filter(
      (o) => minStatus === "online" || o.status === "ingame",
    ),
  );
  let shownTrades = $derived(
    trades && pickTrades(trades, { maxRank: item?.maxRank ?? null, maxed, subtype }),
  );
  let loading = $derived((!prices && !pricesError) || (!trades && !tradesError));

  async function loadPrices() {
    if (!item) return;
    const run = ++pricesRun;
    prices = null;
    pricesError = "";
    try {
      const found = await checkPrices({
        itemId: item.id,
        platform,
        crossplay,
        rank: maxed ? item.maxRank : null,
        subtype: subtype || null,
      });
      if (run === pricesRun) prices = found;
    } catch (e) {
      if (run === pricesRun) pricesError = String(e);
    }
  }

  async function loadTrades() {
    if (!item) return;
    const run = ++tradesRun;
    trades = null;
    tradesError = "";
    try {
      const found = await checkTrades(item.id, platform);
      if (run === tradesRun) trades = found;
    } catch (e) {
      if (run === tradesRun) tradesError = String(e);
    }
  }

  function refresh() {
    loadPrices();
    loadTrades();
  }

  function pick(picked: Item) {
    item = picked;
    maxed = false;
    subtype = "";
    refresh();
  }

  function createFilter(item: Item) {
    const rank = maxed ? item.maxRank : null;
    const medians = shownTrades?.map((s) => s.median) ?? [];
    oncreate({
      item,
      itemId: item.id,
      intent,
      priceLimit: medians.length ? Math.round(Math.min(...medians)) : 0,
      rankMin: rank,
      rankMax: rank,
      subtype: subtype || null,
      platform,
      crossplay,
      minStatus,
    });
  }

  function statsTitle(s: TradeStats) {
    const rank = s.rank === null ? "" : t("prices.rank", { rank: s.rank });
    return [rank, s.subtype].filter(Boolean).join(", ") || t("prices.allTrades");
  }
</script>

<div class="prices">
  {#if !item}
    <h2>{t("prices.title")}</h2>
    <label for="price-search">{t("form.item")}</label>
    <ItemSearch id="price-search" onpick={pick} />
  {:else}
    <header>
      <strong>{item.name}</strong>
      <button onclick={() => (item = null)}>{t("form.change")}</button>
      <button class="refresh" onclick={refresh} disabled={loading}>{t("prices.refresh")}</button>
      <button class="primary" onclick={() => item && createFilter(item)}>
        {t("prices.createFilter")}
      </button>
    </header>

    <div class="row">
      <span>{t("form.intent")}</span>
      <label><input type="radio" value="buy" bind:group={intent} /> {t("form.buy")}</label>
      <label><input type="radio" value="sell" bind:group={intent} /> {t("form.sell")}</label>
    </div>

    <div class="row">
      {#if item.maxRank !== null}
        <select aria-label={t("form.rank")} bind:value={maxed} onchange={loadPrices}>
          <option value={false}>{t("form.anyRank")}</option>
          <option value={true}>{t("prices.maxed", { rank: item.maxRank })}</option>
        </select>
      {/if}
      {#if item.subtypes.length}
        <select aria-label={t("form.subtype")} bind:value={subtype} onchange={loadPrices}>
          <option value="">{t("prices.anySubtype")}</option>
          {#each item.subtypes as name (name)}
            <option value={name}>{name}</option>
          {/each}
        </select>
      {/if}
      <select aria-label={t("form.minStatus")} bind:value={minStatus}>
        <option value="ingame">{t("form.ingame")}</option>
        <option value="online">{t("prices.online")}</option>
      </select>
      <select aria-label={t("form.platform")} bind:value={platform} onchange={refresh}>
        <option value="pc">{t("platform.pc")}</option>
        <option value="ps4">{t("platform.ps4")}</option>
        <option value="xbox">{t("platform.xbox")}</option>
        <option value="switch">{t("platform.switch")}</option>
        <option value="mobile">{t("platform.mobile")}</option>
      </select>
      <label>
        <input type="checkbox" bind:checked={crossplay} onchange={loadPrices} />
        {t("form.crossplay")}
      </label>
    </div>

    <h2>{t("prices.trades")}</h2>
    {#if tradesError}
      <p class="error" role="alert">{t("prices.tradesFailed", { error: tradesError })}</p>
    {:else if !shownTrades}
      <p class="hint">{t("prices.loading")}</p>
    {:else if shownTrades.length}
      <div class="stats">
        {#each shownTrades as s (`${s.rank} ${s.subtype}`)}
          <section>
            <h3>{statsTitle(s)} <small>{t("prices.volume", { count: s.volume })}</small></h3>
            <dl>
              <div>
                <dt>{t("prices.min")}</dt>
                <dd>{s.min}<i>p</i></dd>
              </div>
              <div class="median">
                <dt>{t("prices.median")}</dt>
                <dd>{s.median}<i>p</i></dd>
              </div>
              <div>
                <dt>{t("prices.max")}</dt>
                <dd>{s.max}<i>p</i></dd>
              </div>
            </dl>
          </section>
        {/each}
      </div>
    {:else}
      <p class="hint">{t("prices.noTrades")}</p>
    {/if}

    <h2>{t(intent === "buy" ? "prices.sellers" : "prices.buyers")}</h2>
    {#if pricesError}
      <p class="error" role="alert">{t("orders.loadFailed", { error: pricesError })}</p>
    {:else if !orders}
      <p class="hint">{t("orders.looking")}</p>
    {:else if orders.length}
      <OrderList {orders} />
    {:else}
      <p class="hint">{t("orders.none")}</p>
    {/if}
  {/if}
</div>

<style>
  .prices {
    display: flex;
    flex-direction: column;
    gap: 0.8em;
  }

  .prices p {
    margin: 0;
  }

  header {
    display: flex;
    align-items: center;
    gap: 0.7em;
    padding-bottom: 0.8em;
    border-bottom: 1px solid var(--hair);
  }

  header strong {
    min-width: 0;
    font-weight: 600;
  }

  header button {
    flex: none;
  }

  .refresh {
    margin-left: auto;
  }

  h2 {
    margin-top: 0.4em;
    font-size: 13px;
  }

  .stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 0.6em;
  }

  .stats section {
    padding: 0.6em 0.8em;
    background: var(--surface);
  }

  h3 {
    display: flex;
    justify-content: space-between;
    gap: 0.6em;
    margin: 0 0 0.4em;
    font-size: 13px;
    font-weight: 600;
  }

  h3 small,
  dt {
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 400;
    letter-spacing: 0.1em;
    color: var(--soft);
  }

  dl {
    display: flex;
    justify-content: space-between;
    margin: 0;
  }

  dd {
    margin: 0;
    font-family: var(--font-mono);
    font-size: 15px;
  }

  dd i {
    font-style: normal;
    font-size: 11px;
    margin-left: 1px;
    opacity: 0.7;
  }

  .median dd {
    font-weight: 600;
    color: var(--accent);
  }
</style>
