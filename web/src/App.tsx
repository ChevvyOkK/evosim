import { useSimulation } from "./sim/useSimulation";
import { StatsPanel } from "./components/StatsPanel";
import { PopulationChart } from "./components/PopulationChart";
import { GenomeInspector } from "./components/GenomeInspector";
import { Controls } from "./components/Controls";

const WORLD_WIDTH = 900;
const WORLD_HEIGHT = 600;
const INITIAL_POPULATION = 60;

export default function App() {
  const sim = useSimulation(WORLD_WIDTH, WORLD_HEIGHT, INITIAL_POPULATION);
  return (
    <main className="app">
      <header className="header">
        <h1>EvoSim</h1>
        <p className="muted">
          Симуляция естественного отбора. Веса нейросети 8→6→2 наследуются и мутируют.
          Нажмите на существо, чтобы посмотреть его геном.
        </p>
      </header>

      <div className="layout">
        <section className="canvas-wrap" aria-label="Мир EvoSim">
          {sim.error ? (
            <div className="loading">
              <p role="alert">{sim.error}</p>
              <button className="btn" onClick={() => sim.reset(sim.seed)}>Повторить загрузку</button>
            </div>
          ) : !sim.ready && <div className="loading" role="status">Загружаем WASM-ядро…</div>}
          <canvas ref={sim.canvasRef} width={WORLD_WIDTH} height={WORLD_HEIGHT} onClick={sim.handleCanvasClick}
            aria-label="Поле симуляции" style={{ display: sim.ready ? "block" : "none" }} />
          <Controls ready={sim.ready} paused={sim.paused} setPaused={sim.setPaused} speed={sim.speed}
            setSpeed={sim.setSpeed} seed={sim.seed} reset={sim.reset} tick={sim.stats?.tick ?? 0}
            target={sim.target} runTo={sim.runTo} exportRun={sim.exportRun} />
        </section>

        <aside className="sidebar">
          <StatsPanel stats={sim.stats} />
          <section className="panel" aria-labelledby="history-heading">
            <h2 id="history-heading">История популяции</h2>
            <PopulationChart history={sim.history} />
          </section>
          <GenomeInspector genome={sim.selected} />
        </aside>
      </div>
    </main>
  );
}
