export type Stats = {
  tick: number;
  population: number;
  avgEnergy: number;
  avgGeneration: number;
  avgMaxSpeedGene: number;
  avgVisionGene: number;
  births: number;
  deaths: number;
};

export type GenomeInfo = {
  generation: number;
  energy: number;
  age: number;
  maxSpeed: number;
  visionRange: number;
  size: number;
  hue: number;
  weights: number[];
};

export const CREATURE_STRIDE = 6; // x, y, angle, energyNorm, hue, size
export const FOOD_STRIDE = 2; // x, y
