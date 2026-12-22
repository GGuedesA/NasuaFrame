import { expect, test } from "vitest";
import type { TradeStats } from "#lib/api.ts";
import { pickTrades } from "#lib/trades.ts";

const stats = (rank: number | null, subtype: string | null = null): TradeStats => ({
  rank,
  subtype,
  volume: 1,
  min: 1,
  max: 1,
  median: 1,
});

test("all ranks shows only unranked and maxed", () => {
  const trades = [stats(0), stats(3), stats(5)];
  expect(pickTrades(trades, { maxRank: 5, maxed: false, subtype: "" })).toEqual([
    stats(0),
    stats(5),
  ]);
});

test("maxed hides rank 0", () => {
  const trades = [stats(0), stats(5)];
  expect(pickTrades(trades, { maxRank: 5, maxed: true, subtype: "" })).toEqual([stats(5)]);
});

test("items without ranks keep every subtype until one is picked", () => {
  const trades = [stats(null, "intact"), stats(null, "radiant")];
  expect(pickTrades(trades, { maxRank: null, maxed: false, subtype: "" })).toEqual(trades);
  expect(pickTrades(trades, { maxRank: null, maxed: false, subtype: "radiant" })).toEqual([
    stats(null, "radiant"),
  ]);
});

test("trades without a subtype stay when one is picked", () => {
  const trades = [stats(10)];
  expect(pickTrades(trades, { maxRank: 10, maxed: false, subtype: "regular" })).toEqual(trades);
});
