import { useCallback, useEffect, useRef, useState } from "react";
import init, { World } from "../wasm/evosim_core.js";
import { CREATURE_STRIDE, type GenomeInfo, type Stats } from "./types";

const BASE_DT = 1 / 60;
const MAX_HISTORY = 300;
const STATS_EVERY_N_FRAMES = 6;

export function useSimulation(width: number, height: number, initialPopulation: number) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const worldRef = useRef<World | null>(null);
  const lastCreaturesRef = useRef<Float32Array>(new Float32Array(0));
  const pausedRef = useRef(false);
  const speedRef = useRef(1);
  const frameCountRef = useRef(0);
  const rafRef = useRef<number>(0);

  const [ready, setReady] = useState(false);
  const [paused, setPausedState] = useState(false);
  const [speed, setSpeedState] = useState(1);
  const [stats, setStats] = useState<Stats | null>(null);
  const [history, setHistory] = useState<Stats[]>([]);
  const [selected, setSelected] = useState<GenomeInfo | null>(null);
  const [seedTick, setSeedTick] = useState(0);

  const setPaused = useCallback((value: boolean) => {
    pausedRef.current = value;
    setPausedState(value);
  }, []);

  const setSpeed = useCallback((value: number) => {
    speedRef.current = value;
    setSpeedState(value);
  }, []);

  const reset = useCallback(() => setSeedTick((t) => t + 1), []);

  useEffect(() => {
    let cancelled = false;

    (async () => {
      const mod = await init();
      if (cancelled) return;
      void mod;
      const world = new World(width, height, initialPopulation, Date.now());
      worldRef.current = world;
      setStats(JSON.parse(world.stats_json()) as Stats);
      setHistory([]);
      setSelected(null);
      setReady(true);
    })();

    return () => {
      cancelled = true;
      worldRef.current?.free();
      worldRef.current = null;
      setReady(false);
    };
  }, [width, height, initialPopulation, seedTick]);

  useEffect(() => {
    if (!ready) return;

    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let lastTime = performance.now();

    const draw = (creatures: Float32Array, foods: Float32Array) => {
      ctx.fillStyle = "#0b0d12";
      ctx.fillRect(0, 0, width, height);

      ctx.fillStyle = "#3a9d5c";
      for (let i = 0; i < foods.length; i += 2) {
        const x = foods[i];
        const y = foods[i + 1];
        ctx.beginPath();
        ctx.arc(x, y, 2.2, 0, Math.PI * 2);
        ctx.fill();
      }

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
    };

    const tick = (now: number) => {
      const world = worldRef.current;
      if (!world) return;

      const rawDt = Math.min((now - lastTime) / 1000, 0.1);
      lastTime = now;

      if (!pausedRef.current) {
        const steps = Math.max(1, Math.round(speedRef.current));
        for (let s = 0; s < steps; s++) {
          world.step(BASE_DT);
        }
        void rawDt;
      }

      const creatures = world.creatures_buffer();
      const foods = world.foods_buffer();
      lastCreaturesRef.current = creatures;
      draw(creatures, foods);

      frameCountRef.current += 1;
      if (frameCountRef.current % STATS_EVERY_N_FRAMES === 0) {
        const s = JSON.parse(world.stats_json()) as Stats;
        setStats(s);
        setHistory((h) => {
          const next = [...h, s];
          return next.length > MAX_HISTORY ? next.slice(next.length - MAX_HISTORY) : next;
        });
      }

      rafRef.current = requestAnimationFrame(tick);
    };

    rafRef.current = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafRef.current);
  }, [ready, width, height]);

  const handleCanvasClick = useCallback((event: React.MouseEvent<HTMLCanvasElement>) => {
    const world = worldRef.current;
    const canvas = canvasRef.current;
    if (!world || !canvas) return;

    const rect = canvas.getBoundingClientRect();
    const scaleX = canvas.width / rect.width;
    const scaleY = canvas.height / rect.height;
    const clickX = (event.clientX - rect.left) * scaleX;
    const clickY = (event.clientY - rect.top) * scaleY;

    const creatures = lastCreaturesRef.current;
    let bestIndex = -1;
    let bestDist = 20; // px click tolerance
    for (let i = 0, idx = 0; i < creatures.length; i += CREATURE_STRIDE, idx++) {
      const dx = creatures[i] - clickX;
      const dy = creatures[i + 1] - clickY;
      const dist = Math.sqrt(dx * dx + dy * dy);
      if (dist < bestDist) {
        bestDist = dist;
        bestIndex = idx;
      }
    }

    if (bestIndex === -1) {
      setSelected(null);
      return;
    }
    const json = world.inspect_genome(bestIndex);
    setSelected(json ? (JSON.parse(json) as GenomeInfo) : null);
  }, []);

  return {
    canvasRef,
    ready,
    stats,
    history,
    selected,
    paused,
    setPaused,
    speed,
    setSpeed,
    reset,
    handleCanvasClick,
  };
}
