import { useEffect, useRef } from "react";
import type { Stats } from "../sim/types";

const WIDTH = 320;
const HEIGHT = 90;

export function PopulationChart({ history }: { history: Stats[] }) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const ctx = canvasRef.current?.getContext("2d");
    if (!ctx || history.length < 2) return;

    ctx.clearRect(0, 0, WIDTH, HEIGHT);

    const maxPop = Math.max(1, ...history.map((h) => h.population));
    const stepX = WIDTH / (history.length - 1);

    ctx.strokeStyle = "#6d8dff";
    ctx.lineWidth = 2;
    ctx.beginPath();
    history.forEach((h, i) => {
      const x = i * stepX;
      const y = HEIGHT - (h.population / maxPop) * HEIGHT;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.stroke();

    const maxGen = Math.max(1, ...history.map((h) => h.avgGeneration));
    ctx.strokeStyle = "#4ade80";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    history.forEach((h, i) => {
      const x = i * stepX;
      const y = HEIGHT - (h.avgGeneration / maxGen) * HEIGHT;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.stroke();
  }, [history]);

  return (
    <div>
      <canvas ref={canvasRef} width={WIDTH} height={HEIGHT} style={{ width: "100%", height: HEIGHT }} />
      <div className="legend">
        <span>
          <i style={{ background: "#6d8dff" }} /> популяция
        </span>
        <span>
          <i style={{ background: "#4ade80" }} /> среднее поколение
        </span>
      </div>
    </div>
  );
}
