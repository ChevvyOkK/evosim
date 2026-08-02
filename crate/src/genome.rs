use crate::neural_net::WEIGHT_COUNT;
use crate::rng::Rng;

const PHENOTYPE_GENES: usize = 4;
pub const GENOME_LEN: usize = WEIGHT_COUNT + PHENOTYPE_GENES;

const IDX_SPEED: usize = WEIGHT_COUNT;
const IDX_VISION: usize = WEIGHT_COUNT + 1;
const IDX_SIZE: usize = WEIGHT_COUNT + 2;
const IDX_HUE: usize = WEIGHT_COUNT + 3;

const MUTATION_RATE: f32 = 0.08;
const MUTATION_STRENGTH: f32 = 0.3;

#[derive(Clone)]
pub struct Genome {
    pub genes: Vec<f32>,
}

impl Genome {
    pub fn random(rng: &mut Rng) -> Self {
        let mut genes = Vec::with_capacity(GENOME_LEN);
        for _ in 0..WEIGHT_COUNT {
            genes.push(rng.gaussian() * 0.6);
        }
        for _ in 0..PHENOTYPE_GENES {
            genes.push(rng.next_f32());
        }
        Genome { genes }
    }

    pub fn weights(&self) -> &[f32] {
        &self.genes[0..WEIGHT_COUNT]
    }

    /// Mutated copy of `self`, used when a creature reproduces asexually.
    pub fn reproduce(&self, rng: &mut Rng) -> Self {
        let mut genes = self.genes.clone();
        mutate(&mut genes, rng);
        Genome { genes }
    }

    /// Uniform crossover of two parents (each gene independently inherited
    /// from one parent or the other), then mutated — used when two creatures
    /// mate instead of a single creature splitting asexually.
    pub fn crossover(&self, other: &Genome, rng: &mut Rng) -> Self {
        let mut genes = Vec::with_capacity(GENOME_LEN);
        for i in 0..GENOME_LEN {
            genes.push(if rng.chance(0.5) { self.genes[i] } else { other.genes[i] });
        }
        mutate(&mut genes, rng);
        Genome { genes }
    }

    pub fn max_speed(&self) -> f32 {
        40.0 + self.genes[IDX_SPEED] * 100.0
    }

    pub fn vision_range(&self) -> f32 {
        60.0 + self.genes[IDX_VISION] * 160.0
    }

    pub fn size(&self) -> f32 {
        4.0 + self.genes[IDX_SIZE] * 6.0
    }

    pub fn hue(&self) -> f32 {
        self.genes[IDX_HUE] * 360.0
    }
}

fn mutate(genes: &mut [f32], rng: &mut Rng) {
    for (i, gene) in genes.iter_mut().enumerate() {
        if rng.chance(MUTATION_RATE) {
            *gene += rng.gaussian() * MUTATION_STRENGTH;
            let is_phenotype = i >= WEIGHT_COUNT;
            *gene = if is_phenotype {
                gene.clamp(0.0, 1.0)
            } else {
                gene.clamp(-3.0, 3.0)
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_genome_has_expected_length() {
        let mut rng = Rng::new(1);
        let g = Genome::random(&mut rng);
        assert_eq!(g.genes.len(), GENOME_LEN);
        assert_eq!(g.weights().len(), WEIGHT_COUNT);
    }

    #[test]
    fn phenotype_traits_stay_in_range_across_many_random_genomes() {
        let mut rng = Rng::new(42);
        for _ in 0..500 {
            let g = Genome::random(&mut rng);
            assert!((40.0..=140.0).contains(&g.max_speed()));
            assert!((60.0..=220.0).contains(&g.vision_range()));
            assert!((4.0..=10.0).contains(&g.size()));
            assert!((0.0..=360.0).contains(&g.hue()));
        }
    }

    #[test]
    fn reproduce_keeps_length_and_stays_in_bounds() {
        let mut rng = Rng::new(7);
        let parent = Genome::random(&mut rng);
        for _ in 0..200 {
            let child = parent.reproduce(&mut rng);
            assert_eq!(child.genes.len(), GENOME_LEN);
            for (i, &gene) in child.genes.iter().enumerate() {
                if i >= WEIGHT_COUNT {
                    assert!((0.0..=1.0).contains(&gene), "phenotype gene out of range: {gene}");
                } else {
                    assert!((-3.0..=3.0).contains(&gene), "weight gene out of range: {gene}");
                }
            }
        }
    }

    #[test]
    fn crossover_child_genes_come_from_one_parent_or_the_other() {
        // Use extreme, easily distinguishable parents and a zero mutation
        // rate window by checking immediately (mutation is probabilistic per
        // gene, so we instead assert each gene was *drawn from* {a, b} before
        // any mutation could have moved it somewhere else — mutation adds to
        // the picked value, so an unmutated gene must equal exactly one of
        // the two parents' corresponding genes; we just check the crossover
        // picks structurally by disabling mutation via a zero-length probe.
        let mut rng = Rng::new(123);
        let a = Genome::random(&mut rng);
        let mut b = Genome::random(&mut rng);
        // Make b's weights clearly distinct from a's so we can tell them apart.
        for gene in b.genes.iter_mut() {
            *gene *= -1.0;
            *gene += 10.0;
        }

        let child = a.crossover(&b, &mut rng);
        assert_eq!(child.genes.len(), GENOME_LEN);
        // Every gene must be explainable as "one parent's value, optionally
        // nudged by mutation" — i.e. not some third, unrelated value.
        for i in 0..GENOME_LEN {
            let from_a = (child.genes[i] - a.genes[i]).abs();
            let from_b = (child.genes[i] - b.genes[i]).abs();
            let plausible_mutation_bound = 5.0; // generous bound on |gaussian * strength|
            assert!(
                from_a < plausible_mutation_bound || from_b < plausible_mutation_bound,
                "gene {i} ({}) doesn't trace back to either parent (a={}, b={})",
                child.genes[i],
                a.genes[i],
                b.genes[i]
            );
        }
    }

    #[test]
    fn crossover_is_deterministic_for_a_given_seed() {
        let mut rng_a = Rng::new(99);
        let p1 = Genome::random(&mut rng_a);
        let p2 = Genome::random(&mut rng_a);
        let child1 = p1.crossover(&p2, &mut rng_a);

        let mut rng_b = Rng::new(99);
        let q1 = Genome::random(&mut rng_b);
        let q2 = Genome::random(&mut rng_b);
        let child2 = q1.crossover(&q2, &mut rng_b);

        assert_eq!(child1.genes, child2.genes);
    }
}
