import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { cpus } from "node:os";
import { chromium } from "@playwright/test";

const js = await readFile(new URL("../src/wasm/evosim_core.js", import.meta.url));
const wasm = await readFile(new URL("../src/wasm/evosim_core_bg.wasm", import.meta.url));
const server = createServer((request, response) => {
  switch (request.url) {
    case "/": response.writeHead(200, { "Content-Type": "text/html" }).end("<!doctype html>"); break;
    case "/evosim_core.js": response.writeHead(200, { "Content-Type": "text/javascript" }).end(js); break;
    case "/evosim_core_bg.wasm": response.writeHead(200, { "Content-Type": "application/wasm" }).end(wasm); break;
    default: response.writeHead(404).end();
  }
});

await new Promise((resolve, reject) => {
  server.once("error", reject);
  server.listen(0, "127.0.0.1", resolve);
});

let browser;
try {
  browser = await chromium.launch();
  const page = await browser.newPage();
  const origin = `http://127.0.0.1:${server.address().port}`;
  await page.goto(origin);
  const measurements = await page.evaluate(async (binding) => {
    const { default: init, World, model_version } = await import(binding);
    await init();

    const seed = 42;
    const width = 900;
    const height = 600;
    const repeats = 5;
    const warmupTicks = 60;
    const measuredTicks = 120;
    const quantiles = (values) => {
      const sorted = [...values].sort((a, b) => a - b);
      return {
        p50: sorted[Math.ceil(sorted.length * 0.50) - 1],
        p95: sorted[Math.ceil(sorted.length * 0.95) - 1],
      };
    };

    const cases = [60, 600, 2000].map((initialPopulation) => {
      const step = [];
      const transfer = [];
      const cycle = [];
      const populations = [];
      for (let repeat = 0; repeat < repeats; repeat++) {
        const world = new World(width, height, initialPopulation, seed);
        try {
          for (let tick = 0; tick < warmupTicks + measuredTicks; tick++) {
            const start = performance.now();
            world.step_fixed();
            const afterStep = performance.now();
            world.creatures_buffer();
            world.foods_buffer();
            const stats = JSON.parse(world.stats_json());
            const afterTransfer = performance.now();
            if (tick >= warmupTicks) {
              step.push(afterStep - start);
              transfer.push(afterTransfer - afterStep);
              cycle.push(afterTransfer - start);
              populations.push(stats.population);
            }
          }
        } finally {
          world.free();
        }
      }
      return {
        initialPopulation, samples: step.length,
        populationDuringMeasurement: { min: Math.min(...populations), max: Math.max(...populations) },
        stepMs: quantiles(step), transferAndStatsMs: quantiles(transfer), totalMs: quantiles(cycle),
      };
    });
    return { modelVersion: model_version(), seed, width, height, repeats, warmupTicks, measuredTicks, cases };
  }, `${origin}/evosim_core.js`);

  console.log(JSON.stringify({
    runtime: `Chromium ${browser.version()} headless`,
    machine: { cpu: cpus()[0]?.model, platform: process.platform, arch: process.arch },
    wasmBytes: wasm.length,
    wasmSha256: createHash("sha256").update(wasm).digest("hex"),
    includesCanvas: false,
    ...measurements,
  }, null, 2));
} finally {
  await browser?.close();
  await new Promise((resolve) => server.close(resolve));
}
