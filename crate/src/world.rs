use crate::creature::{Creature, MAX_AGE_SECONDS, MAX_ENERGY, REPRO_COST, REPRO_THRESHOLD};
use crate::genome::Genome;
use crate::neural_net::{NeuralNet, INPUTS};
use crate::quadtree::QuadTree;
use crate::rng::Rng;

const FOOD_RADIUS: f32 = 3.0;
const FOOD_ENERGY: f32 = 32.0;
const MAX_FOOD: usize = 400;
const FOOD_SPAWN_PER_SECOND: f32 = 12.0;

const BASE_METABOLISM: f32 = 3.0;
const MOVE_COST_FACTOR: f32 = 0.02;
const TURN_RATE: f32 = 4.0; // radians/sec at full turn output

// Sexual reproduction: two creatures close enough, both above a (lower)
// energy bar, produce one crossover child instead of splitting solo. Kept
// separate from — and cheaper than — asexual reproduction so mating is the
// "efficient" path when a partner happens to be nearby.
const MATE_RADIUS: f32 = 14.0;
const MATE_ENERGY_THRESHOLD: f32 = 90.0;
const MATE_COST: f32 = 40.0;

pub struct Food {
    pub x: f32,
    pub y: f32,
    pub alive: bool,
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub tick: u64,
    pub population: usize,
    pub avg_energy: f32,
    pub avg_generation: f32,
    pub avg_max_speed_gene: f32,
    pub avg_vision_gene: f32,
    pub births: u64,
    pub deaths: u64,
}

pub struct World {
    pub width: f32,
    pub height: f32,
    pub creatures: Vec<Creature>,
    pub foods: Vec<Food>,
    rng: Rng,
    food_spawn_accumulator: f32,
    pub stats: Stats,
}

fn wrap(value: f32, max: f32) -> f32 {
    if value < 0.0 {
        value + max
    } else if value >= max {
        value - max
    } else {
        value
    }
}

/// Shortest signed distance from `a` to `b` on a wraparound axis of length `max`.
fn wrapped_delta(a: f32, b: f32, max: f32) -> f32 {
    let raw = b - a;
    if raw > max / 2.0 {
        raw - max
    } else if raw < -max / 2.0 {
        raw + max
    } else {
        raw
    }
}

/// Per-creature decision computed from a read-only pass over the world,
/// applied in a second pass so the borrow checker never has to hold a
/// mutable creature borrow next to the immutable spatial queries.
struct Decision {
    turn: f32,
    speed: f32,
    eaten_food: Option<usize>,
    food_dist: Option<f32>,
    /// Index of a nearby, energy-ready partner this creature may mate with
    /// this tick. Only ever set on the lower-indexed side of a pair, so each
    /// potential pairing is considered exactly once in pass 2.
    mate_with: Option<usize>,
}

impl World {
    pub fn new(width: f32, height: f32, initial_population: usize, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut creatures = Vec::with_capacity(initial_population);
        for _ in 0..initial_population {
            let genome = Genome::random(&mut rng);
            creatures.push(Creature::new(
                rng.range(0.0, width),
                rng.range(0.0, height),
                rng.range(0.0, std::f32::consts::TAU),
                genome,
                0,
            ));
        }

        let mut world = World {
            width,
            height,
            creatures,
            foods: Vec::new(),
            rng,
            food_spawn_accumulator: 0.0,
            stats: Stats::default(),
        };
        world.seed_food(MAX_FOOD / 2);
        world.recompute_stats();
        world
    }

    fn seed_food(&mut self, count: usize) {
        for _ in 0..count {
            self.spawn_food();
        }
    }

    fn spawn_food(&mut self) {
        if self.foods.len() >= MAX_FOOD {
            return;
        }
        self.foods.push(Food {
            x: self.rng.range(0.0, self.width),
            y: self.rng.range(0.0, self.height),
            alive: true,
        });
    }

    fn build_food_tree(&self) -> QuadTree {
        let mut tree =
            QuadTree::new(self.width / 2.0, self.height / 2.0, self.width / 2.0, self.height / 2.0);
        for (i, f) in self.foods.iter().enumerate() {
            if f.alive {
                tree.insert(f.x, f.y, i);
            }
        }
        tree
    }

    fn build_creature_tree(&self) -> QuadTree {
        let mut tree =
            QuadTree::new(self.width / 2.0, self.height / 2.0, self.width / 2.0, self.height / 2.0);
        for (i, c) in self.creatures.iter().enumerate() {
            if c.alive {
                tree.insert(c.x, c.y, i);
            }
        }
        tree
    }

    fn nearest_food(&self, tree: &QuadTree, x: f32, y: f32, radius: f32) -> Option<(usize, f32)> {
        let mut candidates = Vec::new();
        tree.query_radius(x, y, radius, &mut candidates);
        candidates
            .into_iter()
            .filter(|&idx| self.foods[idx].alive)
            .map(|idx| {
                let dx = wrapped_delta(x, self.foods[idx].x, self.width);
                let dy = wrapped_delta(y, self.foods[idx].y, self.height);
                (idx, (dx * dx + dy * dy).sqrt())
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn nearest_creature(
        &self,
        tree: &QuadTree,
        x: f32,
        y: f32,
        radius: f32,
        exclude: usize,
    ) -> Option<(usize, f32)> {
        let mut candidates = Vec::new();
        tree.query_radius(x, y, radius, &mut candidates);
        candidates
            .into_iter()
            .filter(|&idx| idx != exclude && self.creatures[idx].alive)
            .map(|idx| {
                let dx = wrapped_delta(x, self.creatures[idx].x, self.width);
                let dy = wrapped_delta(y, self.creatures[idx].y, self.height);
                (idx, (dx * dx + dy * dy).sqrt())
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn build_inputs(
        &self,
        x: f32,
        y: f32,
        vision: f32,
        energy: f32,
        nearest_food: Option<(usize, f32)>,
        nearest_creature: Option<(usize, f32)>,
    ) -> [f32; INPUTS] {
        let mut inputs = [0f32; INPUTS];

        if let Some((idx, dist)) = nearest_food {
            inputs[0] = wrapped_delta(x, self.foods[idx].x, self.width) / vision;
            inputs[1] = wrapped_delta(y, self.foods[idx].y, self.height) / vision;
            inputs[2] = dist / vision;
        } else {
            inputs[2] = 1.0;
        }

        if let Some((idx, dist)) = nearest_creature {
            inputs[3] = wrapped_delta(x, self.creatures[idx].x, self.width) / vision;
            inputs[4] = wrapped_delta(y, self.creatures[idx].y, self.height) / vision;
            inputs[5] = dist / vision;
        } else {
            inputs[5] = 1.0;
        }

        inputs[6] = (energy / MAX_ENERGY).clamp(0.0, 1.0);
        inputs[7] = 1.0; // bias
        inputs
    }

    pub fn step(&mut self, dt: f32) {
        let food_tree = self.build_food_tree();
        let creature_tree = self.build_creature_tree();
        let original_len = self.creatures.len();

        // Pass 1 (read-only): decide what every creature wants to do.
        let mut decisions: Vec<Option<Decision>> = Vec::with_capacity(original_len);
        for i in 0..original_len {
            if !self.creatures[i].alive {
                decisions.push(None);
                continue;
            }
            let (x, y, energy, vision) = {
                let c = &self.creatures[i];
                (c.x, c.y, c.energy, c.genome.vision_range())
            };

            let nearest_food = self.nearest_food(&food_tree, x, y, vision);
            let nearest_creature = self.nearest_creature(&creature_tree, x, y, vision, i);
            let inputs = self.build_inputs(x, y, vision, energy, nearest_food, nearest_creature);

            let net = NeuralNet::from_weights(self.creatures[i].genome.weights());
            let [turn, throttle] = net.forward(&inputs);
            let speed = ((throttle + 1.0) / 2.0).clamp(0.0, 1.0) * self.creatures[i].genome.max_speed();

            let eat_radius = self.creatures[i].genome.size() + FOOD_RADIUS;
            let (eaten_food, food_dist) = match nearest_food {
                Some((idx, dist)) if dist <= eat_radius => (Some(idx), Some(dist)),
                _ => (None, None),
            };

            // Only the lower-indexed side of a pair proposes mating, so a
            // (nearest-neighbor) relationship is never double-counted.
            let mate_with = match nearest_creature {
                Some((j, dist))
                    if j > i
                        && dist <= MATE_RADIUS
                        && energy >= MATE_ENERGY_THRESHOLD
                        && self.creatures[j].energy >= MATE_ENERGY_THRESHOLD =>
                {
                    Some(j)
                }
                _ => None,
            };

            decisions.push(Some(Decision {
                turn: turn.clamp(-1.0, 1.0),
                speed,
                eaten_food,
                food_dist,
                mate_with,
            }));
        }

        // Pass 2 (mutate): apply movement, metabolism, eating, reproduction, death.
        let mut newborns: Vec<Creature> = Vec::new();
        let mut eaten_food_indices: Vec<usize> = Vec::new();
        let mut births = 0u64;
        let mut deaths = 0u64;
        let mut mated = vec![false; original_len];

        for i in 0..original_len {
            let Some(decision) = &decisions[i] else {
                continue;
            };

            self.creatures[i].angle += decision.turn * TURN_RATE * dt;
            let angle = self.creatures[i].angle;
            self.creatures[i].x = wrap(self.creatures[i].x + angle.cos() * decision.speed * dt, self.width);
            self.creatures[i].y = wrap(self.creatures[i].y + angle.sin() * decision.speed * dt, self.height);
            self.creatures[i].energy -= (BASE_METABOLISM + decision.speed * MOVE_COST_FACTOR) * dt;
            self.creatures[i].age += dt;

            if let (Some(food_idx), Some(_)) = (decision.eaten_food, decision.food_dist) {
                self.creatures[i].energy = (self.creatures[i].energy + FOOD_ENERGY).min(MAX_ENERGY);
                eaten_food_indices.push(food_idx);
            }

            if let Some(j) = decision.mate_with {
                // Guard against a third creature having already claimed
                // either party this tick (e.g. two lower-indexed creatures
                // both nearest to the same partner).
                if !mated[i] && !mated[j] && self.creatures[j].alive {
                    let child_genome = {
                        let a = &self.creatures[i].genome;
                        let b = &self.creatures[j].genome;
                        a.crossover(b, &mut self.rng)
                    };
                    self.creatures[i].energy -= MATE_COST;
                    self.creatures[j].energy -= MATE_COST;
                    let child_angle = self.rng.range(0.0, std::f32::consts::TAU);
                    let gen = self.creatures[i].generation.max(self.creatures[j].generation) + 1;
                    let (cx, cy) = (self.creatures[i].x, self.creatures[i].y);
                    newborns.push(Creature::new(cx, cy, child_angle, child_genome, gen));
                    mated[i] = true;
                    mated[j] = true;
                    births += 1;
                }
            } else if self.creatures[i].energy >= REPRO_THRESHOLD {
                self.creatures[i].energy -= REPRO_COST;
                let child_genome = self.creatures[i].genome.reproduce(&mut self.rng);
                let child_angle = self.rng.range(0.0, std::f32::consts::TAU);
                let (cx, cy, gen) = (self.creatures[i].x, self.creatures[i].y, self.creatures[i].generation);
                newborns.push(Creature::new(cx, cy, child_angle, child_genome, gen + 1));
                births += 1;
            }

            if self.creatures[i].energy <= 0.0 || self.creatures[i].age > MAX_AGE_SECONDS {
                self.creatures[i].alive = false;
                deaths += 1;
            }
        }

        for idx in eaten_food_indices {
            self.foods[idx].alive = false;
        }
        self.foods.retain(|f| f.alive);

        self.creatures.append(&mut newborns);
        self.creatures.retain(|c| c.alive);

        self.food_spawn_accumulator += FOOD_SPAWN_PER_SECOND * dt;
        while self.food_spawn_accumulator >= 1.0 {
            self.spawn_food();
            self.food_spawn_accumulator -= 1.0;
        }

        self.stats.tick += 1;
        self.stats.births += births;
        self.stats.deaths += deaths;
        self.recompute_stats();
    }

    fn recompute_stats(&mut self) {
        let population = self.creatures.len();
        self.stats.population = population;
        if population == 0 {
            self.stats.avg_energy = 0.0;
            self.stats.avg_generation = 0.0;
            self.stats.avg_max_speed_gene = 0.0;
            self.stats.avg_vision_gene = 0.0;
            return;
        }
        let mut energy_sum = 0.0;
        let mut generation_sum = 0.0;
        let mut speed_gene_sum = 0.0;
        let mut vision_gene_sum = 0.0;
        for c in &self.creatures {
            energy_sum += c.energy;
            generation_sum += c.generation as f32;
            speed_gene_sum += c.genome.max_speed();
            vision_gene_sum += c.genome.vision_range();
        }
        let n = population as f32;
        self.stats.avg_energy = energy_sum / n;
        self.stats.avg_generation = generation_sum / n;
        self.stats.avg_max_speed_gene = speed_gene_sum / n;
        self.stats.avg_vision_gene = vision_gene_sum / n;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_creature(x: f32, y: f32, energy: f32, rng: &mut Rng) -> Creature {
        let genome = Genome::random(rng);
        let mut c = Creature::new(x, y, 0.0, genome, 0);
        c.energy = energy;
        c
    }

    #[test]
    fn solo_creature_reproduces_asexually_above_threshold() {
        let mut world = World::new(1000.0, 1000.0, 0, 1);
        let mut rng = Rng::new(2);
        world.creatures.push(make_creature(500.0, 500.0, REPRO_THRESHOLD + 5.0, &mut rng));

        world.step(0.001);

        assert_eq!(world.creatures.len(), 2);
        assert_eq!(world.stats.births, 1);
    }

    #[test]
    fn two_nearby_well_fed_creatures_mate_instead_of_reproducing_solo() {
        let mut world = World::new(1000.0, 1000.0, 0, 3);
        let mut rng = Rng::new(4);
        world.creatures.push(make_creature(500.0, 500.0, MATE_ENERGY_THRESHOLD + 5.0, &mut rng));
        world.creatures.push(make_creature(505.0, 500.0, MATE_ENERGY_THRESHOLD + 5.0, &mut rng));

        world.step(0.001);

        assert_eq!(world.creatures.len(), 3, "mating should add exactly one child");
        assert_eq!(world.stats.births, 1);
        // Both parents should have paid ~MATE_COST (plus negligible metabolism at dt=0.001).
        assert!(world.creatures[0].energy < MATE_ENERGY_THRESHOLD + 5.0 - MATE_COST + 1.0);
        assert!(world.creatures[1].energy < MATE_ENERGY_THRESHOLD + 5.0 - MATE_COST + 1.0);
    }

    #[test]
    fn distant_well_fed_creatures_do_not_mate() {
        let mut world = World::new(1000.0, 1000.0, 0, 5);
        let mut rng = Rng::new(6);
        world.creatures.push(make_creature(100.0, 100.0, MATE_ENERGY_THRESHOLD + 5.0, &mut rng));
        world.creatures.push(make_creature(900.0, 900.0, MATE_ENERGY_THRESHOLD + 5.0, &mut rng));

        world.step(0.001);

        assert_eq!(world.creatures.len(), 2, "creatures far apart should not produce a child");
        assert_eq!(world.stats.births, 0);
    }

    #[test]
    fn low_energy_creature_neither_mates_nor_reproduces() {
        let mut world = World::new(1000.0, 1000.0, 0, 7);
        let mut rng = Rng::new(8);
        world.creatures.push(make_creature(500.0, 500.0, 20.0, &mut rng));
        world.creatures.push(make_creature(505.0, 500.0, 20.0, &mut rng));

        world.step(0.001);

        assert_eq!(world.creatures.len(), 2);
        assert_eq!(world.stats.births, 0);
    }

    #[test]
    fn dead_creatures_are_removed_after_a_step() {
        let mut world = World::new(1000.0, 1000.0, 0, 9);
        let mut rng = Rng::new(10);
        // Energy at/below zero should be culled by the end of the tick.
        world.creatures.push(make_creature(500.0, 500.0, 0.01, &mut rng));

        world.step(1.0); // a full second easily exceeds the tiny remaining energy

        assert_eq!(world.creatures.len(), 0);
        assert_eq!(world.stats.deaths, 1);
    }
}
