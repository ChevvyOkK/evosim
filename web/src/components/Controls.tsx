export function Controls({
  paused,
  setPaused,
  speed,
  setSpeed,
  reset,
}: {
  paused: boolean;
  setPaused: (v: boolean) => void;
  speed: number;
  setSpeed: (v: number) => void;
  reset: () => void;
}) {
  return (
    <div className="controls">
      <button className="btn" onClick={() => setPaused(!paused)}>
        {paused ? "Продолжить" : "Пауза"}
      </button>
      <div className="speed-group">
        {[1, 2, 4].map((s) => (
          <button
            key={s}
            className={`btn-ghost${speed === s ? " active" : ""}`}
            onClick={() => setSpeed(s)}
          >
            {s}x
          </button>
        ))}
      </div>
      <button className="btn-ghost" onClick={reset}>
        Новый мир
      </button>
    </div>
  );
}
