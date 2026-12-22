<script lang="ts">
  import type { BestOrder, Intent } from "#lib/api.ts";
  import { deal } from "#lib/deal.ts";
  import { t, type Key } from "#lib/i18n.svelte.ts";

  type Props = { orders: BestOrder[]; limit?: { intent: Intent; price: number } };
  let { orders, limit }: Props = $props();

  let copied = $state("");
  let error = $state("");

  function details(order: BestOrder) {
    const status = t(`status.${order.status}` as Key);
    return order.rank === null ? status : t("orders.rank", { status, rank: order.rank });
  }

  async function copy(order: BestOrder) {
    try {
      await navigator.clipboard.writeText(order.whisper);
      copied = order.id;
      error = "";
    } catch (e) {
      error = t("orders.copyFailed", { error: String(e) });
    }
  }
</script>

{#if error}<p class="error" role="alert">{error}</p>{/if}
<ul class="orders">
  {#each orders as order (order.id)}
    <li class:gauged={limit}>
      <span class="plat">{order.platinum}<i>p</i></span>
      <div class="who">
        <span class="trader">{order.trader}</span>
        <small>{details(order)}</small>
      </div>
      {#if limit}
        {@const gauge = deal(limit.intent, limit.price, order.platinum)}
        <div class="gauge" title={gauge.label}>
          <i style:width="{Math.max(gauge.depth, 0.03) * 100}%"></i>
          <span>{gauge.label}</span>
        </div>
      {/if}
      <button onclick={() => copy(order)}>
        {t(copied === order.id ? "orders.copied" : "orders.copy")}
      </button>
    </li>
  {/each}
</ul>

<style>
  .orders {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.4em;
  }

  .orders li {
    display: grid;
    grid-template-columns: 4.5em minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.9em;
    padding: 0.5em 0.8em;
    background: var(--surface);
  }

  .orders li.gauged {
    grid-template-columns: 4.5em minmax(0, 1fr) minmax(5em, 9em) auto;
  }

  .orders li:first-child {
    box-shadow: inset 3px 0 0 var(--accent);
  }

  .plat {
    font-family: var(--font-mono);
    font-size: 17px;
    font-weight: 600;
    text-align: right;
    color: var(--band-dark);
  }

  .plat i {
    font-style: normal;
    font-size: 11px;
    margin-left: 1px;
    opacity: 0.7;
  }

  .who {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .trader {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .who small {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--soft);
  }

  .gauge {
    position: relative;
    height: 16px;
    background: repeating-linear-gradient(90deg, var(--hair) 0 1px, transparent 1px 10%);
    border: 1px solid var(--hair);
  }

  .gauge i {
    position: absolute;
    inset: 2px auto 2px 2px;
    max-width: calc(100% - 4px);
    background: var(--band-light);
  }

  .orders li:first-child .gauge i {
    background: var(--accent);
  }

  .gauge span {
    position: absolute;
    right: 4px;
    top: 50%;
    transform: translateY(-50%);
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--soft);
  }
</style>
