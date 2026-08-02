use crate::genome::Genome;

pub const START_ENERGY: f32 = 60.0;
pub const MAX_ENERGY: f32 = 150.0;
pub const REPRO_THRESHOLD: f32 = 120.0;
pub const REPRO_COST: f32 = 55.0;
pub const MAX_AGE_SECONDS: f32 = 90.0;

pub struct Creature {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub energy: f32,
    pub age: f32,
    pub genome: Genome,
    pub alive: bool,
    pub generation: u32,
}

impl Creature {
    pub fn new(x: f32, y: f32, angle: f32, genome: Genome, generation: u32) -> Self {
        Creature {
            x,
            y,
            angle,
            energy: START_ENERGY,
            age: 0.0,
            genome,
            alive: true,
            generation,
        }
    }
}
