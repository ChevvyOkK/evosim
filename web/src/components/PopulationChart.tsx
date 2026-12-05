import { useEffect, useRef } from "react";
import type { Stats } from "../sim/types";

const WIDTH = 300;
const HEIGHT = 82;
const PADDING = 5;

function Series({ title, field, color, history }: {
  title: string;
  field: "population" | "avgGeneration";
  color: string;
  history: Stats[];
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const start = history[0];
  const end = history[history.length - 1];
  const max = Math.max(1, Math.ceil(Math.max(0, ...history.map((point) => point[field]))));

  useEffect(() => {
    const ctx = canvasRef.current?.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, WIDTH, HEIGHT);
    if (!start || !end) return;

    ctx.strokeStyle = "#343d50";
    ctx.beginPath();
    for (const y of [PADDING, HEIGHT / 2, HEIGHT - PADDING]) {
      ctx.moveTo(0, y);
      ctx.lineTo(WIDTH, y);
    }
    ctx.stroke();

    ctx.strokeStyle = color;
    ctx.fillStyle = color;
    ctx.lineWidth = 2;
    ctx.beginPath();
    history.forEach((point, index) => {
      const x = PADDING + (point.tick - start.tick) / Math.max(1, end.tick - start.tick) * (WIDTH - 2 * PADDING);
      const y = HEIGHT - PADDING - (point[field] / max) * (HEIGHT - 2 * PADDING);
      if (history.length === 1) {
        ctx.arc(x, y, 2.5, 0, 2 * Math.PI);
        ctx.fill();
      } else if (index === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.stroke();
  }, [start, end, history, field, color, max]);

  const last = end ? (field === "population" ? end[field] : end[field].toFixed(2)) : "—";

  return (
    <div className="chart-series">
      <div className="chart-heading">
        <span className="chart-marker" style={{ backgroundColor: color }} />{title}
        <strong>{last}</strong>
      </div>
      {start && end ? (
        <>
          <div className="chart-grid">
            <div className="chart-axis" aria-hidden="true"><span>{max}</span><span>0</span></div>
            <canvas ref={canvasRef} width={WIDTH} height={HEIGHT} role="img"
              aria-label={`${title}, последний замер ${last}. Тики с ${start.tick} по ${end.tick}.`} />
          </div>
          <div className="chart-domain" aria-hidden="true"><span>{start.tick}</span><span>{end.tick} тик</span></div>
        </>
      ) : <p className="muted">Пока нет замеров.</p>}
    </div>
  );
}

export function PopulationChart({ history }: { history: Stats[] }) {
  return (
    <div className="chart-stack">
      <Series title="Численность" field="population" color="#8da5ff" history={history} />
      <Series title="Среднее поколение" field="avgGeneration" color="#4ade80" history={history} />
    </div>
  );
}
