mod creature;
mod genome;
mod neural_net;
mod quadtree;
mod rng;
mod world;

use serde::Serialize;
use wasm_bindgen::prelude::*;
use world::World as InnerWorld;

const CREATURE_FIELDS: usize = 6; // x, y, angle, energy_norm, hue, size
const FOOD_FIELDS: usize = 2; // x, y
const TICKS_PER_SECOND: u32 = 60;

#[wasm_bindgen]
pub fn ticks_per_second() -> u32 {
    TICKS_PER_SECOND
}

#[wasm_bindgen]
pub fn model_version() -> u32 {
    2
}

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub struct World {
    inner: InnerWorld,
}

#[derive(Serialize)]
struct StatsJson {
    tick: u64,
    population: usize,
    #[serde(rename = "avgEnergy")]
    avg_energy: f32,
    #[serde(rename = "avgGeneration")]
    avg_generation: f32,
    #[serde(rename = "avgMaxSpeedGene")]
    avg_max_speed_gene: f32,
    #[serde(rename = "avgVisionGene")]
    avg_vision_gene: f32,
    births: u64,
    deaths: u64,
}

#[derive(Serialize)]
struct GenomeJson {
    generation: u32,
    energy: f32,
    age: f32,
    #[serde(rename = "maxSpeed")]
    max_speed: f32,
    #[serde(rename = "visionRange")]
    vision_range: f32,
    size: f32,
    hue: f32,
    weights: Vec<f32>,
}

#[wasm_bindgen]
impl World {
    #[wasm_bindgen(constructor)]
    pub fn new(width: f32, height: f32, initial_population: usize, seed: f64) -> World {
        World {
            inner: InnerWorld::new(width, height, initial_population, seed as u64),
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.inner.step(dt);
    }

    pub fn step_fixed(&mut self) {
        self.inner.step(1.0 / TICKS_PER_SECOND as f32);
    }

    /// Flattened [x, y, angle, energyNorm, hue, size] per creature, ready
    /// for the JS side to draw without per-object marshalling overhead.
    pub fn creatures_buffer(&self) -> Vec<f32> {
        let mut buf = Vec::with_capacity(self.inner.creatures.len() * CREATURE_FIELDS);
        for c in &self.inner.creatures {
            buf.push(c.x);
            buf.push(c.y);
            buf.push(c.angle);
            buf.push((c.energy / creature::MAX_ENERGY).clamp(0.0, 1.0));
            buf.push(c.genome.hue());
            buf.push(c.genome.size());
        }
        buf
    }

    /// Flattened [x, y] per food pellet.
    pub fn foods_buffer(&self) -> Vec<f32> {
        let mut buf = Vec::with_capacity(self.inner.foods.len() * FOOD_FIELDS);
        for f in &self.inner.foods {
            buf.push(f.x);
            buf.push(f.y);
        }
        buf
    }

    pub fn population(&self) -> usize {
        self.inner.creatures.len()
    }

    pub fn stats_json(&self) -> String {
        let s = &self.inner.stats;
        let json = StatsJson {
            tick: s.tick,
            population: s.population,
            avg_energy: s.avg_energy,
            avg_generation: s.avg_generation,
            avg_max_speed_gene: s.avg_max_speed_gene,
            avg_vision_gene: s.avg_vision_gene,
            births: s.births,
            deaths: s.deaths,
        };
        serde_json::to_string(&json).unwrap_or_default()
    }

    /// Genome + phenotype detail for the creature currently at `index` in
    /// `creatures_buffer()`'s order. Call right after fetching the buffer —
    /// the index is only valid for the current tick.
    pub fn inspect_genome(&self, index: usize) -> Option<String> {
        let c = self.inner.creatures.get(index)?;
        let json = GenomeJson {
            generation: c.generation,
            energy: c.energy,
            age: c.age,
            max_speed: c.genome.max_speed(),
            vision_range: c.genome.vision_range(),
            size: c.genome.size(),
            hue: c.genome.hue(),
            weights: c.genome.weights().to_vec(),
        };
        serde_json::to_string(&json).ok()
    }
}
