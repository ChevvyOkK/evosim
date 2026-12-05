import { useState } from "react";
import { MAX_RUN_TICKS } from "../sim/useSimulation";

export function Controls({
  ready, paused, setPaused, speed, setSpeed, seed, reset, tick, target, runTo, exportRun,
}: {
  ready: boolean;
  paused: boolean;
  setPaused: (value: boolean) => void;
  speed: number;
  setSpeed: (value: number) => void;
  seed: number;
  reset: (seed: number) => void;
  tick: number;
  target: number | null;
  runTo: (tick: number) => void;
  exportRun: () => void;
}) {
  const [seedInput, setSeedInput] = useState(String(seed));
  const [targetInput, setTargetInput] = useState("600");
  const parsedSeed = Number(seedInput);
  const targetTick = Number(targetInput);
  const validSeed = /^\d+$/.test(seedInput) && Number.isSafeInteger(parsedSeed);
  const validTarget = Number.isSafeInteger(targetTick) && targetTick > tick && targetTick - tick <= MAX_RUN_TICKS;

  return (
    <div className="controls">
      <div className="control-row">
        <button className="btn" disabled={!ready} onClick={() => setPaused(target !== null || !paused)}>
          {target !== null ? "Остановить прогон" : paused ? "Продолжить" : "Пауза"}
        </button>
        <div className="speed-group" aria-label="Скорость симуляции" role="group">
          {[1, 2, 4].map((rate) => (
            <button key={rate} className="btn-ghost" aria-pressed={speed === rate}
              disabled={!ready || target !== null} onClick={() => setSpeed(rate)}>
              {rate}×
            </button>
          ))}
        </div>
      </div>
      <div className="experiment-controls">
        <form className="control-row" onSubmit={(event) => {
          event.preventDefault();
          if (validSeed) reset(parsedSeed);
        }}>
          <label htmlFor="seed">Seed</label>
          <input id="seed" inputMode="numeric" pattern="[0-9]+" maxLength={16} required
            value={seedInput} onChange={(event) => setSeedInput(event.target.value)} />
          <button type="submit" className="btn-ghost" disabled={!ready || !validSeed}>
            Сбросить мир
          </button>
          <button type="button" className="btn-ghost" disabled={!ready} onClick={() => {
            const randomSeed = crypto.getRandomValues(new Uint32Array(1))[0];
            setSeedInput(String(randomSeed));
            reset(randomSeed);
          }}>
            Случайный seed
          </button>
        </form>
        <form className="control-row" onSubmit={(event) => {
          event.preventDefault();
          if (validTarget) runTo(targetTick);
        }}>
          <label htmlFor="target-tick">До тика</label>
          <input id="target-tick" type="number" step={1} min={tick + 1} max={tick + MAX_RUN_TICKS}
            value={targetInput} onChange={(event) => setTargetInput(event.target.value)} />
          <button type="submit" className="btn-ghost" disabled={!ready || !paused || target !== null || !validTarget}>
            Запустить прогон
          </button>
          <button type="button" className="btn-ghost" disabled={!ready || target !== null} onClick={exportRun}>
            Скачать JSON
          </button>
        </form>
        <p className="muted run-caption">Текущий seed {seed}.
          {target !== null && ` Прогон до тика ${target}…`}
          {!paused && " Для точного прогона поставьте мир на паузу."}
        </p>
      </div>
    </div>
  );
}
