import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// mirrors of the rust structs in src-tauri/src/commands.rs, watcher.rs and relic.rs

export type Intent = "buy" | "sell";
export type Platform = "pc" | "ps4" | "xbox" | "switch" | "mobile";
export type Status = "offline" | "online" | "ingame";

export type Item = {
  id: string;
  slug: string;
  name: string;
  maxRank: number | null;
  subtypes: string[];
};

export type FilterFields = {
  itemId: string;
  intent: Intent;
  priceLimit: number;
  platform?: Platform;
  crossplay?: boolean;
  rankMin: number | null;
  rankMax: number | null;
  subtype: string | null;
  minStatus?: Status;
};

export type FilterView = FilterFields & {
  id: number;
  enabled: boolean;
  item: Item | null;
};

export type FilterDraft = FilterFields & { item: Item };

export type CatalogStatus = { version: string | null; error: string | null };

export type BestOrder = {
  id: string;
  platinum: number;
  trader: string;
  status: Status;
  rank: number | null;
  whisper: string;
};

/** orders null means the list is gone, the filter is off or reloading */
export type BestOrders = { filterId: number; orders: BestOrder[] | null };

export type PriceCheck = { sell: BestOrder[]; buy: BestOrder[] };

export type PriceQuery = {
  itemId: string;
  platform: Platform;
  crossplay: boolean;
  rank: number | null;
  subtype: string | null;
};

export type TradeStats = {
  rank: number | null;
  subtype: string | null;
  volume: number;
  min: number;
  max: number;
  median: number;
};

export type Settings = {
  language: string;
  closeToTray: boolean;
  refreshMinutes: number;
  relicRewards: boolean;
};

export type RewardCard = {
  slot: number;
  name: string;
  found: boolean;
  ducats: number | null;
  platinum: number | null;
  pricing: boolean;
};

export const listFilters = () => invoke<FilterView[]>("list_filters");
export const addFilter = (filter: FilterFields) => invoke<number>("add_filter", { filter });
export const updateFilter = (filter: FilterView) => invoke<void>("update_filter", { filter });
export const deleteFilter = (id: number) => invoke<void>("delete_filter", { id });
export const searchItems = (query: string) => invoke<Item[]>("search_items", { query });
export const checkPrices = (query: PriceQuery) => invoke<PriceCheck>("check_prices", query);
export const checkTrades = (itemId: string, platform: Platform) =>
  invoke<TradeStats[]>("check_trades", { itemId, platform });
export const refreshCatalog = () => invoke<CatalogStatus>("refresh_catalog");
export const openLogFolder = () => invoke<void>("open_log_folder");
export const listBestOrders = () => invoke<Record<number, BestOrder[]>>("list_best_orders");
export const getSettings = () => invoke<Settings>("get_settings");
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });

export const onBestOrders = (handler: (update: BestOrders) => void): Promise<UnlistenFn> =>
  listen<BestOrders>("best-orders", (event) => handler(event.payload));
/** problem null means the feed is connected */
export type FeedStatus = { feed: string; problem: string | null };

export const onFeedStatus = (handler: (status: FeedStatus) => void): Promise<UnlistenFn> =>
  listen<FeedStatus>("feed-status", (event) => handler(event.payload));

export const onRelicRewards = (handler: (cards: RewardCard[]) => void): Promise<UnlistenFn> =>
  listen<RewardCard[]>("relic-rewards", (event) => handler(event.payload));
