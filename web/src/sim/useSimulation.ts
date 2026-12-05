import { useCallback, useEffect, useRef, useState } from "react";
import init, { model_version, ticks_per_second, World } from "../wasm/evosim_core.js";
import { CREATURE_STRIDE, FOOD_STRIDE, type GenomeInfo, type Stats } from "./types";

export const DEFAULT_SEED = 42;
export const MAX_RUN_TICKS = 36_000;
const SAMPLE_EVERY_TICKS = 30;
const MAX_HISTORY = 300;

let wasmInitialization: ReturnType<typeof init> | undefined;
function loadWasm() {
  wasmInitialization ??= init().catch((error: unknown) => {
    wasmInitialization = undefined;
    throw error;
  });
  return wasmInitialization;
}

function readStats(world: World): Stats {
  return JSON.parse(world.stats_json()) as Stats;
}

function drawWorld(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  creatures: Float32Array,
  foods: Float32Array,
) {
  ctx.fillStyle = "#0b0d12";
  ctx.fillRect(0, 0, width, height);

  ctx.fillStyle = "#3a9d5c";
  ctx.beginPath();
  for (let i = 0; i < foods.length; i += FOOD_STRIDE) {
    ctx.moveTo(foods[i] + 2.2, foods[i + 1]);
    ctx.arc(foods[i], foods[i + 1], 2.2, 0, Math.PI * 2);
  }
  ctx.fill();

  for (let i = 0; i < creatures.length; i += CREATURE_STRIDE) {
    const x = creatures[i];
    const y = creatures[i + 1];
    const angle = creatures[i + 2];
    const energyNorm = creatures[i + 3];
    const hue = creatures[i + 4];
    const size = creatures[i + 5];

    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(angle);
    ctx.fillStyle = `hsl(${hue}, 70%, ${30 + energyNorm * 35}%)`;
    ctx.beginPath();
    ctx.moveTo(size * 1.6, 0);
    ctx.lineTo(-size, size * 0.8);
    ctx.lineTo(-size, -size * 0.8);
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  }
}

export function useSimulation(width: number, height: number, initialPopulation: number) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const worldRef = useRef<World | null>(null);
  const lastCreaturesRef = useRef<Float32Array>(new Float32Array(0));
  const tickRef = useRef(0);
  const samplesRef = useRef<Stats[]>([]);
  const pausedRef = useRef(false);
  const speedRef = useRef(1);
  const targetRef = useRef<number | null>(null);

  const [config, setConfig] = useState({ seed: DEFAULT_SEED, attempt: 0 });
  const [ready, setReady] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [paused, setPausedState] = useState(false);
  const [speed, setSpeedState] = useState(1);
  const [target, setTarget] = useState<number | null>(null);
  const [stats, setStats] = useState<Stats | null>(null);
  const [history, setHistory] = useState<Stats[]>([]);
  const [selected, setSelected] = useState<GenomeInfo | null>(null);

  const setPaused = useCallback((value: boolean) => {
    targetRef.current = null;
    setTarget(null);
    pausedRef.current = value;
    setPausedState(value);
    if (value && worldRef.current) setStats(readStats(worldRef.current));
  }, []);

  const setSpeed = useCallback((value: number) => {
    speedRef.current = value;
    setSpeedState(value);
  }, []);

  const reset = useCallback((seed: number) => {
    setPaused(true);
    setReady(false);
    setError(null);
    setStats(null);
    setHistory([]);
    setSelected(null);
    setConfig((current) => ({ seed, attempt: current.attempt + 1 }));
  }, [setPaused]);

  const runTo = useCallback((tick: number) => {
    if (!worldRef.current || !Number.isSafeInteger(tick) ||
        tick <= tickRef.current || tick - tickRef.current > MAX_RUN_TICKS) return;
    pausedRef.current = true;
    setPausedState(true);
    targetRef.current = tick;
    setTarget(tick);
  }, []);

  useEffect(() => {
    let cancelled = false;
    let animation = 0;
    let world: World | undefined;

    loadWasm().then(() => {
      if (cancelled) return;
      const ctx = canvasRef.current?.getContext("2d");
      if (!ctx) throw new Error("Canvas 2D недоступен");

      world = new World(width, height, initialPopulation, config.seed);
      const activeWorld = world;
      const initial = readStats(activeWorld);
      const hz = ticks_per_second();
      worldRef.current = activeWorld;
      tickRef.current = 0;
      samplesRef.current = [initial];
      setStats(initial);
      setHistory([initial]);
      setReady(true);

      const render = () => {
        const creatures = activeWorld.creatures_buffer();
        lastCreaturesRef.current = creatures;
        drawWorld(ctx, width, height, creatures, activeWorld.foods_buffer());
      };

      let previousTime: number | undefined;
      let stepCredit = 0;
      function frame(now: number) {
        const elapsed = Math.min(now - (previousTime ?? now), 100);
        previousTime = now;
        const goal = targetRef.current;
        let sample: Stats | undefined;
        let steps = 0;
        const deadline = performance.now() + 6;

        stepCredit = pausedRef.current
          ? 0
          : Math.min(12, stepCredit + elapsed / 1000 * hz * speedRef.current);
        const limit = goal === null ? Math.floor(stepCredit) : Math.min(120, goal - tickRef.current);
        while (steps < limit && (steps === 0 || performance.now() < deadline)) {
          activeWorld.step_fixed();
          steps += 1;
          tickRef.current += 1;
          if (tickRef.current % SAMPLE_EVERY_TICKS === 0) {
            sample = readStats(activeWorld);
            samplesRef.current.push(sample);
            if (samplesRef.current.length > MAX_HISTORY) samplesRef.current.shift();
          }
        }
        if (goal === null) stepCredit -= steps;
        if (steps) render();
        if (sample) {
          setHistory([...samplesRef.current]);
          setStats(sample);
        }
        if (goal !== null && tickRef.current === goal) {
          targetRef.current = null;
          setTarget(null);
          setStats(readStats(activeWorld));
        }
        animation = requestAnimationFrame(frame);
      }

      render();
      animation = requestAnimationFrame(frame);
    }).catch(() => {
      if (!cancelled) setError("Не удалось запустить симуляцию. Повторите загрузку.");
    });

    return () => {
      cancelled = true;
      cancelAnimationFrame(animation);
      world?.free();
      if (worldRef.current === world) worldRef.current = null;
      lastCreaturesRef.current = new Float32Array(0);
    };
  }, [width, height, initialPopulation, config]);

  const exportRun = useCallback(() => {
    const world = worldRef.current;
    if (!world) return;
    const final = readStats(world);
    const report = {
      modelVersion: model_version(),
      seed: config.seed,
      width, height, initialPopulation,
      ticksPerSecond: ticks_per_second(),
      sampleEveryTicks: SAMPLE_EVERY_TICKS,
      final,
      samples: samplesRef.current,
    };
    const blob = new Blob([JSON.stringify(report, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = `evosim-seed-${config.seed}-tick-${final.tick}.json`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }, [config.seed, width, height, initialPopulation]);

  const handleCanvasClick = useCallback((event: React.MouseEvent<HTMLCanvasElement>) => {
    const world = worldRef.current;
    const canvas = canvasRef.current;
    if (!world || !canvas) return;

    const rect = canvas.getBoundingClientRect();
    const clickX = (event.clientX - rect.left) * canvas.width / rect.width;
    const clickY = (event.clientY - rect.top) * canvas.height / rect.height;
    const creatures = lastCreaturesRef.current;
    let bestIndex = -1;
    let bestDistance = 20 * 20;
    for (let i = 0; i < creatures.length; i += CREATURE_STRIDE) {
      const dx = creatures[i] - clickX;
      const dy = creatures[i + 1] - clickY;
      const distance = dx * dx + dy * dy;
      if (distance < bestDistance) {
        bestDistance = distance;
        bestIndex = i / CREATURE_STRIDE;
      }
    }

    const json = bestIndex < 0 ? null : world.inspect_genome(bestIndex);
    setSelected(json ? (JSON.parse(json) as GenomeInfo) : null);
  }, []);

  return {
    canvasRef, ready, error, stats, history, selected, paused, setPaused, speed, setSpeed,
    seed: config.seed, reset, target, runTo, exportRun, handleCanvasClick,
  };
}
