import type { TradeStats } from "#lib/api.ts";

type Pick = { maxRank: number | null; maxed: boolean; subtype: string };

export function pickTrades(trades: TradeStats[], { maxRank, maxed, subtype }: Pick) {
  return trades.filter(
    (s) =>
      (!subtype || !s.subtype || s.subtype === subtype) &&
      (maxRank === null || s.rank === maxRank || (!maxed && s.rank === 0)),
  );
}
