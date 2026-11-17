// The view JSON the scripts read (the WASM engine answers with the NEAR shapes).

/** The demo record `seed-demo` stores on chain (`set_demo_record`) and the app reads from `get_app_config().demo`. */
export interface DemoRecord {
  alpenglow_event: number;
  fed_event: number;
  past_fed_event: number | null;
  scenario_2x2: number;
  scenario_binary: number;
  implied_spot: string;
  odds_ships_bps: number;
  odds_cuts_bps: number;
  odds_source: string | null;
  seeded_at_sec: number;
  seeded_block: number;
  spot_from: "2x2" | "binary";
  ravi_order: string | null;
}

export interface EventView {
  id: number;
  question: string;
  rule: string;
  outcome_names: string[];
  deadline_sec: number;
  proposed_at_sec: number;
  proposed_outcome: number;
  proposal_open: boolean;
  finalized: boolean;
  outcome: number;
  finalizable_at_sec: number;
  proposed_by: "admin" | "reporter" | null;
}

export interface WorldViewJson {
  index: number;
  mask: number;
  label: string;
  possible: boolean;
  pool_initialized: boolean;
  sol_price: string;
  odds: string;
  pool_id: number | null;
}

export interface ScenarioViewJson {
  scenario_id: number;
  world_count: number;
  possible: number;
  halted: boolean;
  event_ids: number[];
  spot_price: string;
  worlds: WorldViewJson[];
  odds_known: boolean;
  implied_spot: string;
}

export interface MarketJson {
  id: number;
  event_ids: number[];
  pool_ids: number[];
}
