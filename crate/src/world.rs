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

#[derive(Default, Clone, Copy, Debug, PartialEq)]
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
    /// Nearest eligible partner in the pre-movement snapshot.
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
        let mut tree = QuadTree::new(
            self.width / 2.0,
            self.height / 2.0,
            self.width / 2.0,
            self.height / 2.0,
        );
        for (i, f) in self.foods.iter().enumerate() {
            if f.alive {
                tree.insert(f.x, f.y, i);
            }
        }
        tree
    }

    fn build_creature_tree(&self) -> QuadTree {
        let mut tree = QuadTree::new(
            self.width / 2.0,
            self.height / 2.0,
            self.width / 2.0,
            self.height / 2.0,
        );
        for (i, c) in self.creatures.iter().enumerate() {
            if c.alive {
                tree.insert(c.x, c.y, i);
            }
        }
        tree
    }

    fn candidates(&self, tree: &QuadTree, x: f32, y: f32, radius: f32, out: &mut Vec<usize>) {
        out.clear();
        // Search periodic images only when the circle touches a world edge.
        let xs = [x, x + self.width, x - self.width];
        let ys = [y, y + self.height, y - self.height];
        let x_crosses = [true, x < radius, x + radius >= self.width];
        let y_crosses = [true, y < radius, y + radius >= self.height];
        for (cx, x_used) in xs.into_iter().zip(x_crosses) {
            for (cy, y_used) in ys.into_iter().zip(y_crosses) {
                if x_used && y_used {
                    tree.query_radius(cx, cy, radius, out);
                }
            }
        }
    }

    fn distance_squared(&self, x: f32, y: f32, other_x: f32, other_y: f32) -> f32 {
        let dx = wrapped_delta(x, other_x, self.width);
        let dy = wrapped_delta(y, other_y, self.height);
        dx * dx + dy * dy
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
        let mut candidates = Vec::new();
        for i in 0..original_len {
            if !self.creatures[i].alive {
                decisions.push(None);
                continue;
            }
            let (x, y, energy, vision) = {
                let c = &self.creatures[i];
                (c.x, c.y, c.energy, c.genome.vision_range())
            };

            let by_distance = |a: &(usize, f32), b: &(usize, f32)| {
                a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0))
            };
            self.candidates(&food_tree, x, y, vision, &mut candidates);
            let nearest_food = candidates
                .iter()
                .map(|&id| {
                    let food = &self.foods[id];
                    (id, self.distance_squared(x, y, food.x, food.y))
                })
                .min_by(by_distance)
                .map(|(id, d)| (id, d.sqrt()));

            self.candidates(&creature_tree, x, y, vision, &mut candidates);
            let nearby = candidates.iter().filter(|&&id| id != i).map(|&id| {
                let other = &self.creatures[id];
                (id, self.distance_squared(x, y, other.x, other.y))
            });
            let nearest_creature = nearby
                .clone()
                .min_by(by_distance)
                .map(|(id, d)| (id, d.sqrt()));
            let mate_with = if energy >= MATE_ENERGY_THRESHOLD {
                nearby
                    .filter(|&(id, d)| {
                        d <= MATE_RADIUS * MATE_RADIUS
                            && self.creatures[id].energy >= MATE_ENERGY_THRESHOLD
                    })
                    .min_by(by_distance)
                    .map(|(id, _)| id)
            } else {
                None
            };

            let inputs = self.build_inputs(x, y, vision, energy, nearest_food, nearest_creature);
            let net = NeuralNet::from_weights(self.creatures[i].genome.weights());
            let [turn, throttle] = net.forward(&inputs);
            let speed =
                ((throttle + 1.0) / 2.0).clamp(0.0, 1.0) * self.creatures[i].genome.max_speed();
            let eat_radius = self.creatures[i].genome.size() + FOOD_RADIUS;
            let eaten_food = nearest_food
                .filter(|&(_, dist)| dist <= eat_radius)
                .map(|(id, _)| id);

            decisions.push(Some(Decision {
                turn: turn.clamp(-1.0, 1.0),
                speed,
                eaten_food,
                mate_with,
            }));
        }

        // Apply movement and food in stable entity order. A pellet can be claimed once.
        let mut deaths = 0u64;
        for (creature, decision) in self.creatures.iter_mut().zip(&decisions) {
            let Some(decision) = decision else {
                continue;
            };

            creature.angle += decision.turn * TURN_RATE * dt;
            creature.x = wrap(
                creature.x + creature.angle.cos() * decision.speed * dt,
                self.width,
            );
            creature.y = wrap(
                creature.y + creature.angle.sin() * decision.speed * dt,
                self.height,
            );
            creature.energy -= (BASE_METABOLISM + decision.speed * MOVE_COST_FACTOR) * dt;
            creature.age += dt;

            if let Some(food) = decision
                .eaten_food
                .map(|id| &mut self.foods[id])
                .filter(|food| food.alive)
            {
                food.alive = false;
                creature.energy = (creature.energy + FOOD_ENERGY).min(MAX_ENERGY);
            }
            if creature.energy <= 0.0 || creature.age > MAX_AGE_SECONDS {
                creature.alive = false;
                deaths += 1;
            }
        }

        // Try pairs before solo reproduction and reserve both parents for this tick.
        let mut newborns = Vec::new();
        let mut mated = vec![false; original_len];
        for (i, decision) in decisions.iter().enumerate() {
            let Some(j) = decision.as_ref().and_then(|d| d.mate_with) else {
                continue;
            };
            let eligible = |id: usize| {
                !mated[id]
                    && self.creatures[id].alive
                    && self.creatures[id].energy >= MATE_ENERGY_THRESHOLD
            };
            if !eligible(i) || !eligible(j) {
                continue;
            }

            let a = &self.creatures[i];
            let b = &self.creatures[j];
            let genome = a.genome.crossover(&b.genome, &mut self.rng);
            let angle = self.rng.range(0.0, std::f32::consts::TAU);
            newborns.push(Creature::new(
                a.x,
                a.y,
                angle,
                genome,
                a.generation.max(b.generation) + 1,
            ));
            self.creatures[i].energy -= MATE_COST;
            self.creatures[j].energy -= MATE_COST;
            mated[i] = true;
            mated[j] = true;
        }

        for (creature, mated) in self.creatures.iter_mut().zip(mated) {
            if creature.alive && !mated && creature.energy >= REPRO_THRESHOLD {
                creature.energy -= REPRO_COST;
                let genome = creature.genome.reproduce(&mut self.rng);
                let angle = self.rng.range(0.0, std::f32::consts::TAU);
                newborns.push(Creature::new(
                    creature.x,
                    creature.y,
                    angle,
                    genome,
                    creature.generation + 1,
                ));
            }
        }

        let births = newborns.len() as u64;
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
        world
            .creatures
            .push(make_creature(500.0, 500.0, REPRO_THRESHOLD + 5.0, &mut rng));

        world.step(0.001);

        assert_eq!(world.creatures.len(), 2);
        assert_eq!(world.stats.births, 1);
    }

    #[test]
    fn two_nearby_well_fed_creatures_mate_instead_of_reproducing_solo() {
        let mut world = World::new(1000.0, 1000.0, 0, 3);
        let mut rng = Rng::new(4);
        world.creatures.push(make_creature(
            500.0,
            500.0,
            MATE_ENERGY_THRESHOLD + 5.0,
            &mut rng,
        ));
        world.creatures.push(make_creature(
            505.0,
            500.0,
            MATE_ENERGY_THRESHOLD + 5.0,
            &mut rng,
        ));

        world.step(0.001);

        assert_eq!(
            world.creatures.len(),
            3,
            "mating should add exactly one child"
        );
        assert_eq!(world.stats.births, 1);
        // Both parents should have paid ~MATE_COST (plus negligible metabolism at dt=0.001).
        assert!(world.creatures[0].energy < MATE_ENERGY_THRESHOLD + 5.0 - MATE_COST + 1.0);
        assert!(world.creatures[1].energy < MATE_ENERGY_THRESHOLD + 5.0 - MATE_COST + 1.0);
    }

    #[test]
    fn distant_well_fed_creatures_do_not_mate() {
        let mut world = World::new(1000.0, 1000.0, 0, 5);
        let mut rng = Rng::new(6);
        world.creatures.push(make_creature(
            100.0,
            100.0,
            MATE_ENERGY_THRESHOLD + 5.0,
            &mut rng,
        ));
        world.creatures.push(make_creature(
            900.0,
            900.0,
            MATE_ENERGY_THRESHOLD + 5.0,
            &mut rng,
        ));

        world.step(0.001);

        assert_eq!(
            world.creatures.len(),
            2,
            "creatures far apart should not produce a child"
        );
        assert_eq!(world.stats.births, 0);
    }

    #[test]
    fn low_energy_creature_neither_mates_nor_reproduces() {
        let mut world = World::new(1000.0, 1000.0, 0, 7);
        let mut rng = Rng::new(8);
        world
            .creatures
            .push(make_creature(500.0, 500.0, 20.0, &mut rng));
        world
            .creatures
            .push(make_creature(505.0, 500.0, 20.0, &mut rng));

        world.step(0.001);

        assert_eq!(world.creatures.len(), 2);
        assert_eq!(world.stats.births, 0);
    }

    #[test]
    fn dead_creatures_are_removed_after_a_step() {
        let mut world = World::new(1000.0, 1000.0, 0, 9);
        let mut rng = Rng::new(10);
        // Energy at/below zero should be culled by the end of the tick.
        world
            .creatures
            .push(make_creature(500.0, 500.0, 0.01, &mut rng));

        world.step(1.0); // a full second easily exceeds the tiny remaining energy

        assert_eq!(world.creatures.len(), 0);
        assert_eq!(world.stats.deaths, 1);
    }

    #[test]
    fn a_pellet_feeds_only_one_creature() {
        let mut world = World::new(900.0, 600.0, 0, 12);
        world.foods = vec![Food {
            x: 50.0,
            y: 50.0,
            alive: true,
        }];
        let mut rng = Rng::new(13);
        world
            .creatures
            .push(make_creature(50.0, 50.0, 40.0, &mut rng));
        world
            .creatures
            .push(make_creature(50.0, 50.0, 40.0, &mut rng));
        world.step(0.001);
        assert!(world.foods.is_empty());
        assert!(world.creatures[0].energy > 70.0);
        assert!(world.creatures[1].energy < 40.0);
    }

    #[test]
    fn a_parent_cannot_mate_and_split_in_the_same_tick() {
        let mut world = World::new(900.0, 600.0, 0, 14);
        world.foods.clear();
        let mut rng = Rng::new(15);
        for x in [50.0, 55.0] {
            world.creatures.push(make_creature(
                x,
                50.0,
                REPRO_THRESHOLD + MATE_COST + 5.0,
                &mut rng,
            ));
        }
        world.step(0.001);
        assert_eq!(world.stats.births, 1);
        assert_eq!(world.creatures.len(), 3);
    }

    #[test]
    fn food_and_mates_are_visible_across_wrapped_edges() {
        let mut world = World::new(900.0, 600.0, 0, 16);
        world.foods = vec![Food {
            x: 899.0,
            y: 599.0,
            alive: true,
        }];
        let mut rng = Rng::new(17);
        world.creatures.push(make_creature(
            1.0,
            1.0,
            MATE_ENERGY_THRESHOLD + 5.0,
            &mut rng,
        ));
        world.creatures.push(make_creature(
            897.0,
            598.0,
            MATE_ENERGY_THRESHOLD + 5.0,
            &mut rng,
        ));
        world.step(0.001);
        assert!(world.foods.is_empty());
        assert_eq!(world.stats.births, 1);
    }

    #[test]
    fn a_seed_replays_the_same_world_for_six_hundred_ticks() {
        let seed = 42;
        let mut first = World::new(900.0, 600.0, 60, seed);
        let mut replay = World::new(900.0, 600.0, 60, seed);
        let other = World::new(900.0, 600.0, 60, seed + 1);
        assert_ne!(
            first.creatures[0].x.to_bits(),
            other.creatures[0].x.to_bits()
        );
        for _ in 0..600 {
            first.step(1.0 / 60.0);
            replay.step(1.0 / 60.0);
            assert_eq!(first.stats, replay.stats);
            assert_eq!(
                first.stats.population as u64,
                60 + first.stats.births - first.stats.deaths
            );
        }
        for (a, b) in first.creatures.iter().zip(&replay.creatures) {
            assert_eq!(
                [a.x, a.y, a.energy, a.angle, a.age].map(f32::to_bits),
                [b.x, b.y, b.energy, b.angle, b.age].map(f32::to_bits)
            );
            assert_eq!(a.genome.weights(), b.genome.weights());
            assert_eq!(a.generation, b.generation);
        }
        assert_eq!(first.foods.len(), replay.foods.len());
        for (a, b) in first.foods.iter().zip(&replay.foods) {
            assert_eq!([a.x, a.y].map(f32::to_bits), [b.x, b.y].map(f32::to_bits));
        }
    }
}
