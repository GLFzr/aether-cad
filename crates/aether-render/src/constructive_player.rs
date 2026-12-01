use aether_contracts::ConstructiveStepSnapshot;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimatedDimensionLeader {
    pub start_mm: [f32; 3],
    pub end_mm: [f32; 3],
    pub label: String,
    pub axis_color_rgb: [f32; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstructiveTimelinePlayer {
    pub active_step_index: usize,
    pub growth_progress: f32,
    pub playback_speed: f32,
    pub is_playing: bool,
}

impl Default for ConstructiveTimelinePlayer {
    fn default() -> Self {
        Self {
            active_step_index: 0,
            growth_progress: 1.0,
            playback_speed: 1.0,
            is_playing: false,
        }
    }
}

impl ConstructiveTimelinePlayer {
    /// Cubic Bezier `easeOutBack` curve for tactile 4D constructive feature growth.
    pub fn ease_out_back(t: f32) -> f32 {
        let x = t.clamp(0.0, 1.0);
        let c1 = 1.70158_f32;
        let c3 = c1 + 1.0;
        1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
    }

    pub fn advance(&mut self, dt_sec: f32, total_steps: usize) {
        if !self.is_playing || total_steps == 0 {
            return;
        }
        self.growth_progress += dt_sec * self.playback_speed * 0.85;
        if self.growth_progress >= 1.0 {
            if self.active_step_index + 1 < total_steps {
                self.active_step_index += 1;
                self.growth_progress = 0.0;
            } else {
                self.growth_progress = 1.0;
                self.is_playing = false;
            }
        }
    }

    pub fn compute_dimension_leader(
        &self,
        snapshot: &ConstructiveStepSnapshot,
    ) -> AnimatedDimensionLeader {
        let eased = Self::ease_out_back(self.growth_progress).max(0.0);
        let bmin = snapshot.bbox_min_mm;
        let bmax = snapshot.bbox_max_mm;
        let full_h = (bmax[2] - bmin[2]).max(1.0);
        let cur_h = full_h * (eased as f64);
        AnimatedDimensionLeader {
            start_mm: [bmax[0] as f32 + 5.0, bmin[1] as f32, bmin[2] as f32],
            end_mm: [
                bmax[0] as f32 + 5.0,
                bmin[1] as f32,
                (bmin[2] + cur_h) as f32,
            ],
            label: format!("{:.1} mm", cur_h),
            axis_color_rgb: [0.0, 0.88, 0.95],
        }
    }
}
