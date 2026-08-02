import { useSimulation } from "./sim/useSimulation";
import { StatsPanel } from "./components/StatsPanel";
import { PopulationChart } from "./components/PopulationChart";
import { GenomeInspector } from "./components/GenomeInspector";
import { Controls } from "./components/Controls";

const WORLD_WIDTH = 900;
const WORLD_HEIGHT = 600;
const INITIAL_POPULATION = 60;

export default function App() {
  const {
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
  } = useSimulation(WORLD_WIDTH, WORLD_HEIGHT, INITIAL_POPULATION);

  return (
    <div className="app">
      <header className="header">
        <h1>EvoSim</h1>
        <p className="muted">
          Существа с собственным мозгом (нейросеть 8→6→2, обученная генетическим алгоритмом)
          учатся находить еду и выживать. Кликните по существу, чтобы посмотреть его геном.
        </p>
      </header>

      <div className="layout">
        <div className="canvas-wrap">
          {!ready && <div className="loading">Загружаем WASM-ядро…</div>}
          <canvas
            ref={canvasRef}
            width={WORLD_WIDTH}
            height={WORLD_HEIGHT}
            onClick={handleCanvasClick}
            style={{ display: ready ? "block" : "none" }}
          />
          <Controls paused={paused} setPaused={setPaused} speed={speed} setSpeed={setSpeed} reset={reset} />
        </div>

        <aside className="sidebar">
          <StatsPanel stats={stats} />
          <div className="panel">
            <h3>История популяции</h3>
            <PopulationChart history={history} />
          </div>
          <GenomeInspector genome={selected} />
        </aside>
      </div>
    </div>
  );
}
