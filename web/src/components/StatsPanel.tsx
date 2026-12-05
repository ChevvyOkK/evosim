import type { Stats } from "../sim/types";

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="stat-row">
      <dt className="muted">{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}

export function StatsPanel({ stats }: { stats: Stats | null }) {
  if (!stats) return null;
  return (
    <section className="panel" aria-labelledby="population-heading">
      <h2 id="population-heading">Популяция</h2>
      <dl className="stats">
        <Row label="Тик" value={stats.tick.toString()} />
        <Row label="Особей" value={stats.population.toString()} />
        <Row label="Ср. энергия" value={stats.avgEnergy.toFixed(1)} />
        <Row label="Ср. поколение" value={stats.avgGeneration.toFixed(2)} />
        <Row label="Ср. скорость (ген)" value={stats.avgMaxSpeedGene.toFixed(1)} />
        <Row label="Ср. зрение (ген)" value={stats.avgVisionGene.toFixed(1)} />
        <Row label="Рождений всего" value={stats.births.toString()} />
        <Row label="Смертей всего" value={stats.deaths.toString()} />
      </dl>
    </section>
  );
}
