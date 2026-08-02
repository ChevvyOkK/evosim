import type { GenomeInfo } from "../sim/types";

function WeightGrid({ weights }: { weights: number[] }) {
  return (
    <div className="weight-grid">
      {weights.map((w, i) => {
        const clamped = Math.max(-2, Math.min(2, w));
        const intensity = Math.round((Math.abs(clamped) / 2) * 255);
        const color =
          clamped >= 0 ? `rgb(${255 - intensity}, ${255 - intensity}, 255)` : `rgb(255, ${255 - intensity}, ${255 - intensity})`;
        return <div key={i} className="weight-cell" style={{ background: color }} title={w.toFixed(2)} />;
      })}
    </div>
  );
}

export function GenomeInspector({ genome }: { genome: GenomeInfo | null }) {
  if (!genome) {
    return (
      <div className="panel">
        <h3>Геном</h3>
        <p className="muted">Кликните по существу на карте, чтобы увидеть его геном и мозг.</p>
      </div>
    );
  }

  return (
    <div className="panel">
      <h3>
        Геном{" "}
        <span
          className="hue-swatch"
          style={{ background: `hsl(${genome.hue}, 70%, 55%)` }}
        />
      </h3>
      <div className="stat-row">
        <span className="muted">Поколение</span>
        <span>{genome.generation}</span>
      </div>
      <div className="stat-row">
        <span className="muted">Энергия</span>
        <span>{genome.energy.toFixed(1)}</span>
      </div>
      <div className="stat-row">
        <span className="muted">Возраст</span>
        <span>{genome.age.toFixed(1)}s</span>
      </div>
      <div className="stat-row">
        <span className="muted">Макс. скорость</span>
        <span>{genome.maxSpeed.toFixed(1)}</span>
      </div>
      <div className="stat-row">
        <span className="muted">Радиус зрения</span>
        <span>{genome.visionRange.toFixed(1)}</span>
      </div>
      <div className="stat-row">
        <span className="muted">Размер</span>
        <span>{genome.size.toFixed(1)}</span>
      </div>
      <p className="muted" style={{ marginTop: 10, marginBottom: 4 }}>
        Веса нейросети (8→6→2)
      </p>
      <WeightGrid weights={genome.weights} />
    </div>
  );
}
