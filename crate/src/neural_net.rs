pub const INPUTS: usize = 8;
pub const HIDDEN: usize = 6;
pub const OUTPUTS: usize = 2;

pub const WEIGHT_COUNT: usize = INPUTS * HIDDEN + HIDDEN + HIDDEN * OUTPUTS + OUTPUTS;

/// A tiny hand-rolled feedforward network (8 -> 6 -> 2, tanh activations).
/// No autodiff, no training loop: its weights are entirely genome-encoded
/// and improve only through the genetic algorithm in `genome.rs`.
pub struct NeuralNet<'a> {
    w1: &'a [f32],
    b1: &'a [f32],
    w2: &'a [f32],
    b2: &'a [f32],
}

fn tanh(x: f32) -> f32 {
    x.tanh()
}

impl<'a> NeuralNet<'a> {
    /// Slices `weights` (length WEIGHT_COUNT) into the four parameter blocks.
    pub fn from_weights(weights: &'a [f32]) -> Self {
        debug_assert_eq!(weights.len(), WEIGHT_COUNT);
        let (w1, rest) = weights.split_at(INPUTS * HIDDEN);
        let (b1, rest) = rest.split_at(HIDDEN);
        let (w2, b2) = rest.split_at(HIDDEN * OUTPUTS);
        NeuralNet { w1, b1, w2, b2 }
    }

    pub fn forward(&self, inputs: &[f32; INPUTS]) -> [f32; OUTPUTS] {
        let mut hidden = [0f32; HIDDEN];
        for h in 0..HIDDEN {
            let mut sum = self.b1[h];
            for i in 0..INPUTS {
                sum += self.w1[i * HIDDEN + h] * inputs[i];
            }
            hidden[h] = tanh(sum);
        }

        let mut outputs = [0f32; OUTPUTS];
        for o in 0..OUTPUTS {
            let mut sum = self.b2[o];
            for h in 0..HIDDEN {
                sum += self.w2[h * OUTPUTS + o] * hidden[h];
            }
            outputs[o] = tanh(sum);
        }
        outputs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_weights_and_zero_input_produce_zero_output() {
        let weights = vec![0f32; WEIGHT_COUNT];
        let net = NeuralNet::from_weights(&weights);
        let out = net.forward(&[0.0; INPUTS]);
        assert_eq!(out, [0.0, 0.0]);
    }

    #[test]
    fn output_is_always_within_tanh_range() {
        let weights: Vec<f32> = (0..WEIGHT_COUNT).map(|i| (i as f32 * 0.37).sin() * 4.0).collect();
        let net = NeuralNet::from_weights(&weights);
        let inputs = [0.9, -0.9, 0.5, -0.5, 1.0, -1.0, 0.2, 1.0];
        let out = net.forward(&inputs);
        for v in out {
            assert!((-1.0..=1.0).contains(&v), "output {v} outside tanh range");
        }
    }

    #[test]
    fn same_inputs_and_weights_are_deterministic() {
        let weights: Vec<f32> = (0..WEIGHT_COUNT).map(|i| i as f32 * 0.01).collect();
        let net = NeuralNet::from_weights(&weights);
        let inputs = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
        assert_eq!(net.forward(&inputs), net.forward(&inputs));
    }

    #[test]
    fn different_inputs_generally_change_the_output() {
        let weights: Vec<f32> = (0..WEIGHT_COUNT).map(|i| ((i as f32) * 0.13).cos()).collect();
        let net = NeuralNet::from_weights(&weights);
        let a = net.forward(&[1.0; INPUTS]);
        let b = net.forward(&[-1.0; INPUTS]);
        assert_ne!(a, b);
    }
}
