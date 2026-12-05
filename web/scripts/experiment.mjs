import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { parseArgs } from "node:util";
import { initSync, model_version, ticks_per_second, World } from "../src/wasm/evosim_core.js";

const { values } = parseArgs({ options: {
  seed: { type: "string", default: "42" },
  ticks: { type: "string", default: "3600" },
  population: { type: "string", default: "60" },
} });

function numberOption(key, maximum) {
  const raw = values[key];
  const parsed = Number(raw);
  assert(/^\d+$/.test(raw) && Number.isSafeInteger(parsed) && parsed <= maximum,
    `--${key} must be an integer from 0 to ${maximum}`);
  return parsed;
}

const seed = numberOption("seed", Number.MAX_SAFE_INTEGER);
const ticks = numberOption("ticks", 360_000);
const initialPopulation = numberOption("population", 10_000);
const width = 900;
const height = 600;
const sampleEveryTicks = 30;
const wasm = await readFile(new URL("../src/wasm/evosim_core_bg.wasm", import.meta.url));
initSync({ module: wasm });

const world = new World(width, height, initialPopulation, seed);
const snapshot = () => {
  const stats = JSON.parse(world.stats_json());
  assert.equal(stats.population, initialPopulation + stats.births - stats.deaths);
  return stats;
};

try {
  const samples = [snapshot()];
  for (let tick = 1; tick <= ticks; tick++) {
    world.step_fixed();
    if (tick % sampleEveryTicks === 0) samples.push(snapshot());
  }
  const final = snapshot();
  const stateHash = createHash("sha256").update(JSON.stringify(final));
  for (const array of [world.creatures_buffer(), world.foods_buffer()]) {
    const bytes = Buffer.alloc(array.length * 4);
    array.forEach((value, i) => bytes.writeFloatLE(value, i * 4));
    stateHash.update(String(array.length)).update(":").update(bytes);
  }
  for (let i = 0; i < world.population(); i++) stateHash.update(world.inspect_genome(i));
  console.log(JSON.stringify({
    modelVersion: model_version(),
    wasmSha256: createHash("sha256").update(wasm).digest("hex"),
    seed, width, height, initialPopulation, ticksPerSecond: ticks_per_second(), sampleEveryTicks,
    final, finalStateSha256: stateHash.digest("hex"), samples,
  }, null, 2));
} finally {
  world.free();
}
